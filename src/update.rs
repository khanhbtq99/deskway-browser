//! Tự cập nhật ngay trong app: phần mạng và phần nối với Deskway. Phần thay file nằm ở update_core.rs.
//!
//! 1. Đọc `manifest.json` và chữ ký `manifest.json.sig` từ địa chỉ của kênh đang chọn (HTTPS).
//!    Chữ ký Ed25519 phải khớp một khoá công khai nhúng lúc biên dịch (khoá chính hoặc khoá dự phòng),
//!    nên dù máy chủ chứa bản cập nhật bị chiếm cũng không đẩy được file lạ vào máy.
//! 2. So mã băm SHA-256 của từng file với file đang có: chỉ tải file đã đổi. Thư viện Chromium (khoảng 300 MB)
//!    chỉ đổi khi nâng CEF; bản thường chỉ tải Deskway.dll và vài file nhỏ.
//! 3. Tải theo luồng thẳng ra đĩa (`*.part`), đứt mạng thì lần sau tải tiếp từ chỗ dở, xong kiểm mã băm.
//! 4. Khi tắt Deskway (hoặc bấm "Khởi động lại"): chép `deskway-update.exe` ra `.update/helper` và chạy nó.
//!    Nó đợi Deskway tắt, kiểm lại chữ ký và băm lại mọi file, thay file theo nhật ký, rồi thử bản mới.
//! 5. Bản mới không mở lên được thì tự quay lại bản cũ và không tự cài lại bản hỏng đó.

#[path = "update_core.rs"]
pub mod core;
pub use self::core::{installed_manifest, keygen, keygen_text, newer, pending, read_removed, sign_dir, take_last, Ready, VERSION};
use crate::i18n::{format as trf, tr};
use self::core::*;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Kênh ổn định: bản phát hành mới nhất ở repo công khai deskway-releases. Bản thử được đăng dạng "pre-release"
/// nên GitHub không tính là mới nhất; nó chỉ vào đây sau khi Khánh duyệt (workflow "Duyệt bản ổn định").
pub const OFFICIAL_FEED: &str = "https://github.com/khanhbtq99/deskway-releases/releases/latest/download";
/// Kênh thử: bản phát hành cố định tên `beta`, chỉ chứa bản kê của bản thử mới nhất.
pub const OFFICIAL_BETA_FEED: &str = "https://github.com/khanhbtq99/deskway-releases/releases/download/beta";
/// Địa chỉ thư mục cập nhật mặc định, đặt lúc biên dịch; người dùng đổi được trong settings.json.
pub const DEFAULT_FEED: &str = match non_empty(option_env!("DESKWAY_UPDATE_URL")) {
    Some(u) => u,
    None => OFFICIAL_FEED,
};

/// Địa chỉ cập nhật dùng thật: người dùng đặt thì theo người dùng, không thì theo kênh.
pub fn feed_for(user: &str, channel: &str) -> String {
    let u = user.trim();
    if !u.is_empty() {
        u.to_string()
    } else if channel != "beta" {
        DEFAULT_FEED.to_string()
    } else if DEFAULT_FEED == OFFICIAL_FEED {
        OFFICIAL_BETA_FEED.to_string()
    } else {
        // Bản dựng để thử trỏ vào máy chủ riêng: kênh thử nằm ở thư mục con beta.
        format!("{}/beta", DEFAULT_FEED.trim_end_matches('/'))
    }
}

/// Bản đã có khoá chính thì `--update-keygen` tạo khoá dự phòng; muốn thay khoá chính phải ghi rõ `--main`.
pub fn keygen_makes_spare(spare: bool, main: bool) -> bool {
    spare || (!main && PUBKEY.is_some())
}

/// Nơi đặt gói AI: cùng chỗ với file của đúng bản Deskway đang chạy, nên cả hai kênh đều lấy được gói khớp phiên bản.
pub fn addon_feed(user: &str, channel: &str) -> String {
    let feed = feed_for(user, channel);
    if feed == OFFICIAL_FEED || feed == OFFICIAL_BETA_FEED {
        return format!("https://github.com/khanhbtq99/deskway-releases/releases/download/v{VERSION}");
    }
    feed
}

fn current_feed() -> String {
    let s = crate::settings_global();
    feed_for(&s.update_url, &s.update_channel)
}

