//! Tự cập nhật ngay trong app.
//!
//! Cách làm:
//! 1. Đọc `manifest.json` và chữ ký `manifest.json.sig` từ địa chỉ cập nhật (HTTPS).
//!    Chữ ký Ed25519 phải khớp khoá công khai nhúng lúc biên dịch (biến DESKWAY_UPDATE_PUBKEY),
//!    nên dù máy chủ chứa bản cập nhật bị chiếm cũng không đẩy được file lạ vào máy.
//! 2. So mã băm SHA-256 của từng file với file đang có: chỉ tải file đã đổi.
//!    Thư viện Chromium (khoảng 200 MB) chỉ đổi khi nâng CEF; bản thường chỉ tải deskway.exe và giao diện.
//! 3. Tải vào thư mục `.update/staging`, kiểm lại mã băm và cỡ file.
//! 4. Khi tắt Deskway (hoặc bấm "Khởi động lại"): đổi tên file cũ thành `*.old`, đưa file mới vào chỗ,
//!    mở lại Deskway. Windows cho đổi tên file đang chạy, chỉ không cho xoá, nên không cần chương trình phụ.
//!    Lỗi giữa chừng thì trả lại tên cũ cho mọi file. Lần chạy sau xoá các file `*.old`.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Biến lúc biên dịch: CI có thể truyền chuỗi rỗng (biến chưa đặt), coi như không có.
/// Trước đây chuỗi rỗng làm địa chỉ cập nhật mặc định không bao giờ được dùng (0.1.20–0.1.25).
const fn non_empty(v: Option<&'static str>) -> Option<&'static str> {
    match v {
        Some(s) if !s.is_empty() => Some(s),
        _ => None,
    }
}

/// Phiên bản: CI đặt DESKWAY_BUILD_VERSION (0.1.<số lần build>), chạy tay thì lấy từ Cargo.toml.
pub const VERSION: &str = match non_empty(option_env!("DESKWAY_BUILD_VERSION")) {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
/// Khoá công khai (hex 32 byte) để kiểm chữ ký bản cập nhật. Không có thì tắt tự cập nhật.
pub const PUBKEY: Option<&str> = non_empty(option_env!("DESKWAY_UPDATE_PUBKEY"));
/// Địa chỉ cập nhật của các bản chính thức: bản phát hành mới nhất ở repo công khai deskway-releases.
pub const OFFICIAL_FEED: &str = "https://github.com/khanhbtq99/deskway-releases/releases/latest/download";
/// Địa chỉ thư mục cập nhật mặc định, đặt lúc biên dịch; người dùng đổi được trong settings.json.
pub const DEFAULT_FEED: &str = match non_empty(option_env!("DESKWAY_UPDATE_URL")) {
    Some(u) => u,
    None => OFFICIAL_FEED,
};

/// Địa chỉ cập nhật dùng thật: người dùng đặt thì theo người dùng, không thì mặc định.
pub fn feed_for(user: &str) -> String {
    let u = user.trim();
    if u.is_empty() { DEFAULT_FEED.to_string() } else { u.to_string() }
}

/// Thông tin bản build cho bước kiểm tra trước khi phát hành.
pub fn build_info() -> serde_json::Value {
    serde_json::json!({ "version": VERSION, "feed": DEFAULT_FEED, "pubkey": PUBKEY.unwrap_or("") })
}

/// Chỉ nhận https, trừ máy chủ thử trên chính máy này (bản kê đã ký, file có mã băm, nên vẫn an toàn).
fn feed_ok(feed: &str) -> bool {
    if feed.starts_with("https://") {
        return true;
    }
    let Some(rest) = feed.strip_prefix("http://") else { return false };
    let host = rest.split(['/', ':']).next().unwrap_or("");
    host == "127.0.0.1" || host == "localhost"
}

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
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Ready {
    pub version: String,
    pub notes: String,
    pub files: Vec<String>,
    pub bytes: u64,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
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

pub fn verify(manifest: &[u8], sig_hex: &str, pubkey_hex: &str) -> bool {
    let (Some(pk), Some(sig)) = (unhex(pubkey_hex), unhex(sig_hex)) else { return false };
    let (Ok(pk), Ok(sig)) = (<[u8; 32]>::try_from(pk.as_slice()), <[u8; 64]>::try_from(sig.as_slice())) else { return false };
    let Ok(key) = VerifyingKey::from_bytes(&pk) else { return false };
    key.verify(manifest, &Signature::from_bytes(&sig)).is_ok()
}

/// Đường dẫn an toàn bên trong thư mục cài: không cho `..`, đường dẫn tuyệt đối.
fn safe_rel(path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    if path.is_empty() || p.is_absolute() || path.contains('\\') || path.contains(':') {
        return None;
    }
    if p.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
        return None;
    }
    Some(p.to_path_buf())
}

pub fn install_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}

fn update_dir(install: &Path) -> PathBuf {
    install.join(".update")
}

/// Mã băm đã tính, lưu theo cỡ và giờ sửa file, để không băm lại 200 MB thư viện mỗi lần.
fn cached_hash(install: &Path, cache: &mut BTreeMap<String, (u64, u64, String)>, rel: &str) -> Option<String> {
    let path = install.join(rel);
    let meta = std::fs::metadata(&path).ok()?;
    let mtime = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    if let Some((size, mt, h)) = cache.get(rel) {
        if *size == meta.len() && *mt == mtime {
            return Some(h.clone());
        }
    }
    let h = sha256_file(&path).ok()?;
    cache.insert(rel.to_string(), (meta.len(), mtime, h.clone()));
    Some(h)
}

/// Các file cần tải: file mới hoặc khác mã băm.
pub fn changed_files(install: &Path, m: &Manifest) -> Vec<FileEntry> {
    let cache_path = update_dir(install).join("hashes.json");
    let mut cache: BTreeMap<String, (u64, u64, String)> =
        std::fs::read(&cache_path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let out = m
        .files
        .iter()
        .filter(|f| safe_rel(&f.path).is_some())
        .filter(|f| cached_hash(install, &mut cache, &f.path).as_deref() != Some(f.sha256.as_str()))
        .cloned()
        .collect();
    let _ = std::fs::create_dir_all(update_dir(install));
    let _ = std::fs::write(&cache_path, serde_json::to_vec(&cache).unwrap_or_default());
    out
}

/// Máy khách HTTP dùng TLS của hệ điều hành. ureq 3 mặc định dùng Rustls, mà bản này không bật
/// Rustls, nên gọi ureq::get thẳng với https sẽ panic (lỗi này làm tự cập nhật không chạy được).
/// Dùng kho chứng chỉ của Windows (như Chromium); `webpki` là kho cũ đi kèm ureq, giữ làm đường lùi
/// để máy nào kho Windows lỗi vẫn tự cập nhật được.
pub fn agent() -> ureq::Agent {
    agent_with(false)
}

fn agent_with(webpki: bool) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let roots = if webpki { RootCerts::WebPki } else { RootCerts::PlatformVerifier };
    ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(roots).build())
        .timeout_global(Some(std::time::Duration::from_secs(300)))
        .build()
        .into()
}

