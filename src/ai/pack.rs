//! Gói AI rời: một file JSON chứa các trang của bảng AI, có chữ ký Ed25519 bằng chính khoá ký bản cập nhật Deskway.
//! Chỉ tải khi người dùng bật. Mỗi lần mở bảng, chữ ký được kiểm lại và các trang được ghi lại từ gói đã ký,
//! nên file bị sửa trên đĩa không có tác dụng. Gỡ là xoá cả thư mục.

use crate::update::core;
use ed25519_dalek::{Signer, SigningKey};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Phiên bản cầu nối: gói cần đúng số này mới chạy.
pub const API: u32 = 1;
const KIND: &str = "deskway-ai-addon";
pub const FILE: &str = "ai-addon.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pack {
    pub kind: String,
    pub api: u32,
    pub version: String,
    pub files: BTreeMap<String, String>,
}

fn root(profile: &Path) -> PathBuf {
    super::store::dir(profile).join("pack")
}

pub fn panel_path(profile: &Path) -> PathBuf {
    root(profile).join("panel.html")
}

fn name_ok(n: &str) -> bool {
    n.len() < 40 && !n.starts_with('.') && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-') && [".html", ".css", ".js"].iter().any(|e| n.ends_with(e))
}

/// Chữ ký phải khớp một khoá nhúng trong Deskway: khoá chính hoặc khoá dự phòng, như bản cập nhật.
pub fn parse(body: &[u8], sig: &str, keys: &[String]) -> Result<Pack, String> {
    if !keys.iter().any(|k| core::verify(body, sig, k)) {
        return Err("Chữ ký của gói AI không đúng, đã bỏ.".into());
    }
    let p: Pack = serde_json::from_slice(body).map_err(|_| "Gói AI không đọc được.".to_string())?;
    if p.kind != KIND || !p.files.contains_key("panel.html") || !p.files.keys().all(|n| name_ok(n)) {
        return Err("Gói AI không đúng loại.".into());
    }
    if p.api != API {
        return Err(if p.api > API { "Gói AI này cần Deskway mới hơn. Bạn cập nhật Deskway rồi bật lại.".into() } else { "Gói AI đã cũ, cần tải bản mới.".into() });
    }
    Ok(p)
}

