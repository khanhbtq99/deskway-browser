//! Lõi của tự cập nhật: bản kê đã ký, nhật ký giao dịch, thay file, quay lại bản cũ.
//!
//! File này không dùng mạng và không dùng CEF, vì nó được dịch vào hai chỗ:
//! Deskway (update.rs) và `deskway-update.exe` (updater.rs), chương trình nhỏ chạy sau khi Deskway tắt.
//!
//! Thư mục `.update` cạnh Deskway.exe:
//! ```text
//! staging/<bản>/manifest.json, manifest.json.sig   bản kê và chữ ký đúng như trên máy chủ
//! staging/<bản>/files/...                          file đã tải, chờ thay
//! ready.json         chỉ để giao diện biết có bản chờ cài; lúc cài không tin file này
//! journal.json       đang thay file hoặc đang chạy thử bản mới; không có file này là bình thường
//! backup/...         file của bản cũ, giữ tới khi bản mới mở lên được
//! installed/         bản kê đã ký của bản đang cài
//! failed.json        bản đã thử mà không mở được, để không cài lại mãi
//! last.json          kết quả lần cập nhật gần nhất, để báo người dùng
//! ```
//!
//! Thay file chỉ gồm các lần đổi tên trong cùng ổ đĩa. Mỗi file luôn nằm nguyên vẹn ở đúng một trong ba chỗ
//! (chỗ thật, `backup`, `staging`), nên mất điện ở bước nào cũng dựng lại được bản cũ từ nhật ký.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Biến lúc biên dịch: CI có thể truyền chuỗi rỗng (biến chưa đặt), coi như không có.
/// Trước đây chuỗi rỗng làm địa chỉ cập nhật mặc định không bao giờ được dùng (0.1.20–0.1.25).
pub const fn non_empty(v: Option<&'static str>) -> Option<&'static str> {
    match v {
        Some(s) if !s.is_empty() => Some(s),
        _ => None,
    }
}

/// Phiên bản: CI đặt DESKWAY_BUILD_VERSION (0.2.<số lần build>), chạy tay thì lấy từ Cargo.toml.
pub const VERSION: &str = match non_empty(option_env!("DESKWAY_BUILD_VERSION")) {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
/// Khoá công khai chính (hex 32 byte) để kiểm chữ ký bản cập nhật. Không có thì tắt tự cập nhật.
pub const PUBKEY: Option<&str> = non_empty(option_env!("DESKWAY_UPDATE_PUBKEY"));
/// Khoá công khai dự phòng: khoá bí mật của nó cất ngoài GitHub, chỉ dùng khi khoá chính mất hoặc lộ.
pub const PUBKEY_SPARE: Option<&str> = non_empty(option_env!("DESKWAY_UPDATE_PUBKEY_SPARE"));

/// Các khoá bản này tin. Chữ ký khớp một khoá bất kỳ là được.
pub fn trusted_keys() -> Vec<String> {
    [PUBKEY, PUBKEY_SPARE].into_iter().flatten().map(|s| s.trim().to_string()).collect()
}

pub const HELPER: &str = if cfg!(windows) { "deskway-update.exe" } else { "deskway-update" };
/// Bản mới phải mở lên được trong số lần này, không thì quay lại bản cũ.
pub const MAX_START_ATTEMPTS: u32 = 2;
/// Số điểm lỗi để thôi tự cài một bản (không mở được: 3 điểm; lỗi khi thay file: 1 điểm).
const FAILED_LIMIT: u32 = 3;

// ---------------- Bản kê ----------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileEntry {
    pub path: String,
    pub sha256: String,
    pub size: u64,
    /// Tên file trên máy chủ, nếu khác đường dẫn (bản phát hành GitHub không cho dấu / trong tên).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    /// Thư mục chứa các file; để trống thì dùng thư mục của manifest.
    #[serde(default)]
    pub base_url: String,
    pub files: Vec<FileEntry>,
    /// File của các bản trước mà bản này không còn dùng (installer/removed-files.txt).
    /// Bản tới 0.2.115 bỏ qua trường này.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remove: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Ready {
    pub version: String,
    pub notes: String,
    pub files: Vec<String>,
    pub bytes: u64,
    /// Địa chỉ đã tải: đổi kênh thì bản tải từ kênh kia bị bỏ.
    pub feed: String,
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

/// So hai số phiên bản dạng 1.2.3.
pub fn newer(a: &str, b: &str) -> bool {
    let p = |v: &str| v.split(['.', '-']).take(3).map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    p(a) > p(b)
}

/// Số phiên bản dùng làm tên thư mục: chỉ nhận chữ số và dấu chấm.
pub fn version_ok(v: &str) -> bool {
    !v.is_empty() && v.len() <= 32 && v.bytes().all(|b| b.is_ascii_digit() || b == b'.') && !v.starts_with('.') && !v.contains("..") && !v.ends_with('.')
}

pub fn verify(manifest: &[u8], sig_hex: &str, pubkey_hex: &str) -> bool {
    let (Some(pk), Some(sig)) = (unhex(pubkey_hex), unhex(sig_hex)) else { return false };
    let (Ok(pk), Ok(sig)) = (<[u8; 32]>::try_from(pk.as_slice()), <[u8; 64]>::try_from(sig.as_slice())) else { return false };
    let Ok(key) = VerifyingKey::from_bytes(&pk) else { return false };
    key.verify(manifest, &Signature::from_bytes(&sig)).is_ok()
}

/// Kiểm chữ ký rồi mới đọc nội dung bản kê. Mọi đường dẫn trong bản kê phải an toàn, không trùng nhau.
pub fn open_manifest(body: &[u8], sig: &str, keys: &[String]) -> Result<Manifest, String> {
    if !keys.iter().any(|k| verify(body, sig, k)) {
        return Err("chữ ký bản cập nhật không đúng, đã bỏ qua".into());
    }
    let m: Manifest = serde_json::from_slice(body).map_err(|e| format!("bản kê không đọc được: {e}"))?;
    if !version_ok(&m.version) {
        return Err(format!("số phiên bản lạ: {:?}", m.version));
    }
    let mut seen = BTreeSet::new();
    for f in &m.files {
        if safe_rel(&f.path).is_none() || !seen.insert(f.path.to_lowercase()) {
            return Err(format!("đường dẫn lạ trong bản kê: {:?}", f.path));
        }
    }
    if m.files.is_empty() {
        return Err("bản kê không có file nào".into());
    }
    Ok(m)
}

/// Đường dẫn an toàn bên trong thư mục cài: không `..`, không tuyệt đối, không đụng `.update`,
/// không có tên Windows hiểu theo cách khác (CON, dấu chấm hay khoảng trắng cuối tên, luồng phụ `:`).
pub fn safe_rel(path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.len() > 200 || path.contains(['\\', ':', '*', '?', '"', '<', '>', '|']) || path.chars().any(|c| c.is_control()) {
        return None;
    }
    let mut out = PathBuf::new();
    for (i, part) in path.split('/').enumerate() {
        if part.is_empty() || part == "." || part == ".." || part.ends_with(['.', ' ']) {
            return None;
        }
        if i == 0 && part.eq_ignore_ascii_case(".update") {
            return None;
        }
        let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        let numbered = |p: &str| stem.len() == 4 && stem.starts_with(p) && stem.as_bytes()[3].is_ascii_digit();
        if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT") {
            return None;
        }
        out.push(part);
    }
    Some(out)
}

// ---------------- Thư mục .update ----------------

pub fn update_dir(install: &Path) -> PathBuf {
    install.join(".update")
}
pub fn staging_dir(install: &Path, version: &str) -> PathBuf {
    update_dir(install).join("staging").join(version)
}
pub fn staged_files(install: &Path, version: &str) -> PathBuf {
    staging_dir(install, version).join("files")
}
/// Mỗi lần cập nhật cất file cũ vào một thư mục riêng, để file của lần trước chưa xoá được không cản lần này.
fn backup_dir(install: &Path, id: &str) -> PathBuf {
    update_dir(install).join("backup").join(id)
}
fn journal_path(install: &Path) -> PathBuf {
    update_dir(install).join("journal.json")
}
fn ready_path(install: &Path) -> PathBuf {
    update_dir(install).join("ready.json")
}
fn installed_dir(install: &Path) -> PathBuf {
    update_dir(install).join("installed")
}

/// Ghi file nhỏ sao cho mất điện thì còn nguyên bản cũ hoặc có đủ bản mới. Đẩy xuống đĩa trước khi trả về;
/// trên NTFS việc này cũng đẩy luôn các lần đổi tên đã làm trước đó.
pub fn write_durable(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".new");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    rename(&tmp, path)?;
    if let Some(d) = path.parent() {
        sync_dir(d);
    }
    Ok(())
}