fn get(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut res = match agent_with(false).get(url).call() {
        Ok(r) => r,
        Err(first) => agent_with(true).get(url).call().map_err(|e| format!("{url}: {first}; {e}"))?,
    };
    let mut body = Vec::new();
    res.body_mut()
        .as_reader()
        .take(limit)
        .read_to_end(&mut body)
        .map_err(|e| e.to_string())?;
    Ok(body)
}

fn join_url(base: &str, rel: &str) -> String {
    let rel: String = rel.split('/').map(|s| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>().replace('+', "%20")).collect::<Vec<_>>().join("/");
    format!("{}/{}", base.trim_end_matches('/'), rel)
}

pub enum Check {
    Disabled(&'static str),
    UpToDate,
    Ready(Ready),
}

/// Kiểm tra và tải bản mới (chạy ở luồng nền).
pub fn check_and_download(feed: &str) -> Result<Check, String> {
    let Some(pk) = PUBKEY else { return Ok(Check::Disabled("bản này chưa có khoá kiểm chữ ký")) };
    if feed.is_empty() {
        return Ok(Check::Disabled("chưa đặt địa chỉ cập nhật"));
    }
    if !feed_ok(feed) {
        return Err("địa chỉ cập nhật phải là https".into());
    }
    let body = get(&join_url(feed, "manifest.json"), 4 << 20)?;
    let sig = String::from_utf8(get(&join_url(feed, "manifest.json.sig"), 4096)?).map_err(|e| e.to_string())?;
    if !verify(&body, &sig, pk) {
        return Err("chữ ký bản cập nhật không đúng, đã bỏ qua".into());
    }
    let m: Manifest = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    if !newer(&m.version, VERSION) {
        return Ok(Check::UpToDate);
    }
    let install = install_dir();
    let staging = update_dir(&install).join("staging").join(&m.version);
    let base = if m.base_url.is_empty() { feed.to_string() } else { m.base_url.clone() };
    let mut ready = Ready { version: m.version.clone(), notes: m.notes.clone(), ..Default::default() };
    for f in changed_files(&install, &m) {
        let rel = safe_rel(&f.path).ok_or("đường dẫn lạ trong manifest")?;
        let dest = staging.join(&rel);
        let have = dest.exists() && sha256_file(&dest).ok().as_deref() == Some(f.sha256.as_str());
        if !have {
            let remote = if f.name.is_empty() { f.path.as_str() } else { f.name.as_str() };
            let data = get(&join_url(&base, remote), f.size + 1)?;
            if data.len() as u64 != f.size || hex(&Sha256::digest(&data)) != f.sha256 {
                return Err(format!("file {} tải về không khớp mã băm", f.path));
            }
            if let Some(d) = dest.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            std::fs::write(&dest, &data).map_err(|e| e.to_string())?;
        }
        ready.bytes += f.size;
        ready.files.push(f.path.clone());
    }
    std::fs::write(update_dir(&install).join("ready.json"), serde_json::to_vec(&ready).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(Check::Ready(ready))
}

pub fn pending(install: &Path) -> Option<Ready> {
    std::fs::read(update_dir(install).join("ready.json")).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

/// Báo Windows Explorer vẽ lại icon (bản mới có thể đổi icon của Deskway.exe),
/// giống việc trình cài đặt thường làm sau khi cập nhật.
fn refresh_shell_icons() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null());
    }
}