/// Thông tin bản build cho bước kiểm tra trước khi phát hành.
pub fn build_info() -> serde_json::Value {
    serde_json::json!({ "version": VERSION, "feed": DEFAULT_FEED, "beta_feed": feed_for("", "beta"), "pubkey": PUBKEY.unwrap_or(""), "pubkey_spare": PUBKEY_SPARE.unwrap_or("") })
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

pub fn install_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}

/// Mã băm đã tính, lưu theo cỡ và giờ sửa file, để không băm lại 300 MB thư viện mỗi lần kiểm tra.
/// Chỉ dùng để biết cần tải gì; lúc cài mọi file đều được băm lại từ đầu.
type HashCache = std::collections::BTreeMap<String, (u64, u64, String)>;

fn cached_hash(install: &Path, cache: &mut HashCache, rel: &str) -> Option<String> {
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
    let mut cache: HashCache = std::fs::read(&cache_path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let out = m.files.iter().filter(|f| cached_hash(install, &mut cache, &f.path).as_deref() != Some(f.sha256.as_str())).cloned().collect();
    let _ = std::fs::create_dir_all(update_dir(install));
    let _ = std::fs::write(&cache_path, serde_json::to_vec(&cache).unwrap_or_default());
    out
}

// ---------------- Mạng ----------------

/// Máy khách HTTP dùng TLS của hệ điều hành. ureq 3 mặc định dùng Rustls, mà bản này không bật
/// Rustls, nên gọi ureq::get thẳng với https sẽ panic (lỗi này làm tự cập nhật không chạy được).
/// Dùng kho chứng chỉ của Windows (như Chromium); `webpki` là kho cũ đi kèm ureq, giữ làm đường lùi
/// để máy nào kho Windows lỗi vẫn tự cập nhật được.
pub fn agent() -> ureq::Agent {
    agent_with(false, false)
}

/// `big`: tải file lớn. Không đặt hạn cho cả lần tải (300 MB qua mạng chậm lâu hơn mọi hạn hợp lý),
/// chỉ đặt hạn cho từng đoạn; hết hạn thì tải tiếp từ chỗ dở.
fn agent_with(webpki: bool, big: bool) -> ureq::Agent {
    use std::time::Duration;
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let roots = if webpki { RootCerts::WebPki } else { RootCerts::PlatformVerifier };
    let b = ureq::Agent::config_builder().tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(roots).build());
    if big {
        b.timeout_connect(Some(Duration::from_secs(30)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .timeout_recv_body(Some(Duration::from_secs(300)))
            .http_status_as_error(false)
            .build()
            .into()
    } else {
        b.timeout_global(Some(Duration::from_secs(300))).build().into()
    }
}

fn get(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut res = match agent_with(false, false).get(url).call() {
        Ok(r) => r,
        Err(first) => agent_with(true, false).get(url).call().map_err(|e| format!("{url}: {first}; {e}"))?,
    };
    let mut body = Vec::new();
    res.body_mut().as_reader().take(limit).read_to_end(&mut body).map_err(|e| e.to_string())?;
    Ok(body)
}

fn join_url(base: &str, rel: &str) -> String {
    let rel: String = rel.split('/').map(|s| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>().replace('+', "%20")).collect::<Vec<_>>().join("/");
    format!("{}/{}", base.trim_end_matches('/'), rel)
}

/// Tải một file nhỏ (gói AI) và chữ ký `.sig` của nó. Chưa kiểm chữ ký.
pub fn fetch_signed(feed: &str, name: &str) -> Result<(Vec<u8>, String), String> {
    if !feed_ok(feed) {
        return Err(tr("địa chỉ cập nhật phải là https").into());
    }
    let body = get(&join_url(feed, name), 4 << 20)?;
    let sig = String::from_utf8(get(&join_url(feed, &format!("{name}.sig")), 4096)?).map_err(|e| e.to_string())?;
    Ok((body, sig))
}

/// Một lượt tải, nối tiếp vào `part` nếu máy chủ cho phép. Trả về số byte vừa nhận.
fn fetch_into(url: &str, part: &Path, size: u64) -> Result<u64, String> {
    let have = std::fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    let call = |webpki: bool| {
        // identity: không để máy chủ nén, vì vị trí tải tiếp tính theo byte của file gốc.
        let mut r = agent_with(webpki, true).get(url).header("Accept-Encoding", "identity");
        if have > 0 {
            r = r.header("Range", format!("bytes={have}-"));
        }
        r.call()
    };
    let mut res = match call(false) {
        Ok(r) => r,
        Err(first) => call(true).map_err(|e| format!("{first}; {e}"))?,
    };
    let status = res.status().as_u16();
    let resumed = status == 206
        && res.headers().get("content-range").and_then(|v| v.to_str().ok()).map(|v| v.starts_with(&format!("bytes {have}-"))).unwrap_or(false);
    if status != 200 && !resumed {
        if have > 0 {
            // Máy chủ không nhận vị trí này: bỏ phần dở, lượt sau tải từ đầu.
            let _ = std::fs::remove_file(part);
        }
        return Err(trf("máy chủ trả lời {status}", &[("status", &status.to_string())]));
    }
    let mut f = std::fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(part).map_err(|e| trf("không ghi được {path}: {e}", &[("path", &part.display().to_string()), ("e", &e.to_string())]))?;
    // Không nhận quá cỡ đã ghi trong bản kê, để máy chủ lạ không làm đầy ổ đĩa.
    let mut r = res.body_mut().as_reader().take(size + 1 - if resumed { have } else { 0 });
    let mut buf = vec![0u8; 256 * 1024];
    let mut got = 0u64;
    let end = loop {
        match r.read(&mut buf) {
            Ok(0) => break Ok(got),
            Ok(n) => {
                f.write_all(&buf[..n]).map_err(|e| trf("không ghi được {path}: {e}", &[("path", &part.display().to_string()), ("e", &e.to_string())]))?;
                got += n as u64;
            }
            Err(e) => break Err(e.to_string()),
        }
    };
    f.sync_all().map_err(|e| e.to_string())?;
    // Đứt giữa chừng mà đã nhận thêm được thì vẫn là tiến triển: người gọi tải tiếp.
    if got > 0 { Ok(got) } else { end }
}

/// Tải một file ra đĩa, tự tải tiếp khi đứt mạng, và chỉ nhận khi đúng cỡ và mã băm.
fn download(url: &str, dest: &Path, f: &FileEntry) -> Result<(), String> {
    if let Some(d) = dest.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let (mut idle, mut wrong) = (0, 0);
    loop {
        let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if have == f.size && have > 0 || (f.size == 0 && part.exists()) {
            if sha256_file(&part).ok().as_deref() == Some(f.sha256.as_str()) {
                return std::fs::rename(&part, dest).map_err(|e| e.to_string());
            }
        }
        if have >= f.size && part.exists() {
            // Đủ hoặc quá cỡ mà sai mã băm: bỏ hẳn, tải lại từ đầu đúng một lần.
            let _ = std::fs::remove_file(&part);
            wrong += 1;
            if wrong > 1 {
                return Err(trf("file {path} tải về không khớp mã băm", &[("path", &f.path)]));
            }
        }
        match fetch_into(url, &part, f.size) {
            Ok(n) if n > 0 || f.size == 0 => idle = 0,
            other => {
                idle += 1;
                if idle >= 3 {
                    return Err(trf("chưa tải xong {path}: {reason}", &[("path", &f.path), ("reason", &other.err().unwrap_or_else(|| tr("máy chủ không gửi gì").into()))]));
                }
                std::thread::sleep(std::time::Duration::from_secs(2 * idle));
            }
        }
    }
}

pub enum Check {
    Disabled(&'static str),
    UpToDate,
    /// Bản đang dùng mới hơn bản trên kênh (vừa chuyển từ kênh thử về kênh ổn định).
    Ahead(String),
    /// Bản này đã thử và không mở được trên máy này.
    Held(String),
    Ready(Ready),
}

/// Kiểm tra và tải bản mới (chạy ở luồng nền). `manual`: người dùng tự bấm, cho thử lại bản đã lỗi.
/// Bản Microsoft Store: không hỏi, không tải gì, vì Store tự cập nhật và cấm ứng dụng tự thay mã của mình.
pub fn check_and_download(feed: &str, manual: bool) -> Result<Check, String> {
    if crate::store::packaged() {
        return Ok(Check::UpToDate);
    }
    check_in(&install_dir(), feed, &trusted_keys(), VERSION, manual)
}

fn check_in(install: &Path, feed: &str, keys: &[String], current: &str, manual: bool) -> Result<Check, String> {
    if keys.is_empty() {
        return Ok(Check::Disabled(tr("bản này chưa có khoá kiểm chữ ký")));
    }
    if feed.is_empty() {
        return Ok(Check::Disabled(tr("chưa đặt địa chỉ cập nhật")));
    }
    if !feed_ok(feed) {
        return Err(tr("địa chỉ cập nhật phải là https").into());
    }
    let Some(_guard) = lock(install, "download.lock") else {
        return Err(tr("một Deskway khác đang tải bản mới, hoặc không ghi được vào thư mục cài").into());
    };
    let fetch = || -> Result<(Vec<u8>, String, Manifest), String> {
        let body = get(&join_url(feed, "manifest.json"), 4 << 20)?;
        let sig = String::from_utf8(get(&join_url(feed, "manifest.json.sig"), 4096)?).map_err(|e| e.to_string())?;
        let m = open_manifest(&body, &sig, keys)?;
        Ok((body, sig, m))
    };
    // Đúng lúc bản mới đang được đăng thì bản kê và chữ ký có thể lệch nhau vài giây: đợi rồi thử lại một lần.
    let (body, sig, m) = fetch().or_else(|_| {
        std::thread::sleep(std::time::Duration::from_secs(if cfg!(test) { 0 } else { 5 }));
        fetch()
    })?;
    if !newer(&m.version, current) {
        adopt_current(install, &m, &body, &sig, keys);
        return Ok(if newer(current, &m.version) { Check::Ahead(m.version) } else { Check::UpToDate });
    }
    if manual {
        clear_failed(install);
    } else if is_failed(install, &m.version) {
        return Ok(Check::Held(m.version));
    }
    // Bản tải dở của phiên bản khác không còn dùng nữa.
    if let Ok(rd) = std::fs::read_dir(update_dir(install).join("staging")) {
        for e in rd.flatten().filter(|e| e.file_name().to_string_lossy() != m.version) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    let staged = staged_files(install, &m.version);
    let base = if m.base_url.is_empty() { feed.to_string() } else { m.base_url.clone() };
    if !feed_ok(&base) {
        return Err(tr("địa chỉ file cập nhật phải là https").into());
    }
    let mut ready = Ready { version: m.version.clone(), notes: m.notes.clone(), feed: feed.into(), ..Default::default() };
    for f in changed_files(install, &m) {
        let dest = staged.join(safe_rel(&f.path).ok_or(tr("đường dẫn lạ trong bản kê"))?);
        if sha256_file(&dest).ok().as_deref() != Some(f.sha256.as_str()) {
            let _ = std::fs::remove_file(&dest);
            let remote = if f.name.is_empty() { f.path.as_str() } else { f.name.as_str() };
            download(&join_url(&base, remote), &dest, &f)?;
        }
        ready.bytes += f.size;
        ready.files.push(f.path.clone());
    }
    let dir = staging_dir(install, &m.version);
    write_durable(&dir.join("manifest.json"), &body).map_err(|e| e.to_string())?;
    write_durable(&dir.join("manifest.json.sig"), sig.as_bytes()).map_err(|e| e.to_string())?;
    set_ready(install, &ready)?;
    Ok(Check::Ready(ready))
}

/// Bản đang chờ cài, nếu nó đến từ kênh đang chọn. Vừa đổi kênh thì bỏ bản tải từ kênh kia.
pub fn pending_for(install: &Path, feed: &str) -> Option<Ready> {
    if crate::store::packaged() {
        return None;
    }
    // Bản vừa cài xong vẫn còn dấu "sẵn sàng" tới khi được ghi nhận: đó không phải bản đang chờ.
    let r = pending(install).filter(|r| newer(&r.version, VERSION))?;
    if r.feed != feed {
        discard_pending(install);
        return None;
    }
    Some(r)
}

// ---------------- Nối với vòng đời của Deskway ----------------

/// Thanh bên đã hiện: bản mới (nếu đang chạy thử) coi như mở được.
static UI_READY: AtomicBool = AtomicBool::new(false);

/// Chạy chương trình cập nhật từ bản sao của nó.
fn run_helper(install: &Path, exe: &Path, cmd: &str, restart: bool) -> Result<(), String> {
    let mut c = std::process::Command::new(helper_copy(install)?);
    c.arg(cmd).arg("--exe").arg(exe.file_name().unwrap_or_default()).arg("--pid").arg(std::process::id().to_string()).current_dir(update_dir(install));
    if restart {
        c.arg("--restart");
    }
    c.spawn().map(|_| ()).map_err(|e| format!("không chạy được {HELPER}: {e}"))
}

/// Gọi khi tiến trình chính vừa chạy, trước Chromium. Trả về false thì phải thoát ngay:
/// chương trình cập nhật đang sửa thư mục cài và sẽ tự mở lại Deskway.
pub fn startup(exe: Option<&Path>) -> bool {
    if crate::store::packaged() {
        return true;
    }
    let install = install_dir();
    let state = at_startup(&install, VERSION);
    let Some(exe) = exe else { return true };
    match state {
        Startup::Go => true,
        Startup::Relaunch => std::process::Command::new(exe).args(std::env::args_os().skip(1)).spawn().is_err(),
        Startup::Repair | Startup::GiveUp => {
            let cmd = if state == Startup::Repair { "recover" } else { "giveup" };
            match run_helper(&install, exe, cmd, true) {
                Ok(()) => false,
                Err(e) => {
                    // Không còn chương trình cập nhật: tự trả về bản cũ ngay trong tiến trình này rồi mở lại.
                    core::log(&install, &format!("{e}; tự sửa"));
                    match give_up(&install, "lần cập nhật chưa xong", if state == Startup::Repair { 1 } else { 3 }, &mut Steps::default()) {
                        Ok(_) => std::process::Command::new(exe).args(std::env::args_os().skip(1)).spawn().is_err(),
                        Err(e) => {
                            core::log(&install, &format!("chưa sửa được: {e}; vẫn thử mở Deskway"));
                            true
                        }
                    }
                }
            }
        }
    }
}

/// Thanh bên đã sẵn sàng. Đợi thêm vài giây (bản hỏng hay tắt ngay lúc đầu) rồi ghi nhận bản mới.
pub fn ui_ready() {
    if UI_READY.swap(true, Ordering::SeqCst) || crate::store::packaged() {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(5));
        if let Some(v) = commit(&install_dir()) {
            core::log(&install_dir(), &format!("bản {v} mở được, đã ghi nhận"));
        }
    });
}

/// Việc cập nhật lúc Deskway tắt. Trả về true nếu chương trình cập nhật sẽ lo cả việc mở lại.
pub fn at_exit(exe: Option<&Path>, restart: bool) -> bool {
    if crate::store::packaged() {
        return false;
    }
    let install = install_dir();
    if UI_READY.load(Ordering::SeqCst) {
        // Người dùng tắt trước khi hết 5 giây: bản mới đã mở lên và tắt đàng hoàng, thế là được.
        commit(&install);
    }
    // Bản vừa cài chưa được ghi nhận (tắt trước khi thanh bên hiện): để lần mở sau quyết định.
    if journal(&install).is_some() || pending_for(&install, &current_feed()).is_none() {
        return false;
    }
    let Some(exe) = exe else { return false };
    if !install.join(HELPER).exists() {
        // Chương trình cập nhật bị xoá (thường do phần mềm diệt virus): tự thay file như trước.
        // Vẫn có nhật ký và kiểm chữ ký, chỉ không thử được bản mới trước khi tắt.
        let name = exe.file_name().unwrap_or_default().to_string_lossy().to_string();
        if let Err(e) = apply(&install, &name, VERSION, &trusted_keys(), &mut Steps::default()) {
            core::log(&install, &format!("chưa cài được bản mới: {e}"));
        }
        return false;
    }
    match run_helper(&install, exe, "apply", restart) {
        Ok(()) => restart,
        Err(e) => {
            core::log(&install, &format!("chưa cài được bản mới: {e}"));
            false
        }
    }
}

/// Lời báo cho người dùng về lần cập nhật vừa rồi, chỉ có khi bản mới không dùng được.
pub fn last_failure() -> Option<String> {
    if crate::store::packaged() {
        return None;
    }
    let l = take_last(&install_dir()).filter(|l| !l.ok)?;
    Some(trf("Bản {to} không chạy được trên máy này nên Deskway đã quay lại bản {from}. Dữ liệu vẫn nguyên.", &[("to", &l.to), ("from", &l.from)]))
}

/// `Deskway.exe --update-health <file>`: chương trình cập nhật gọi ngay sau khi thay file, để biết Deskway.dll
/// và libcef.dll mới nạp được cùng nhau. Không mở cửa sổ, không đụng hồ sơ.
pub fn health(file: &Path) -> bool {
    std::fs::write(file, VERSION).is_ok()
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::sync::{Arc, Mutex};

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dw-net-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Máy chủ thử: `cut` là số byte gửi rồi cắt kết nối (mỗi yêu cầu một lần), `range` là có cho tải tiếp không.
    fn serve(dir: PathBuf, cut: Option<usize>, range: bool) -> (String, Arc<Mutex<Vec<String>>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(vec![]));
        let log = seen.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { return };
                let mut rd = BufReader::new(s.try_clone().unwrap());
                let (mut first, mut from) = (String::new(), 0usize);
                rd.read_line(&mut first).unwrap();
                loop {
                    let mut h = String::new();
                    if rd.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h.to_lowercase().strip_prefix("range: bytes=") {
                        from = v.trim().trim_end_matches('-').parse().unwrap();
                    }
                }
                let path = first.split(' ').nth(1).unwrap_or("/").trim_start_matches('/').to_string();
                log.lock().unwrap().push(format!("{path}@{from}"));
                let Ok(body) = std::fs::read(dir.join(&path)) else {
                    let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    continue;
                };
                let from = if range { from } else { 0 };
                let rest = &body[from.min(body.len())..];
                let head = if from > 0 { format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {from}-{}/{}\r\n", body.len() - 1, body.len()) } else { "HTTP/1.1 200 OK\r\n".into() };
                let _ = s.write_all(format!("{head}Content-Length: {}\r\nConnection: close\r\n\r\n", rest.len()).as_bytes());
                let n = if path.starts_with("manifest") { rest.len() } else { cut.unwrap_or(rest.len()).min(rest.len()) };
                let _ = s.write_all(&rest[..n]);
            }
        });
        (url, seen)
    }

    fn release(dir: &Path, version: &str, files: &[(&str, &[u8])], removed: &[&str], sk: &str) {
        for (p, b) in files {
            std::fs::create_dir_all(dir.join(p).parent().unwrap()).unwrap();
            std::fs::write(dir.join(p), b).unwrap();
        }
        let removed: Vec<String> = removed.iter().map(|s| s.to_string()).collect();
        sign_dir(dir, version, "Ghi chú", "", &removed, sk).unwrap();
        for (p, b) in files {
            std::fs::write(dir.join(asset_name(p)), b).unwrap();
        }
    }

    #[test]
    fn feeds_and_channels() {
        assert!(DEFAULT_FEED.starts_with("https://"), "địa chỉ cập nhật mặc định rỗng: {DEFAULT_FEED:?}");
        assert!(!VERSION.is_empty());
        assert_eq!(feed_for("", "stable"), OFFICIAL_FEED);
        // Giá trị lạ trong settings.json thì về kênh ổn định, không bao giờ rơi vào kênh thử.
        assert_eq!(feed_for("  ", "gì đó"), OFFICIAL_FEED);
        assert_eq!(feed_for("", "beta"), OFFICIAL_BETA_FEED);
        assert_eq!(feed_for("https://a.b/c", "beta"), "https://a.b/c");
        assert!(feed_ok("https://github.com/x"));
        assert!(feed_ok("http://127.0.0.1:8765"));
        assert!(!feed_ok("http://example.com"));
        assert!(!feed_ok("http://127.0.0.1.evil.com/"));
        assert!(!feed_ok("ftp://127.0.0.1"));
    }

    #[test]
    fn cut_download_resumes() {
        let (sk, pk) = keygen();
        let big: Vec<u8> = (0..700_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let rel = tmp("res-rel");
        release(&rel, "9.0.1", &[("Deskway.dll", &big), ("locales/vi.pak", b"vi")], &[], &sk);
        let inst = tmp("res-inst");
        let (url, seen) = serve(rel, Some(200_000), true);
        let Ok(Check::Ready(r)) = check_in(&inst, &url, &[pk], "9.0.0", false) else { panic!("không tải được") };
        assert_eq!(r.files, vec!["Deskway.dll", "locales/vi.pak"]);
        assert_eq!(std::fs::read(staged_files(&inst, "9.0.1").join("Deskway.dll")).unwrap(), big);
        // Mỗi lần đứt lại tải tiếp đúng chỗ dở, không tải lại từ đầu.
        let dll: Vec<String> = seen.lock().unwrap().iter().filter(|s| s.starts_with("Deskway.dll")).cloned().collect();
        assert_eq!(dll, vec!["Deskway.dll@0", "Deskway.dll@200000", "Deskway.dll@400000", "Deskway.dll@600000"]);
    }

    #[test]
    fn download_continues_after_restart_and_without_range() {
        let (sk, pk) = keygen();
        let big = vec![5u8; 300_000];
        let rel = tmp("part-rel");
        release(&rel, "9.0.1", &[("Deskway.dll", &big)], &[], &sk);
        // Deskway bị tắt giữa lúc tải: phần dở còn trên đĩa, lần mở sau tải tiếp.
        let inst = tmp("part-inst");
        let st = staged_files(&inst, "9.0.1");
        std::fs::create_dir_all(&st).unwrap();
        std::fs::write(st.join("Deskway.dll.part"), &big[..100_000]).unwrap();
        let (url, seen) = serve(rel.clone(), None, true);
        assert!(matches!(check_in(&inst, &url, &[pk.clone()], "9.0.0", false), Ok(Check::Ready(_))));
        assert!(seen.lock().unwrap().contains(&"Deskway.dll@100000".to_string()));
        // Phần dở bị hỏng: bỏ và tải lại từ đầu, không nhận file sai.
        let inst = tmp("part-inst2");
        let st = staged_files(&inst, "9.0.1");
        std::fs::create_dir_all(&st).unwrap();
        std::fs::write(st.join("Deskway.dll.part"), vec![6u8; 100_000]).unwrap();
        assert!(matches!(check_in(&inst, &url, &[pk.clone()], "9.0.0", false), Ok(Check::Ready(_))));
        assert_eq!(std::fs::read(st.join("Deskway.dll")).unwrap(), big);
        // Máy chủ không hỗ trợ tải tiếp.
        let inst = tmp("part-inst3");
        let st = staged_files(&inst, "9.0.1");
        std::fs::create_dir_all(&st).unwrap();
        std::fs::write(st.join("Deskway.dll.part"), &big[..100_000]).unwrap();
        let (url, _) = serve(rel, None, false);
        assert!(matches!(check_in(&inst, &url, &[pk], "9.0.0", false), Ok(Check::Ready(_))));
        assert_eq!(std::fs::read(st.join("Deskway.dll")).unwrap(), big);
    }

    #[test]
    fn wrong_file_or_key_is_refused() {
        let (sk, pk) = keygen();
        let rel = tmp("bad-rel");
        release(&rel, "9.0.1", &[("Deskway.dll", b"that")], &[], &sk);
        let inst = tmp("bad-inst");
        let (url, _) = serve(rel.clone(), None, true);
        let (_, other) = keygen();
        assert!(check_in(&inst, &url, &[other.clone()], "9.0.0", false).is_err());
        assert!(pending(&inst).is_none());
        // Khoá dự phòng khớp là đủ.
        assert!(matches!(check_in(&inst, &url, &[other, pk.clone()], "9.0.0", false), Ok(Check::Ready(_))));
        // Máy chủ đổi nội dung file: không nhận.
        std::fs::write(rel.join("Deskway.dll"), b"evil").unwrap();
        let inst = tmp("bad-inst2");
        assert!(check_in(&inst, &url, &[pk], "9.0.0", false).is_err());
        assert!(pending(&inst).is_none());
    }

    #[test]
    fn held_ahead_and_channel_switch() {
        let (sk, pk) = keygen();
        let rel = tmp("held-rel");
        release(&rel, "9.0.1", &[("Deskway.dll", b"x")], &[], &sk);
        let inst = tmp("held-inst");
        let (url, _) = serve(rel, None, true);
        let keys = [pk];
        assert!(matches!(check_in(&inst, &url, &keys, "9.0.1", false), Ok(Check::UpToDate)));
        assert!(matches!(check_in(&inst, &url, &keys, "9.0.2", false), Ok(Check::Ahead(v)) if v == "9.0.1"));
        record_failure(&inst, "9.0.1", 3);
        assert!(matches!(check_in(&inst, &url, &keys, "9.0.0", false), Ok(Check::Held(_))));
        // Tự bấm Kiểm tra thì thử lại.
        assert!(matches!(check_in(&inst, &url, &keys, "9.0.0", true), Ok(Check::Ready(_))));
        assert!(pending_for(&inst, &url).is_some());
        assert!(pending_for(&inst, "https://kenh.khac").is_none());
        assert!(pending(&inst).is_none(), "đổi kênh phải bỏ bản đã tải");
    }
}