fn sync_dir(_dir: &Path) {
    #[cfg(unix)]
    if let Ok(d) = std::fs::File::open(_dir) {
        let _ = d.sync_all();
    }
}

/// Đổi tên, thử lại một lúc nếu Windows báo file đang bị chương trình khác giữ (thường là phần mềm diệt virus).
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut n = 0;
    loop {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) if cfg!(windows) && n < 15 && e.kind() != std::io::ErrorKind::NotFound => {
                n += 1;
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            Err(e) => return Err(e),
        }
    }
}

fn read_json<T: for<'a> Deserialize<'a>>(path: &Path) -> Option<T> {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

pub fn pending(install: &Path) -> Option<Ready> {
    read_json::<Ready>(&ready_path(install)).filter(|r| version_ok(&r.version))
}

pub fn set_ready(install: &Path, r: &Ready) -> Result<(), String> {
    write_durable(&ready_path(install), &serde_json::to_vec(r).unwrap_or_default()).map_err(|e| e.to_string())
}

/// Bỏ bản đang chờ cài (đổi kênh, bản tải bị sửa...).
/// Đang chạy thử bản vừa thay thì không bỏ: bản kê trong `staging` còn cần để ghi nhận bản đó.
pub fn discard_pending(install: &Path) {
    if journal_path(install).exists() {
        return;
    }
    let _ = std::fs::remove_file(ready_path(install));
    let _ = std::fs::remove_dir_all(update_dir(install).join("staging"));
}

/// Ai sửa `.update` thì giữ khoá này trong lúc sửa.
pub const LOCK: &str = "lock";
/// Chương trình cập nhật giữ khoá này từ lúc chạy tới khi thay file xong; Deskway mở lên lúc đó phải đợi.
pub const APPLY_LOCK: &str = "apply.lock";

/// Khoá để hai tiến trình không cùng sửa thư mục cài. Tiến trình chết thì hệ điều hành tự nhả.
pub fn lock(install: &Path, name: &str) -> Option<std::fs::File> {
    std::fs::create_dir_all(update_dir(install)).ok()?;
    let f = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(update_dir(install).join(name)).ok()?;
    f.try_lock().ok()?;
    Some(f)
}

/// Có tiến trình khác đang giữ khoá này không. Không mở được file (thư mục chỉ đọc) thì coi như không.
pub fn held(install: &Path, name: &str) -> bool {
    let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(update_dir(install).join(name)) else { return false };
    matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock))
}