/// Thay file. Trả về Ok(phiên bản mới) nếu đã thay; lỗi thì mọi file giữ nguyên như cũ.
pub fn apply(install: &Path) -> Result<String, String> {
    let ready = pending(install).ok_or("không có bản cập nhật")?;
    let staging = update_dir(install).join("staging").join(&ready.version);
    let mut done: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let result = (|| -> Result<(), String> {
        for f in &ready.files {
            let rel = safe_rel(f).ok_or("đường dẫn lạ")?;
            let src = staging.join(&rel);
            let dst = install.join(&rel);
            if !src.exists() {
                return Err(format!("thiếu file {f}"));
            }
            if let Some(d) = dst.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            let old = if dst.exists() {
                let old = dst.with_file_name(format!("{}.old-{stamp}", dst.file_name().unwrap_or_default().to_string_lossy()));
                std::fs::rename(&dst, &old).map_err(|e| format!("không đổi tên được {f}: {e}"))?;
                Some(old)
            } else {
                None
            };
            done.push((dst.clone(), old));
            std::fs::rename(&src, &dst).map_err(|e| format!("không đưa được {f} vào: {e}"))?;
        }
        Ok(())
    })();
    match result {
        Ok(()) => {
            let _ = std::fs::remove_file(update_dir(install).join("ready.json"));
            let _ = std::fs::remove_dir_all(update_dir(install).join("staging"));
            refresh_shell_icons();
            Ok(ready.version)
        }
        Err(e) => {
            // Trả lại như cũ, file làm sau trả trước.
            for (dst, old) in done.into_iter().rev() {
                if let Some(old) = old {
                    let _ = std::fs::remove_file(&dst);
                    let _ = std::fs::rename(&old, &dst);
                } else {
                    let _ = std::fs::remove_file(&dst);
                }
            }
            Err(e)
        }
    }
}

/// Lúc khởi động: xoá file cũ để lại từ lần cập nhật trước.
pub fn cleanup(install: &Path) {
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

// ---------------- Công cụ cho người phát hành (chạy trong CI) ----------------

/// Tên file khi đăng lên bản phát hành GitHub: thay dấu / bằng "--" (locales/vi.pak thành locales--vi.pak).
pub fn asset_name(path: &str) -> String {
    path.replace('/', "--")
}

/// Ký một khối dữ liệu bằng khoá bí mật (hex), trả về chữ ký hex.
pub fn sign(body: &[u8], secret_hex: &str) -> Result<String, String> {
    let sk = unhex(secret_hex).and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok()).ok_or("khoá bí mật không đúng dạng")?;
    Ok(hex(&SigningKey::from_bytes(&sk).sign(body).to_bytes()))
}