fn write_files(profile: &Path, p: &Pack) -> Result<(), String> {
    let d = root(profile);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(&d).map_err(|e| e.to_string())?.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if !p.files.contains_key(&n) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    for (n, body) in &p.files {
        let f = d.join(n);
        if std::fs::read(&f).map(|b| b != body.as_bytes()).unwrap_or(true) {
            std::fs::write(&f, body).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Chỉ ở bản dựng để thử (không có khoá kiểm chữ ký): lấy gói thẳng từ thư mục mã nguồn. Bản phát hành luôn có khoá.
fn dev_dir() -> Option<PathBuf> {
    if !core::trusted_keys().is_empty() {
        return None;
    }
    std::env::var_os("DESKWAY_AI_DEV").map(PathBuf::from)
}

fn keys() -> Result<Vec<String>, String> {
    let k = core::trusted_keys();
    if k.is_empty() { Err("Bản Deskway này không có khoá kiểm chữ ký nên không dùng được gói AI.".into()) } else { Ok(k) }
}

pub fn from_dir(src: &Path, version: &str) -> Result<Pack, String> {
    let mut files = BTreeMap::new();
    for e in std::fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if name_ok(&n) {
            files.insert(n, std::fs::read_to_string(e.path()).map_err(|e| e.to_string())?);
        }
    }
    if !files.contains_key("panel.html") {
        return Err(format!("{} không có panel.html", src.display()));
    }
    Ok(Pack { kind: KIND.into(), api: API, version: version.into(), files })
}

/// Tải, kiểm chữ ký rồi cài. `feed` là địa chỉ bản cập nhật của Deskway.
pub fn install(profile: &Path, feed: &str) -> Result<String, String> {
    if let Some(d) = dev_dir() {
        let p = from_dir(&d, "thu")?;
        write_files(profile, &p)?;
        return Ok(p.version);
    }
    install_signed(profile, feed, &keys()?)
}

fn install_signed(profile: &Path, feed: &str, keys: &[String]) -> Result<String, String> {
    let (body, sig) = crate::update::fetch_signed(feed, FILE).map_err(|e| format!("Không tải được gói AI: {e}"))?;
    let p = parse(&body, &sig, keys)?;
    write_files(profile, &p)?;
    let d = super::store::dir(profile);
    std::fs::write(d.join(FILE), &body).map_err(|e| e.to_string())?;
    std::fs::write(d.join(format!("{FILE}.sig")), sig).map_err(|e| e.to_string())?;
    Ok(p.version)
}

/// Gói đã cài (rẻ, không kiểm chữ ký): để biết có hiện nút AI không.
pub fn installed(profile: &Path) -> bool {
    panel_path(profile).exists()
}

/// Trước khi mở bảng: kiểm chữ ký và ghi lại các trang từ gói đã ký.
pub fn ready(profile: &Path) -> Result<String, String> {
    if let Some(d) = dev_dir() {
        let p = from_dir(&d, "thu")?;
        write_files(profile, &p)?;
        return Ok(p.version);
    }
    let keys = keys()?;
    let d = super::store::dir(profile);
    let body = std::fs::read(d.join(FILE)).map_err(|_| "Chưa cài gói AI.".to_string())?;
    let sig = std::fs::read_to_string(d.join(format!("{FILE}.sig"))).map_err(|_| "Chưa cài gói AI.".to_string())?;
    let p = parse(&body, &sig, &keys)?;
    write_files(profile, &p)?;
    Ok(p.version)
}

pub fn remove(profile: &Path) {
    let _ = std::fs::remove_dir_all(root(profile));
    let d = super::store::dir(profile);
    let _ = std::fs::remove_file(d.join(FILE));
    let _ = std::fs::remove_file(d.join(format!("{FILE}.sig")));
}

fn sign(body: &[u8], secret_hex: &str) -> Result<String, String> {
    let sk = core::unhex(secret_hex.trim()).and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok()).ok_or("khoá bí mật không đúng dạng")?;
    Ok(core::hex(&SigningKey::from_bytes(&sk).sign(body).to_bytes()))
}

/// `deskway --ai-pack <thư mục nguồn> <thư mục ra> <phiên bản>`: dựng và ký gói (chạy trong CI).
pub fn build(src: &Path, out: &Path, version: &str, secret: &str) -> Result<(), String> {
    let body = serde_json::to_vec(&from_dir(src, version)?).map_err(|e| e.to_string())?;
    let sig = sign(&body, secret)?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    std::fs::write(out.join(FILE), body).map_err(|e| e.to_string())?;
    std::fs::write(out.join(format!("{FILE}.sig")), sig).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_pack_only() {
        let d = std::env::temp_dir().join(format!("dw-ai-pack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::write(d.join("src/panel.html"), "<p>ổn</p>").unwrap();
        std::fs::write(d.join("src/a.js"), "1").unwrap();
        std::fs::write(d.join("src/README.md"), "bỏ qua").unwrap();
        let (sk, pk) = core::keygen();
        let pk = vec![core::keygen().1, pk];
        build(&d.join("src"), &d.join("out"), "0.3.1", &sk).unwrap();
        let body = std::fs::read(d.join("out").join(FILE)).unwrap();
        let sig = std::fs::read_to_string(d.join("out").join(format!("{FILE}.sig"))).unwrap();
        let p = parse(&body, &sig, &pk).unwrap();
        assert_eq!((p.version.as_str(), p.files.len()), ("0.3.1", 2));
        let mut bad = body.clone();
        let i = bad.iter().position(|b| *b == b'1').unwrap();
        bad[i] = b'2';
        assert!(parse(&bad, &sig, &pk).is_err());
        assert!(parse(&body, &sig, &[core::keygen().1]).is_err());
        // Bản kê cập nhật Deskway (ký bằng cùng khoá) không dùng làm gói AI được, tên file lạ cũng không.
        for v in [r#"{"version":"1","files":[]}"#, r#"{"kind":"deskway-ai-addon","api":1,"version":"1","files":{"panel.html":"","../x.js":""}}"#, r#"{"kind":"deskway-ai-addon","api":9,"version":"1","files":{"panel.html":""}}"#] {
            let s = sign(v.as_bytes(), &sk).unwrap();
            assert!(parse(v.as_bytes(), &s, &pk).is_err(), "{v}");
        }
        // File trên đĩa bị sửa thì được ghi lại từ gói.
        write_files(&d, &p).unwrap();
        std::fs::write(panel_path(&d), "xấu").unwrap();
        std::fs::write(root(&d).join("la.js"), "xấu").unwrap();
        write_files(&d, &p).unwrap();
        assert_eq!(std::fs::read_to_string(panel_path(&d)).unwrap(), "<p>ổn</p>");
        assert!(!root(&d).join("la.js").exists());
        remove(&d);
        assert!(!installed(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Đường đi thật lúc bấm "Bật AI": tải gói và chữ ký từ máy chủ, kiểm, rồi ghi ra đĩa.
    #[test]
    fn download_and_install() {
        use std::io::{Read, Write};
        let d = std::env::temp_dir().join(format!("dw-ai-tai-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (sk, pk) = core::keygen();
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("addon-ai");
        build(&src, &d.join("may-chu"), "0.3.1", &sk).unwrap();
        let srv = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let feed = format!("http://{}", srv.local_addr().unwrap());
        let dir = d.join("may-chu");
        std::thread::spawn(move || {
            for c in srv.incoming().flatten() {
                let mut c = c;
                let mut buf = [0u8; 4096];
                let n = c.read(&mut buf).unwrap_or(0);
                let name = String::from_utf8_lossy(&buf[..n]).split(' ').nth(1).unwrap_or("/").trim_start_matches('/').to_string();
                let (code, body) = std::fs::read(dir.join(name)).map(|b| ("200 OK", b)).unwrap_or(("404 Not Found", vec![]));
                let _ = c.write_all(format!("HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
                let _ = c.write_all(&body);
            }
        });
        let prof = d.join("ho-so");
        // Sai khoá: không để lại gì trên đĩa.
        assert!(install_signed(&prof, &feed, &[core::keygen().1]).is_err());
        assert!(!installed(&prof));
        assert_eq!(install_signed(&prof, &feed, &[pk]).unwrap(), "0.3.1");
        assert!(installed(&prof));
        assert_eq!(std::fs::read(panel_path(&prof)).unwrap(), std::fs::read(src.join("panel.html")).unwrap());
        // Máy chủ không có gói: báo lỗi, gói đã cài còn nguyên.
        assert!(install_signed(&prof, &format!("{feed}/khong-co"), &[]).is_err());
        assert!(installed(&prof));
        let _ = std::fs::remove_dir_all(&d);
    }
}