pub fn lock_wait(install: &Path, name: &str, secs: u64) -> Option<std::fs::File> {
    let t = std::time::Instant::now();
    loop {
        if let Some(f) = lock(install, name) {
            return Some(f);
        }
        if t.elapsed().as_secs() >= secs {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Nhật ký đọc được, để biết chuyện gì đã xảy ra khi có lỗi.
pub fn log(install: &Path, msg: &str) {
    eprintln!("[deskway-update] {msg}");
    let p = update_dir(install).join("update.log");
    if std::fs::metadata(&p).map(|m| m.len() > 256 * 1024).unwrap_or(false) {
        let _ = std::fs::rename(&p, p.with_extension("log.1"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{} {VERSION} {msg}", now());
    }
}

// ---------------- Nhật ký giao dịch ----------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Replace,
    Add,
    Remove,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Op {
    pub path: String,
    pub kind: Kind,
    /// Mã băm của file cũ, để chắc bản dựng lại đúng là bản cũ.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub old: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Đang thay file: gặp lại là bị ngắt giữa chừng, phải trả về bản cũ.
    Swap,
    /// Đã thay xong và đúng mã băm, chờ bản mới mở lên được.
    Trial,
    /// Đang trả về bản cũ.
    Rollback,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Journal {
    /// Tên thư mục cất file cũ của lần này.
    pub id: String,
    pub from: String,
    pub to: String,
    /// File chạy chính, tính từ thư mục cài.
    pub exe: String,
    pub phase: Phase,
    pub ops: Vec<Op>,
    /// Số lần bản mới đã thử mở mà chưa báo là mở được.
    #[serde(default)]
    pub attempts: u32,
}

pub fn journal(install: &Path) -> Option<Journal> {
    read_json(&journal_path(install))
}

fn put_journal(install: &Path, j: &Journal) -> Result<(), String> {
    write_durable(&journal_path(install), &serde_json::to_vec_pretty(j).unwrap_or_default()).map_err(|e| format!("không ghi được nhật ký cập nhật: {e}"))
}

#[derive(Debug, PartialEq)]
pub enum Fail {
    /// Chỉ trong bài thử: giả làm mất điện, dừng ngay và không dọn gì.
    Cut,
    Msg(String),
}
impl From<String> for Fail {
    fn from(s: String) -> Self {
        Fail::Msg(s)
    }
}
impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fail::Cut => write!(f, "bị ngắt (bài thử)"),
            Fail::Msg(m) => write!(f, "{m}"),
        }
    }
}

/// Đếm từng bước đụng tới đĩa, để bài thử cắt ngang ở đúng bước đó.
#[derive(Default)]
pub struct Steps {
    pub n: usize,
    /// Dừng ngay trước bước thứ mấy.
    pub cut_at: Option<usize>,
    /// Dừng bằng cách chết cả tiến trình (deskway-update.exe) thay vì trả lỗi (kiểm thử Rust).
    pub hard: bool,
}
impl Steps {
    /// Biến môi trường cho bài thử trên Windows. Chỉ làm tiến trình này tự dừng, không nới lỏng gì.
    pub fn from_env() -> Steps {
        Steps { n: 0, cut_at: std::env::var("DESKWAY_UPDATE_CUT_AT").ok().and_then(|v| v.parse().ok()), hard: true }
    }
    fn step(&mut self) -> Result<(), Fail> {
        self.n += 1;
        if self.cut_at == Some(self.n) {
            if self.hard {
                std::process::exit(86);
            }
            return Err(Fail::Cut);
        }
        Ok(())
    }
}

// ---------------- Lập kế hoạch và thay file ----------------

/// Đọc bản đã tải: kiểm chữ ký, rồi băm lại từng file sẽ dùng. Trả về bản kê và việc phải làm.
/// Không tin ready.json: file nào cần thay là do so bản kê đã ký với file đang có trên máy.
pub fn plan(install: &Path, version: &str, keys: &[String], from: &str) -> Result<(Manifest, Vec<Op>), String> {
    let dir = staging_dir(install, version);
    let body = std::fs::read(dir.join("manifest.json")).map_err(|e| format!("bản tải thiếu bản kê đã ký: {e}"))?;
    let sig = std::fs::read_to_string(dir.join("manifest.json.sig")).map_err(|e| format!("bản tải thiếu chữ ký: {e}"))?;
    let m = open_manifest(&body, &sig, keys)?;
    if m.version != version {
        return Err(format!("bản kê là {} chứ không phải {version}", m.version));
    }
    if !newer(&m.version, from) {
        return Err(format!("bản {} không mới hơn bản đang cài {from}", m.version));
    }
    let staged = staged_files(install, version);
    let mut ops = Vec::new();
    for f in &m.files {
        let rel = safe_rel(&f.path).ok_or("đường dẫn lạ")?;
        let dst = install.join(&rel);
        let old = if dst.is_file() { sha256_file(&dst).map_err(|e| format!("không đọc được {}: {e}", f.path))? } else { String::new() };
        if old == f.sha256 {
            continue;
        }
        if dst.is_dir() {
            return Err(format!("{} đang là thư mục", f.path));
        }
        let src = staged.join(&rel);
        let got = sha256_file(&src).map_err(|_| format!("thiếu file {} trong bản đã tải", f.path))?;
        if got != f.sha256 {
            // Bỏ file hỏng để lần kiểm tra sau chỉ tải lại đúng file này.
            let _ = std::fs::remove_file(&src);
            return Err(format!("file {} trong bản đã tải đã bị thay đổi", f.path));
        }
        ops.push(Op { path: f.path.clone(), kind: if old.is_empty() { Kind::Add } else { Kind::Replace }, old });
    }
    for path in obsolete(install, &m, keys) {
        let old = sha256_file(&install.join(safe_rel(&path).ok_or("đường dẫn lạ")?)).map_err(|e| format!("không đọc được {path}: {e}"))?;
        ops.push(Op { path, kind: Kind::Remove, old });
    }
    Ok((m, ops))
}

/// File của bản trước mà bản này không còn: có trong bản kê đã ký của bản đang cài, hoặc nằm trong danh sách
/// `remove` đã ký. File người dùng tự đặt vào thư mục thì không bao giờ có ở hai chỗ đó.
fn obsolete(install: &Path, m: &Manifest, keys: &[String]) -> Vec<String> {
    let keep: BTreeSet<String> = m.files.iter().map(|f| f.path.to_lowercase()).collect();
    let mut seen = BTreeSet::new();
    let before = installed_manifest(install, keys).map(|p| p.files.into_iter().map(|f| f.path).collect::<Vec<_>>()).unwrap_or_default();
    before
        .into_iter()
        .chain(m.remove.iter().cloned())
        // Windows không phân biệt hoa thường: "deskway.exe" cũ chính là "Deskway.exe" đang dùng.
        .filter(|p| !keep.contains(&p.to_lowercase()) && seen.insert(p.to_lowercase()))
        .filter(|p| safe_rel(p).map(|r| install.join(r).is_file()).unwrap_or(false))
        .collect()
}

/// Bản kê đã ký của bản đang cài (chưa có ở máy cập nhật từ 0.2.115 trở về trước).
pub fn installed_manifest(install: &Path, keys: &[String]) -> Option<Manifest> {
    let d = installed_dir(install);
    open_manifest(&std::fs::read(d.join("manifest.json")).ok()?, &std::fs::read_to_string(d.join("manifest.json.sig")).ok()?, keys).ok()
}

fn put_installed(install: &Path, body: &[u8], sig: &[u8]) -> std::io::Result<()> {
    write_durable(&installed_dir(install).join("manifest.json"), body)?;
    write_durable(&installed_dir(install).join("manifest.json.sig"), sig)
}

/// Lần kiểm tra mạng cho biết bản đang chạy chính là bản trên máy chủ: lưu bản kê của nó và xoá file thừa
/// do các bản cập nhật cũ để lại (bộ cập nhật tới 0.2.115 không biết xoá).
pub fn adopt_current(install: &Path, m: &Manifest, body: &[u8], sig: &str, keys: &[String]) {
    let Some(_guard) = lock(install, LOCK) else { return };
    if m.version != VERSION || journal_path(install).exists() {
        return;
    }
    let gone = obsolete(install, m, keys).iter().filter_map(|p| safe_rel(p)).filter(|r| std::fs::remove_file(install.join(r)).is_ok()).count();
    if gone > 0 {
        log(install, &format!("đã xoá {gone} file không còn dùng của bản trước"));
    }
    if installed_manifest(install, keys).map(|i| i.version != m.version).unwrap_or(true) {
        let _ = put_installed(install, body, sig.as_bytes());
    }
}

/// Thay file theo bản đã tải. Xong thì nhật ký ở giai đoạn `Trial`; lỗi thì thư mục cài vẫn nguyên bản cũ.
pub fn apply(install: &Path, exe: &str, from: &str, keys: &[String], st: &mut Steps) -> Result<Journal, Fail> {
    if journal_path(install).exists() {
        return Err(Fail::Msg("còn một lần cập nhật chưa xong".into()));
    }
    let ready = pending(install).ok_or_else(|| Fail::Msg("không có bản cập nhật".into()))?;
    let (m, ops) = match plan(install, &ready.version, keys, from) {
        Ok(x) => x,
        Err(e) => {
            // Bản tải không dùng được: bỏ dấu "sẵn sàng" để lần kiểm tra sau tải lại phần hỏng.
            let _ = std::fs::remove_file(ready_path(install));
            return Err(Fail::Msg(e));
        }
    };
    let mut j = Journal { id: format!("{}-{}", now(), std::process::id()), from: from.into(), to: m.version.clone(), exe: exe.into(), phase: Phase::Swap, ops, attempts: 0 };
    st.step()?;
    put_journal(install, &j)?;
    match swap(install, &j, &m, st) {
        Ok(()) => {
            st.step()?;
            j.phase = Phase::Trial;
            put_journal(install, &j)?;
            st.step()?;
            Ok(j)
        }
        Err(Fail::Cut) => Err(Fail::Cut),
        Err(Fail::Msg(e)) => {
            rollback(install, st)?;
            record_failure(install, &j.to, 1);
            Err(Fail::Msg(e))
        }
    }
}

fn mk_parent(p: &Path) -> Result<(), String> {
    match p.parent() {
        Some(d) => std::fs::create_dir_all(d).map_err(|e| format!("không tạo được {}: {e}", d.display())),
        None => Ok(()),
    }
}

fn swap(install: &Path, j: &Journal, m: &Manifest, st: &mut Steps) -> Result<(), Fail> {
    let (staged, backup) = (staged_files(install, &j.to), backup_dir(install, &j.id));
    let mut dirs = BTreeSet::new();
    for op in &j.ops {
        let rel = safe_rel(&op.path).ok_or_else(|| Fail::Msg("đường dẫn lạ".into()))?;
        let (dst, bak, src) = (install.join(&rel), backup.join(&rel), staged.join(&rel));
        if op.kind != Kind::Add {
            mk_parent(&bak)?;
            st.step()?;
            rename(&dst, &bak).map_err(|e| format!("không cất được file cũ {}: {e}", op.path))?;
        }
        if op.kind != Kind::Remove {
            mk_parent(&dst)?;
            st.step()?;
            rename(&src, &dst).map_err(|e| format!("không đưa được {} vào: {e}", op.path))?;
        }
        for p in [&dst, &bak, &src] {
            dirs.extend(p.parent().map(|d| d.to_path_buf()));
        }
    }
    for d in dirs {
        sync_dir(&d);
    }
    // Đọc lại từ chỗ thật: đúng mã băm trong bản kê đã ký mới coi là thay xong.
    let changed: BTreeSet<&str> = j.ops.iter().filter(|o| o.kind != Kind::Remove).map(|o| o.path.as_str()).collect();
    for f in m.files.iter().filter(|f| changed.contains(f.path.as_str())) {
        let p = install.join(safe_rel(&f.path).ok_or_else(|| Fail::Msg("đường dẫn lạ".into()))?);
        if sha256_file(&p).ok().as_deref() != Some(f.sha256.as_str()) {
            return Err(Fail::Msg(format!("{} sau khi thay không đúng mã băm", f.path)));
        }
    }
    Ok(())
}

/// Trả thư mục cài về bản cũ theo nhật ký. Bị ngắt giữa chừng thì gọi lại lần nữa vẫn đúng.
/// File của bản mới được đưa về `staging`, nên cập nhật lại không phải tải lại.
pub fn rollback(install: &Path, st: &mut Steps) -> Result<Journal, Fail> {
    let mut j = journal(install).ok_or_else(|| Fail::Msg("không có gì để quay lại".into()))?;
    if j.phase != Phase::Rollback {
        st.step()?;
        j.phase = Phase::Rollback;
        put_journal(install, &j)?;
    }
    let (staged, backup) = (staged_files(install, &j.to), backup_dir(install, &j.id));
    let mut errors = Vec::new();
    for op in j.ops.iter().rev() {
        let Some(rel) = safe_rel(&op.path) else { continue };
        let (dst, bak, src) = (install.join(&rel), backup.join(&rel), staged.join(&rel));
        let undo = match op.kind {
            Kind::Add => dst.exists() && !src.exists(),
            _ => bak.exists(),
        };
        if !undo {
            continue;
        }
        if dst.exists() {
            if src.exists() {
                // Không xảy ra theo đúng trình tự; vẫn không xoá gì, chỉ dời ra chỗ khác.
                let aside = update_dir(install).join("aside").join(&rel);
                mk_parent(&aside)?;
                st.step()?;
                if let Err(e) = rename(&dst, &aside) {
                    errors.push(format!("{}: {e}", op.path));
                    continue;
                }
            } else {
                mk_parent(&src)?;
                st.step()?;
                if let Err(e) = rename(&dst, &src) {
                    errors.push(format!("{}: {e}", op.path));
                    continue;
                }
            }
        }
        if op.kind != Kind::Add {
            mk_parent(&dst)?;
            st.step()?;
            if let Err(e) = rename(&bak, &dst) {
                errors.push(format!("{}: {e}", op.path));
            }
        }
    }
    for op in j.ops.iter().filter(|o| !o.old.is_empty()) {
        let Some(rel) = safe_rel(&op.path) else { continue };
        if sha256_file(&install.join(rel)).ok().as_deref() != Some(op.old.as_str()) {
            errors.push(format!("{} chưa về đúng bản cũ", op.path));
        }
    }
    if !errors.is_empty() {
        // Giữ nhật ký và mọi file, để lần sau thử lại.
        return Err(Fail::Msg(format!("chưa trả lại được bản {}: {}", j.from, errors.join("; "))));
    }
    st.step()?;
    std::fs::remove_file(journal_path(install)).map_err(|e| format!("không xoá được nhật ký: {e}"))?;
    sync_dir(&update_dir(install));
    Ok(j)
}

/// Bản mới đã mở lên được: ghi nhận, bỏ bản cũ. Trả về phiên bản vừa ghi nhận.
pub fn commit(install: &Path) -> Option<String> {
    if !journal_path(install).exists() {
        return None;
    }
    let _guard = lock_wait(install, LOCK, 10)?;
    let j = journal(install).filter(|j| j.phase == Phase::Trial)?;
    let dir = staging_dir(install, &j.to);
    if let (Ok(body), Ok(sig)) = (std::fs::read(dir.join("manifest.json")), std::fs::read(dir.join("manifest.json.sig"))) {
        let _ = put_installed(install, &body, &sig);
    }
    set_last(install, &Last { ok: true, from: j.from.clone(), to: j.to.clone(), why: String::new() });
    std::fs::remove_file(journal_path(install)).ok()?;
    clean(install);
    Some(j.to)
}

/// Dọn khi không có cập nhật dở: bản cũ đã cất, bản tải đã dùng, bản sao chương trình cập nhật,
/// và file `*.old-*` do bộ cập nhật tới 0.2.115 để lại. Người gọi đang giữ khoá LOCK.
/// Còn file nhật ký, kể cả đọc không được, thì không xoá gì: `backup` có thể là bản duy nhất của file cũ.
fn clean(install: &Path) {
    if journal_path(install).exists() {
        return;
    }
    let u = update_dir(install);
    for d in ["backup", "aside", "helper"] {
        let _ = std::fs::remove_dir_all(u.join(d));
    }
    if pending(install).is_none_or(|r| !newer(&r.version, VERSION)) {
        // Phần tải dở (*.part) của bản sắp tới vẫn giữ để tải tiếp; bản đã cài thì bỏ.
        let _ = std::fs::remove_file(ready_path(install));
        if let Ok(rd) = std::fs::read_dir(u.join("staging")) {
            for e in rd.flatten() {
                if !newer(&e.file_name().to_string_lossy(), VERSION) {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
    }
    fn walk(dir: &Path, depth: u32) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && depth < 3 && p.file_name().map(|n| n != ".update").unwrap_or(false) {
                walk(&p, depth + 1);
            } else if p.file_name().map(|n| n.to_string_lossy().contains(".old-")).unwrap_or(false) {
                let _ = std::fs::remove_file(&p);
            }
        }
    }
    walk(install, 0);
}

// ---------------- Bản hỏng và kết quả gần nhất ----------------

pub fn record_failure(install: &Path, version: &str, points: u32) {
    let p = update_dir(install).join("failed.json");
    let mut m: BTreeMap<String, u32> = read_json(&p).unwrap_or_default();
    m.retain(|v, _| newer(v, VERSION) || v == version);
    *m.entry(version.to_string()).or_default() += points;
    let _ = write_durable(&p, &serde_json::to_vec(&m).unwrap_or_default());
}

/// Bản này đã lỗi trên máy này, không tự cài nữa.
pub fn is_failed(install: &Path, version: &str) -> bool {
    read_json::<BTreeMap<String, u32>>(&update_dir(install).join("failed.json")).and_then(|m| m.get(version).copied()).unwrap_or(0) >= FAILED_LIMIT
}

/// Người dùng tự bấm Kiểm tra: cho thử lại bản đã lỗi.
pub fn clear_failed(install: &Path) {
    let _ = std::fs::remove_file(update_dir(install).join("failed.json"));
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Last {
    pub ok: bool,
    pub from: String,
    pub to: String,
    pub why: String,
}

pub fn set_last(install: &Path, l: &Last) {
    let _ = write_durable(&update_dir(install).join("last.json"), &serde_json::to_vec(l).unwrap_or_default());
}

/// Lấy và xoá kết quả lần cập nhật gần nhất.
pub fn take_last(install: &Path) -> Option<Last> {
    let p = update_dir(install).join("last.json");
    let l = read_json(&p);
    let _ = std::fs::remove_file(&p);
    l
}

/// Quay lại bản cũ vì bản mới không chạy được, và nhớ để không tự cài lại bản đó.
pub fn give_up(install: &Path, why: &str, points: u32, st: &mut Steps) -> Result<Journal, Fail> {
    let j = rollback(install, st)?;
    record_failure(install, &j.to, points);
    if is_failed(install, &j.to) {
        discard_pending(install);
    }
    set_last(install, &Last { ok: false, from: j.from.clone(), to: j.to.clone(), why: why.into() });
    log(install, &format!("đã quay lại bản {} vì {why}", j.from));
    Ok(j)
}

// ---------------- Lúc Deskway khởi động ----------------

/// Chuẩn bị bản sao chương trình cập nhật ở `.update/helper` (để chính nó cũng thay được) và trả về đường dẫn.
/// Đang sửa lần cập nhật dở thì `deskway-update.exe` trong thư mục cài có thể đang thiếu hoặc là bản mới,
/// nên dùng lại bản sao đã chạy lần đó.
pub fn helper_copy(install: &Path) -> Result<PathBuf, String> {
    let dir = update_dir(install).join("helper");
    let copy = dir.join(HELPER);
    if journal_path(install).exists() && copy.exists() {
        return Ok(copy);
    }
    let src = install.join(HELPER);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Đọc rồi ghi thay vì chép nguyên: bản giải nén từ zip có thể mang dấu "tải từ mạng" của Windows, chép nguyên
    // thì lệnh tự sửa lúc đăng nhập sẽ dừng ở hộp hỏi thay vì chạy.
    let body = std::fs::read(&src).map_err(|e| format!("không đọc được {HELPER}: {e}"))?;
    let put = |to: &Path| -> std::io::Result<()> {
        std::fs::write(to, &body)?;
        #[cfg(unix)]
        std::fs::set_permissions(to, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        Ok(())
    };
    if put(&copy).is_ok() {
        return Ok(copy);
    }
    // Bản sao trước còn đang chạy thì không ghi đè được: dùng tên khác.
    let other = dir.join(format!("{}-{HELPER}", std::process::id()));
    put(&other).map_err(|e| format!("không chép được {HELPER}: {e}"))?;
    Ok(other)
}

#[derive(Debug, PartialEq)]
pub enum Startup {
    /// Mở bình thường.
    Go,
    /// Lần thay file trước bị ngắt giữa chừng: phải sửa trước khi mở.
    Repair,
    /// Bản mới đã thử mở nhiều lần mà không xong: phải quay lại bản cũ.
    GiveUp,
    /// Vừa đợi chương trình cập nhật thay file xong: file trên đĩa đã khác bản đang chạy, mở lại.
    Relaunch,
}

/// Gọi ngay khi tiến trình chính bắt đầu, trước khi khởi động Chromium.
pub fn at_startup(install: &Path, version: &str) -> Startup {
    if held(install, APPLY_LOCK) && lock_wait(install, APPLY_LOCK, 120).is_some() {
        return Startup::Relaunch;
    }
    if !journal_path(install).exists() {
        if update_dir(install).exists() {
            if let Some(_guard) = lock(install, LOCK) {
                clean(install);
            }
        }
        return Startup::Go;
    }
    let Some(_guard) = lock_wait(install, LOCK, 10) else { return Startup::Go };
    let Some(mut j) = journal(install) else {
        log(install, "không đọc được nhật ký cập nhật, để nguyên");
        return Startup::Go;
    };
    match j.phase {
        Phase::Swap | Phase::Rollback => Startup::Repair,
        Phase::Trial if j.to != version => {
            // Người dùng đã cài đè một bản khác: nhật ký cũ không còn đúng với các file đang có.
            log(install, &format!("bỏ nhật ký cập nhật lên {} vì đang chạy {version}", j.to));
            let _ = std::fs::remove_file(journal_path(install));
            clean(install);
            Startup::Go
        }
        Phase::Trial => {
            // Khoá này giữ suốt đời tiến trình. Bấm mở nhiều lần khi bản mới đang mở thì không tính là lỗi.
            let Some(f) = lock(install, "trial.lock") else { return Startup::Go };
            std::mem::forget(f);
            if j.attempts >= MAX_START_ATTEMPTS {
                return Startup::GiveUp;
            }
            j.attempts += 1;
            let _ = put_journal(install, &j);
            Startup::Go
        }
    }
}

/// So thư mục cài với bản kê đã ký của bản đang cài. Trả về danh sách file sai hoặc thiếu.
pub fn verify_install(install: &Path, keys: &[String]) -> Result<(String, Vec<String>), String> {
    let m = installed_manifest(install, keys).ok_or("chưa có bản kê của bản đang cài")?;
    let bad = m
        .files
        .iter()
        .filter(|f| safe_rel(&f.path).and_then(|r| sha256_file(&install.join(r)).ok()).as_deref() != Some(f.sha256.as_str()))
        .map(|f| f.path.clone())
        .collect();
    Ok((m.version, bad))
}

// ---------------- Công cụ cho người phát hành ----------------

/// Tên file khi đăng lên bản phát hành GitHub: thay dấu / bằng "--" (locales/vi.pak thành locales--vi.pak).
pub fn asset_name(path: &str) -> String {
    path.replace('/', "--")
}

/// Tạo cặp khoá ký mới: (khoá bí mật, khoá công khai), dạng hex.
pub fn keygen() -> (String, String) {
    let mut seed = [0u8; 32];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut seed);
    let key = SigningKey::from_bytes(&seed);
    (hex(&key.to_bytes()), hex(key.verifying_key().as_bytes()))
}

/// Lời dặn đi kèm cặp khoá mới. Phải nói rõ dán vào đâu: dán nhầm khoá dự phòng lên khoá chính thì các máy
/// đã cài không nhận bản mới nữa.
pub fn keygen_text(spare: bool, sk: &str, pk: &str) -> String {
    if spare {
        format!("KHOÁ DỰ PHÒNG CỦA DESKWAY\n\n1. Khoá công khai: tạo biến mới (Variables) tên DESKWAY_UPDATE_PUBKEY_SPARE trong repo rồi dán vào:\n{pk}\n\n2. Khoá bí mật: cất vào USB hoặc trình quản lý mật khẩu, không đưa lên GitHub:\n{sk}\n\n3. Cất xong thì xoá file này.\n\nKhông sửa DESKWAY_UPDATE_KEY và DESKWAY_UPDATE_PUBKEY: đó là khoá chính đang dùng. Khoá dự phòng chỉ dùng khi khoá chính mất hoặc lộ.\n")
    } else {
        format!("KHOÁ CHÍNH CỦA DESKWAY\n\nChỉ dùng khi repo chưa có khoá nào. Repo đã có khoá mà dán đè thì các máy đã cài không nhận bản mới nữa.\n\nKhoá bí mật, dán vào secret DESKWAY_UPDATE_KEY rồi xoá file này:\n{sk}\n\nKhoá công khai, dán vào biến DESKWAY_UPDATE_PUBKEY:\n{pk}\n")
    }
}

/// Viết manifest.json và chữ ký vào thư mục. `removed`: các file bản trước có mà bản này bỏ.
pub fn sign_dir(dir: &Path, version: &str, notes: &str, base_url: &str, removed: &[String], secret_hex: &str) -> Result<(), String> {
    let sk = unhex(secret_hex).and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok()).ok_or("khoá bí mật không đúng dạng")?;
    let key = SigningKey::from_bytes(&sk);
    if !version_ok(version) {
        return Err(format!("số phiên bản lạ: {version:?}"));
    }
    fn collect(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                // `.update` là chỗ làm việc của bộ cập nhật (khoá, bản tải dở), không phải một phần của bản phát hành.
                if p.is_dir() && dir == root && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(".update")) {
                    continue;
                }
                if p.is_dir() {
                    collect(root, &p, out);
                } else if let Ok(rel) = p.strip_prefix(root) {
                    out.push(rel.to_path_buf());
                }
            }
        }
    }
    let mut all = Vec::new();
    collect(dir, dir, &mut all);
    all.sort();
    let mut files = Vec::new();
    for rel in all {
        let name = rel.to_string_lossy().replace('\\', "/");
        if name.starts_with("manifest.json") {
            continue;
        }
        if safe_rel(&name).is_none() {
            return Err(format!("tên file không dùng được: {name}"));
        }
        let path = dir.join(&rel);
        files.push(FileEntry {
            sha256: sha256_file(&path).map_err(|e| e.to_string())?,
            size: std::fs::metadata(&path).map_err(|e| e.to_string())?.len(),
            name: asset_name(&name),
            path: name,
        });
    }
    let have: BTreeSet<String> = files.iter().map(|f| f.path.to_lowercase()).collect();
    let remove = removed.iter().filter(|p| !have.contains(&p.to_lowercase())).cloned().collect::<Vec<_>>();
    if let Some(bad) = remove.iter().find(|p| safe_rel(p).is_none()) {
        return Err(format!("đường dẫn cần xoá không dùng được: {bad}"));
    }
    let m = Manifest { version: version.into(), notes: notes.into(), base_url: base_url.into(), files, remove };
    let body = serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?;
    let sig = key.sign(&body);
    std::fs::write(dir.join("manifest.json"), &body).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("manifest.json.sig"), hex(&sig.to_bytes())).map_err(|e| e.to_string())?;
    Ok(())
}