/// Tải một file và chữ ký `.sig` của nó từ địa chỉ cập nhật (chưa kiểm chữ ký).
pub fn fetch_signed(feed: &str, name: &str) -> Result<(Vec<u8>, String), String> {
    if !feed_ok(feed) {
        return Err("địa chỉ cập nhật phải là https".into());
    }
    let body = get(&join_url(feed, name), 4 << 20)?;
    let sig = String::from_utf8(get(&join_url(feed, &format!("{name}.sig")), 4096)?).map_err(|e| e.to_string())?;
    Ok((body, sig))
}

/// `deskway --update-keygen`: in khoá bí mật và khoá công khai mới (hex).
pub fn keygen() -> (String, String) {
    let key = SigningKey::generate(&mut rand_core::OsRng);
    (hex(&key.to_bytes()), hex(key.verifying_key().as_bytes()))
}

/// `deskway --update-sign <thư mục> <phiên bản> [ghi chú]`: viết manifest.json và chữ ký vào thư mục,
/// khoá bí mật lấy từ biến DESKWAY_UPDATE_KEY.
pub fn sign_dir(dir: &Path, version: &str, notes: &str, base_url: &str, secret_hex: &str) -> Result<(), String> {
    let sk = unhex(secret_hex).and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok()).ok_or("khoá bí mật không đúng dạng")?;
    let key = SigningKey::from_bytes(&sk);
    let mut files = Vec::new();
    fn collect(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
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
    for rel in all {
        let name = rel.to_string_lossy().replace('\\', "/");
        if name.starts_with("manifest.json") {
            continue;
        }
        let path = dir.join(&rel);
        files.push(FileEntry {
            sha256: sha256_file(&path).map_err(|e| e.to_string())?,
            size: std::fs::metadata(&path).map_err(|e| e.to_string())?.len(),
            name: asset_name(&name),
            path: name,
        });
    }
    let m = Manifest { version: version.into(), notes: notes.into(), base_url: base_url.into(), files };
    let body = serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?;
    let sig = key.sign(&body);
    std::fs::write(dir.join("manifest.json"), &body).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("manifest.json.sig"), hex(&sig.to_bytes())).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dw-upd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn empty_build_vars_mean_unset() {
        assert_eq!(non_empty(Some("")), None);
        assert_eq!(non_empty(None), None);
        assert_eq!(non_empty(Some("x")), Some("x"));
        assert!(DEFAULT_FEED.starts_with("https://"), "địa chỉ cập nhật mặc định rỗng: {DEFAULT_FEED:?}");
        assert!(!VERSION.is_empty());
        assert_eq!(feed_for(""), DEFAULT_FEED);
        assert_eq!(feed_for("  "), DEFAULT_FEED);
        assert_eq!(feed_for("https://a.b/c"), "https://a.b/c");
        assert!(feed_ok("https://github.com/x"));
        assert!(feed_ok("http://127.0.0.1:8765"));
        assert!(feed_ok("http://localhost/x"));
        assert!(!feed_ok("http://example.com"));
        assert!(!feed_ok("http://127.0.0.1.evil.com/"));
        assert!(!feed_ok("ftp://127.0.0.1"));
    }

    #[test]
    fn sign_verify_and_delta() {
        let (sk, pk) = keygen();
        let rel = tmp("rel");
        std::fs::write(rel.join("deskway.exe"), b"new exe").unwrap();
        std::fs::create_dir_all(rel.join("locales")).unwrap();
        std::fs::write(rel.join("libcef.dll"), b"same big library").unwrap();
        std::fs::write(rel.join("locales/vi.pak"), b"vi").unwrap();
        sign_dir(&rel, "0.2.0", "Ghi chú", "", &sk).unwrap();
        let body = std::fs::read(rel.join("manifest.json")).unwrap();
        let sig = std::fs::read_to_string(rel.join("manifest.json.sig")).unwrap();
        assert!(verify(&body, &sig, &pk));
        let mut bad = body.clone();
        bad[10] ^= 1;
        assert!(!verify(&bad, &sig, &pk));
        let (_, other) = keygen();
        assert!(!verify(&body, &sig, &other));

        // Máy người dùng: đã có libcef.dll giống hệt, deskway.exe cũ. Chỉ phải tải deskway.exe và vi.pak.
        let inst = tmp("inst");
        std::fs::write(inst.join("deskway.exe"), b"old exe").unwrap();
        std::fs::write(inst.join("libcef.dll"), b"same big library").unwrap();
        let m: Manifest = serde_json::from_slice(&body).unwrap();
        let mut ch: Vec<String> = changed_files(&inst, &m).into_iter().map(|f| f.path).collect();
        ch.sort();
        assert_eq!(ch, vec!["deskway.exe", "locales/vi.pak"]);
        assert!(m.files.iter().any(|f| f.name == "locales--vi.pak"));
    }

    #[test]
    fn apply_and_rollback() {
        let inst = tmp("apply");
        std::fs::write(inst.join("deskway.exe"), b"old").unwrap();
        let st = inst.join(".update/staging/0.2.0");
        std::fs::create_dir_all(st.join("ui")).unwrap();
        std::fs::write(st.join("deskway.exe"), b"new").unwrap();
        std::fs::write(st.join("ui/a.css"), b"css").unwrap();
        let ready = Ready { version: "0.2.0".into(), notes: String::new(), files: vec!["deskway.exe".into(), "ui/a.css".into()], bytes: 6 };
        std::fs::write(inst.join(".update/ready.json"), serde_json::to_vec(&ready).unwrap()).unwrap();
        assert_eq!(apply(&inst).unwrap(), "0.2.0");
        assert_eq!(std::fs::read(inst.join("deskway.exe")).unwrap(), b"new");
        assert_eq!(std::fs::read(inst.join("ui/a.css")).unwrap(), b"css");
        cleanup(&inst);
        assert!(std::fs::read_dir(&inst).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().contains(".old-")));

        // Thiếu một file trong bản tải: không đổi gì.
        let st = inst.join(".update/staging/0.3.0");
        std::fs::create_dir_all(&st).unwrap();
        std::fs::write(st.join("deskway.exe"), b"newer").unwrap();
        let ready = Ready { version: "0.3.0".into(), notes: String::new(), files: vec!["deskway.exe".into(), "missing.dll".into()], bytes: 5 };
        std::fs::write(inst.join(".update/ready.json"), serde_json::to_vec(&ready).unwrap()).unwrap();
        assert!(apply(&inst).is_err());
        assert_eq!(std::fs::read(inst.join("deskway.exe")).unwrap(), b"new");
    }

    #[test]
    fn versions_and_paths() {
        assert!(newer("0.2.0", "0.1.9"));
        assert!(newer("1.0.0", "0.10.0"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(safe_rel("../x").is_none());
        assert!(safe_rel("/etc/x").is_none());
        assert!(safe_rel("C:\\\\x").is_none());
        assert!(safe_rel("locales/vi.pak").is_some());
    }
}


/// Gợi ý tìm kiếm của bộ máy đang chọn (như thanh địa chỉ Chrome, Zen). Lỗi mạng thì trả rỗng.
pub fn search_suggestions(engine: &str, q: &str) -> Vec<String> {
    let enc: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
    let url = match engine {
        "duckduckgo" => format!("https://duckduckgo.com/ac/?type=list&q={enc}"),
        "bing" => format!("https://api.bing.com/osjson.aspx?query={enc}"),
        // Cốc Cốc không có địa chỉ gợi ý công khai: dùng của Google.
        // ie/oe: không có thì Google có thể trả bảng mã khác UTF-8 cho tiếng Việt, đọc sẽ lỗi và mất gợi ý.
        _ => format!("https://suggestqueries.google.com/complete/search?client=firefox&hl=vi&ie=utf-8&oe=utf-8&q={enc}"),
    };
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .timeout_global(Some(std::time::Duration::from_secs(3)))
        .build()
        .into();
    let selftest = std::env::var_os("DESKWAY_SELFTEST").is_some();
    let mut res = match agent.get(&url).call() {
        Ok(r) => r,
        Err(e) => {
            if selftest { eprintln!("[deskway-suggest] lỗi mạng: {e}"); }
            return vec![];
        }
    };
    // Đọc thành byte rồi đổi sang chữ, chỗ nào không phải UTF-8 thì thay bằng ký tự thay thế thay vì bỏ cả danh sách.
    let Ok(bytes) = res.body_mut().with_config().limit(64 * 1024).read_to_vec() else { return vec![] };
    let text = String::from_utf8_lossy(&bytes).to_string();
    if selftest { eprintln!("[deskway-suggest] {} byte", bytes.len()); }
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    v.get(1)
        .and_then(|a| a.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).filter(|x| x != q).take(4).collect())
        .unwrap_or_default()
}