/// Danh sách file đã bỏ: mỗi dòng một đường dẫn, dòng trống và dòng bắt đầu bằng # bỏ qua.
pub fn read_removed(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dw-core-{name}-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    type Tree = BTreeMap<String, Vec<u8>>;
    fn put(dir: &Path, files: &[(&str, &[u8])]) {
        for (p, b) in files {
            std::fs::create_dir_all(dir.join(p).parent().unwrap()).unwrap();
            std::fs::write(dir.join(p), b).unwrap();
        }
    }
    /// Mọi file trong thư mục cài, trừ `.update`.
    fn tree(dir: &Path) -> Tree {
        fn walk(root: &Path, d: &Path, out: &mut Tree) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                if rel == ".update" {
                    continue;
                }
                if p.is_dir() { walk(root, &p, out) } else { out.insert(rel, std::fs::read(&p).unwrap()); }
            }
        }
        let mut t = Tree::new();
        walk(dir, dir, &mut t);
        t
    }

    #[test]
    fn sign_dir_skips_update_workdir() {
        let d = tmp("sign-skip");
        put(&d, &[("Deskway.exe", b"x"), (".update/download.lock", b"")]);
        let (sk, _pk) = keygen();
        sign_dir(&d, "1.2.3", "", "", &[], &sk).unwrap();
        let m = std::fs::read_to_string(d.join("manifest.json")).unwrap();
        assert!(m.contains("Deskway.exe") && !m.contains(".update"));
    }

    const OLD: &[(&str, &[u8])] = &[("Deskway.exe", b"exe 1"), ("Deskway.dll", b"dll 1"), ("libcef.dll", b"cef 1"), ("icudtl.dat", b"same"), ("locales/vi.pak", b"vi"), ("locales/am.pak", b"am"), ("locales/ar.pak", b"ar")];
    const NEW: &[(&str, &[u8])] = &[("Deskway.exe", b"exe 2"), ("Deskway.dll", b"dll 2"), ("libcef.dll", b"cef 2"), ("icudtl.dat", b"same"), ("locales/vi.pak", b"vi"), ("deskway-update.exe", b"upd 2"), ("licenses/CREDITS.html", b"html")];

    struct World {
        inst: PathBuf,
        keys: Vec<String>,
        old: Tree,
        new: Tree,
    }

    /// Máy đang ở 9.0.0 (không có bản kê đã cài, như máy lên từ 0.2.115), đã tải xong 9.0.1.
    fn world(name: &str) -> World {
        let (sk, pk) = keygen();
        let inst = tmp(&format!("{name}-inst"));
        put(&inst, OLD);
        put(&inst, &[("ghi-chu-cua-toi.txt", b"cua nguoi dung")]);
        let old = tree(&inst);
        let rel = tmp(&format!("{name}-rel"));
        put(&rel, NEW);
        sign_dir(&rel, "9.0.1", "", "", &read_removed("# đã bỏ\nlocales/am.pak\n\nlocales/ar.pak\nDESKWAY.EXE\n"), &sk).unwrap();
        let mut new = tree(&rel);
        new.retain(|k, _| !k.starts_with("manifest.json"));
        new.insert("ghi-chu-cua-toi.txt".into(), b"cua nguoi dung".to_vec());
        stage(&inst, &rel, "9.0.1");
        World { inst, keys: vec![pk], old, new }
    }

    fn stage(inst: &Path, rel: &Path, v: &str) {
        let st = staging_dir(inst, v);
        std::fs::create_dir_all(&st).unwrap();
        for f in ["manifest.json", "manifest.json.sig"] {
            std::fs::copy(rel.join(f), st.join(f)).unwrap();
        }
        for (p, b) in tree(rel) {
            // Chỉ file đã đổi mới được tải.
            if !p.starts_with("manifest.json") && std::fs::read(inst.join(&p)).ok().as_ref() != Some(&b) {
                put(&staged_files(inst, v), &[(&p, &b)]);
            }
        }
        set_ready(inst, &Ready { version: v.into(), ..Default::default() }).unwrap();
    }

    fn go(w: &World, cut: Option<usize>) -> (Result<Journal, Fail>, usize) {
        let mut st = Steps { cut_at: cut, ..Default::default() };
        let r = apply(&w.inst, "Deskway.exe", "9.0.0", &w.keys, &mut st);
        (r, st.n)
    }

    #[test]
    fn update_adds_replaces_removes_and_commits() {
        let w = world("ok");
        let (r, n) = go(&w, None);
        assert_eq!(r.unwrap().phase, Phase::Trial);
        assert!(n > 10, "{n}");
        // File thừa đã xoá, file người dùng đặt vào còn nguyên, "DESKWAY.EXE" trong danh sách bỏ không xoá nhầm Deskway.exe.
        assert_eq!(tree(&w.inst), w.new);
        assert_eq!(commit(&w.inst).as_deref(), Some("9.0.1"));
        assert_eq!(commit(&w.inst), None);
        assert_eq!(tree(&w.inst), w.new);
        assert!(!update_dir(&w.inst).join("backup").exists());
        assert_eq!(verify_install(&w.inst, &w.keys).unwrap(), ("9.0.1".into(), vec![]));
        assert_eq!(take_last(&w.inst).map(|l| l.ok), Some(true));
        std::fs::write(w.inst.join("Deskway.dll"), b"x").unwrap();
        assert_eq!(verify_install(&w.inst, &w.keys).unwrap().1, vec!["Deskway.dll"]);
    }

    #[test]
    fn power_cut_at_every_step_returns_to_old_version() {
        // Bước cuối cùng là sau khi đã ghi "chạy thử": xem bài kế tiếp.
        let steps = go(&world("count"), None).1 - 1;
        for k in 1..=steps {
            let w = world("cut");
            let (r, _) = go(&w, Some(k));
            assert_eq!(r, Err(Fail::Cut), "bước {k}");
            match at_startup(&w.inst, "9.0.0") {
                // Trước khi có nhật ký thì chưa đụng gì.
                Startup::Go => assert!(k == 1, "bước {k}"),
                Startup::Repair => {
                    rollback(&w.inst, &mut Steps::default()).unwrap_or_else(|e| panic!("bước {k}: {e}"));
                }
                other => panic!("bước {k}: {other:?}"),
            }
            if journal(&w.inst).is_none() {
                assert_eq!(tree(&w.inst), w.old, "bước {k}");
                // Không phải tải lại: cập nhật lần nữa là xong.
                go(&w, None).0.unwrap_or_else(|e| panic!("lần hai, bước {k}: {e}"));
            }
            assert_eq!(tree(&w.inst), w.new, "bước {k}");
        }
    }

    #[test]
    fn cut_after_swap_is_a_trial_not_a_repair() {
        // Bước cuối: nhật ký đã ghi "chạy thử" rồi mới mất điện. Bản mới đủ và đúng, mở bình thường.
        let steps = go(&world("t0"), None).1;
        let w = world("t1");
        assert_eq!(go(&w, Some(steps)).0, Err(Fail::Cut));
        assert_eq!(tree(&w.inst), w.new);
        assert_eq!(at_startup(&w.inst, "9.0.1"), Startup::Go);
        assert_eq!(commit(&w.inst).as_deref(), Some("9.0.1"));
    }

    #[test]
    fn power_cut_while_rolling_back() {
        let total = {
            let w = world("rb0");
            go(&w, None).0.unwrap();
            let mut st = Steps::default();
            rollback(&w.inst, &mut st).unwrap();
            assert_eq!(tree(&w.inst), w.old);
            st.n
        };
        for k in 1..=total {
            let w = world("rb");
            go(&w, None).0.unwrap();
            // Mất điện lúc đang trả về, rồi mất thêm lần nữa ngay bước sau, rồi mới chạy trọn.
            assert_eq!(rollback(&w.inst, &mut Steps { cut_at: Some(k), ..Default::default() }), Err(Fail::Cut));
            let _ = rollback(&w.inst, &mut Steps { cut_at: Some(2), ..Default::default() });
            if journal(&w.inst).is_some() {
                rollback(&w.inst, &mut Steps::default()).unwrap_or_else(|e| panic!("bước {k}: {e}"));
            }
            assert_eq!(tree(&w.inst), w.old, "bước {k}");
            go(&w, None).0.unwrap();
            assert_eq!(tree(&w.inst), w.new, "bước {k}");
        }
    }

    #[test]
    fn tampered_staging_is_refused() {
        // Sửa file đã tải.
        let w = world("tamper");
        std::fs::write(staged_files(&w.inst, "9.0.1").join("Deskway.dll"), b"evil!").unwrap();
        assert!(go(&w, None).0.unwrap_err().to_string().contains("Deskway.dll"));
        assert_eq!(tree(&w.inst), w.old);
        assert!(pending(&w.inst).is_none());
        // Sửa bản kê cho khớp file đã sửa: chữ ký sai.
        let w = world("tamper2");
        let mp = staging_dir(&w.inst, "9.0.1").join("manifest.json");
        let dll = staged_files(&w.inst, "9.0.1").join("Deskway.dll");
        let good = sha256_file(&dll).unwrap();
        std::fs::write(&dll, b"evil!").unwrap();
        let t = std::fs::read_to_string(&mp).unwrap().replace(&good, &sha256_file(&dll).unwrap());
        std::fs::write(&mp, t).unwrap();
        assert!(go(&w, None).0.unwrap_err().to_string().contains("chữ ký"));
        assert_eq!(tree(&w.inst), w.old);
        // Sửa ready.json để cài lại một bản cũ đã ký: không hạ phiên bản.
        let w = world("tamper3");
        let mut st = Steps::default();
        assert!(apply(&w.inst, "Deskway.exe", "9.0.2", &w.keys, &mut st).unwrap_err().to_string().contains("không mới hơn"));
        assert_eq!(tree(&w.inst), w.old);
        // Thiếu file.
        let w = world("tamper4");
        std::fs::remove_file(staged_files(&w.inst, "9.0.1").join("libcef.dll")).unwrap();
        assert!(go(&w, None).0.is_err());
        assert_eq!(tree(&w.inst), w.old);
    }

    #[test]
    fn spare_key_can_replace_lost_key() {
        let mut w = world("spare");
        let (_, lost) = keygen();
        // Bản đang cài tin hai khoá; bản mới ký bằng khoá thứ hai.
        w.keys.insert(0, lost.clone());
        go(&w, None).0.unwrap();
        // Chỉ có khoá kia thì không nhận.
        let w = world("spare2");
        let mut st = Steps::default();
        assert!(apply(&w.inst, "Deskway.exe", "9.0.0", &[lost], &mut st).is_err());
    }

    #[test]
    fn spare_key_can_be_added_later() {
        // Chưa có khoá dự phòng: chỉ tin khoá chính, vẫn cập nhật bình thường.
        assert_eq!(non_empty(Some("")), None);
        let (main_sk, main_pk) = keygen();
        let (spare_sk, spare_pk) = keygen();
        let inst = tmp("later");
        put(&inst, &[("Deskway.dll", b"1")]);
        let step = |v: &str, from: &str, body: &[u8], sk: &str, keys: &[String]| {
            let rel = tmp(&format!("later-{v}"));
            put(&rel, &[("Deskway.dll", body)]);
            sign_dir(&rel, v, "", "", &[], sk).unwrap();
            let _ = std::fs::remove_dir_all(update_dir(&inst).join("staging"));
            stage(&inst, &rel, v);
            let r = apply(&inst, "Deskway.dll", from, keys, &mut Steps::default());
            if r.is_ok() {
                commit(&inst).unwrap();
            }
            r
        };
        let only_main = [main_pk.clone()];
        step("9.0.1", "9.0.0", b"2", &main_sk, &only_main).unwrap();
        // Bản ký bằng khoá dự phòng chưa được tin.
        assert!(step("9.0.2", "9.0.1", b"3", &spare_sk, &only_main).is_err());
        // Bản sau có thêm khoá dự phòng, vẫn ký bằng khoá chính; từ đó khoá nào ký cũng được.
        step("9.0.2", "9.0.1", b"3", &main_sk, &only_main).unwrap();
        step("9.0.3", "9.0.2", b"4", &spare_sk, &[main_pk, spare_pk]).unwrap();
        assert_eq!(std::fs::read(inst.join("Deskway.dll")).unwrap(), b"4");
    }

    #[test]
    fn keygen_text_says_where_each_half_goes() {
        let t = keygen_text(true, "BIMAT", "CONGKHAI");
        assert!(t.contains("BIMAT") && t.contains("CONGKHAI") && t.contains("Không sửa DESKWAY_UPDATE_KEY"));
        assert!(!t.contains("dán vào secret"));
        assert!(keygen_text(false, "a", "b").contains("Chỉ dùng khi repo chưa có khoá nào"));
    }

    #[test]
    fn new_version_that_never_opens_goes_back() {
        let w = world("dead");
        go(&w, None).0.unwrap();
        for _ in 0..MAX_START_ATTEMPTS {
            assert_eq!(at_startup(&w.inst, "9.0.1"), Startup::Go);
            // Tiến trình chết: hệ điều hành nhả khoá. Trong bài thử phải tự bỏ file khoá.
            std::fs::remove_file(update_dir(&w.inst).join("trial.lock")).unwrap();
        }
        assert_eq!(at_startup(&w.inst, "9.0.1"), Startup::GiveUp);
        give_up(&w.inst, "bản mới không mở lên được", 3, &mut Steps::default()).unwrap();
        assert_eq!(tree(&w.inst), w.old);
        assert!(is_failed(&w.inst, "9.0.1") && !is_failed(&w.inst, "9.0.2"));
        assert!(pending(&w.inst).is_none());
        let l = take_last(&w.inst).unwrap();
        assert!(!l.ok && l.from == "9.0.0" && l.to == "9.0.1");
        assert_eq!(take_last(&w.inst), None);
    }

    #[test]
    fn discarding_a_download_never_touches_a_trial() {
        let w = world("discard");
        go(&w, None).0.unwrap();
        discard_pending(&w.inst);
        assert_eq!(commit(&w.inst).as_deref(), Some("9.0.1"));
        assert_eq!(verify_install(&w.inst, &w.keys).unwrap(), ("9.0.1".into(), vec![]));
    }

    #[test]
    fn opening_twice_quickly_is_not_a_failure() {
        let w = world("twice");
        go(&w, None).0.unwrap();
        assert_eq!(at_startup(&w.inst, "9.0.1"), Startup::Go);
        for _ in 0..5 {
            // Bản đầu vẫn sống (giữ khoá): các lần bấm mở thêm không tính.
            assert_eq!(at_startup(&w.inst, "9.0.1"), Startup::Go);
        }
        assert_eq!(journal(&w.inst).unwrap().attempts, 1);
    }

    #[test]
    fn reinstall_over_a_trial_drops_the_journal() {
        let w = world("over");
        go(&w, None).0.unwrap();
        put(&w.inst, &[("Deskway.dll", b"dll 3")]);
        assert_eq!(at_startup(&w.inst, "9.0.2"), Startup::Go);
        assert!(journal(&w.inst).is_none());
        assert_eq!(std::fs::read(w.inst.join("Deskway.dll")).unwrap(), b"dll 3");
    }

    #[test]
    fn unreadable_journal_never_loses_the_backup() {
        let w = world("junk");
        let (r, _) = go(&w, Some(6));
        assert_eq!(r, Err(Fail::Cut));
        let good = std::fs::read(journal_path(&w.inst)).unwrap();
        std::fs::write(journal_path(&w.inst), b"{hong").unwrap();
        assert_eq!(at_startup(&w.inst, "9.0.0"), Startup::Go);
        assert!(go(&w, None).0.is_err());
        std::fs::write(journal_path(&w.inst), good).unwrap();
        rollback(&w.inst, &mut Steps::default()).unwrap();
        assert_eq!(tree(&w.inst), w.old);
    }

    #[test]
    fn next_update_removes_files_listed_in_previous_manifest() {
        let (sk, pk) = keygen();
        let keys = vec![pk];
        let inst = tmp("prev-inst");
        put(&inst, &[("Deskway.exe", b"1"), ("Deskway.dll", b"1"), ("cu.dll", b"cu"), ("cua-toi.dll", b"toi")]);
        let r1 = tmp("prev-r1");
        put(&r1, &[("Deskway.exe", b"1"), ("Deskway.dll", b"1"), ("cu.dll", b"cu")]);
        sign_dir(&r1, "9.0.0", "", "", &[], &sk).unwrap();
        put_installed(&inst, &std::fs::read(r1.join("manifest.json")).unwrap(), &std::fs::read(r1.join("manifest.json.sig")).unwrap()).unwrap();
        let r2 = tmp("prev-r2");
        put(&r2, &[("Deskway.exe", b"1"), ("Deskway.dll", b"2")]);
        sign_dir(&r2, "9.0.1", "", "", &[], &sk).unwrap();
        stage(&inst, &r2, "9.0.1");
        let j = apply(&inst, "Deskway.exe", "9.0.0", &keys, &mut Steps::default()).unwrap();
        assert_eq!(j.ops.iter().map(|o| (o.path.as_str(), o.kind)).collect::<Vec<_>>(), vec![("Deskway.dll", Kind::Replace), ("cu.dll", Kind::Remove)]);
        assert!(!inst.join("cu.dll").exists() && inst.join("cua-toi.dll").exists());
        rollback(&inst, &mut Steps::default()).unwrap();
        assert!(inst.join("cu.dll").exists());
    }

    #[test]
    fn cleanup_keeps_partial_downloads_of_the_next_version() {
        let inst = tmp("clean");
        put(&inst, &[("Deskway.exe.old-123", b"x"), ("locales/vi.pak.old-9", b"x"), ("Deskway.exe", b"1")]);
        put(&staged_files(&inst, "99.0.0"), &[("libcef.dll.part", b"nua chung")]);
        put(&staged_files(&inst, "0.0.1"), &[("libcef.dll", b"cu")]);
        assert_eq!(at_startup(&inst, VERSION), Startup::Go);
        assert!(staged_files(&inst, "99.0.0").join("libcef.dll.part").exists());
        assert!(!staging_dir(&inst, "0.0.1").exists());
        assert_eq!(tree(&inst).keys().cloned().collect::<Vec<_>>(), vec!["Deskway.exe"]);
    }

    #[test]
    fn versions_paths_and_vars() {
        assert_eq!(non_empty(Some("")), None);
        assert_eq!(non_empty(None), None);
        assert_eq!(non_empty(Some("x")), Some("x"));
        assert!(newer("0.2.0", "0.1.9") && newer("1.0.0", "0.10.0") && !newer("0.1.0", "0.1.0"));
        for bad in ["", "../x", "/etc/x", "C:\\x", "a\\b", "a//b", "./a", "a/../b", ".update/journal.json", ".UPDATE/x", "nul", "CON.txt", "com1.dll", "lpt9", "a.", "a ", "x:y", "a\nb"] {
            assert!(safe_rel(bad).is_none(), "{bad:?}");
        }
        for ok in ["locales/vi.pak", "Deskway.exe", "console.dll", "company.txt", "a/.update"] {
            assert!(safe_rel(ok).is_some(), "{ok:?}");
        }
        for bad in ["", "..", ".1", "1.", "1..2", "1/2", "1\\2", "a"] {
            assert!(!version_ok(bad), "{bad:?}");
        }
        assert!(version_ok("0.2.115"));
        assert!(unhex("é1").is_none());
    }

    #[test]
    fn bad_manifests_are_refused_even_when_signed() {
        let (sk, pk) = keygen();
        let key = SigningKey::from_bytes(&<[u8; 32]>::try_from(unhex(&sk).unwrap().as_slice()).unwrap());
        let f = |p: &str| FileEntry { path: p.into(), sha256: String::new(), size: 0, name: String::new() };
        let m = |v: &str, files: Vec<FileEntry>| Manifest { version: v.into(), notes: String::new(), base_url: String::new(), files, remove: vec![] };
        for (m, good) in [
            (m("1.0.0", vec![f("a"), f("b/c")]), true),
            (m("1.0.0", vec![f("a"), f("A")]), false),
            (m("1.0.0", vec![f("../a")]), false),
            (m("1.0.0", vec![]), false),
            (m("../1", vec![f("a")]), false),
        ] {
            let b = serde_json::to_vec(&m).unwrap();
            let sig = hex(&key.sign(&b).to_bytes());
            assert_eq!(open_manifest(&b, &sig, &[pk.clone()]).is_ok(), good, "{m:?}");
        }
    }
}
