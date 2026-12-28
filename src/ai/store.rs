//! Cài đặt AI (`ai/ai.json`, không có gì bí mật) và khoá API (`ai/ai-key.bin`, mã hoá như kho mật khẩu).
//! Khoá gắn với đúng một địa chỉ: đổi địa chỉ thì khoá cũ bị xoá, để không gửi khoá của hãng này sang chỗ khác.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    /// openai (và mọi địa chỉ tương thích), anthropic, gemini
    pub provider: String,
    /// Địa chỉ gốc, ví dụ https://api.openai.com/v1 hoặc http://localhost:20128/v1
    pub base: String,
    pub model: String,
    pub max_steps: u32,
    pub max_tokens: u64,
    /// Trang người dùng cấm thêm.
    pub blocked: Vec<String>,
    /// Cho chạy ở trang cơ quan nhà nước.
    pub allow_gov: bool,
    /// Người dùng đã đọc và đồng ý gửi nội dung trang tới địa chỉ nào.
    pub consent: String,
}

impl Default for Config {
    fn default() -> Self {
        Config { provider: "openai".into(), base: String::new(), model: String::new(), max_steps: 40, max_tokens: 400_000, blocked: vec![], allow_gov: false, consent: String::new() }
    }
}

pub fn dir(profile: &Path) -> PathBuf {
    profile.join("ai")
}

fn key_path(profile: &Path) -> PathBuf {
    dir(profile).join("ai-key.bin")
}

#[derive(Serialize, Deserialize)]
struct Key {
    base: String,
    key: String,
}

pub fn default_base(provider: &str) -> &'static str {
    match provider {
        "anthropic" => "https://api.anthropic.com",
        "gemini" => "https://generativelanguage.googleapis.com",
        _ => "https://api.openai.com/v1",
    }
}

/// Máy này (127.x, localhost, ::1): cho phép http, để dùng được 9router, Ollama, LM Studio.
pub fn is_loopback(host: &str) -> bool {
    host == "localhost" || host == "[::1]" || host == "::1" || host.parse::<std::net::Ipv4Addr>().map(|a| a.is_loopback()).unwrap_or(false)
}

/// Địa chỉ AI hợp lệ: https, hoặc http trên chính máy này; không kèm tên đăng nhập, tham số.
pub fn check_base(base: &str) -> Result<String, String> {
    let u = url::Url::parse(base.trim()).map_err(|_| "Địa chỉ không đúng dạng, ví dụ đúng: http://localhost:20128/v1".to_string())?;
    let host = u.host_str().unwrap_or("").to_string();
    let ok = match u.scheme() {
        "https" => true,
        "http" => is_loopback(&host),
        _ => false,
    };
    if !ok || host.is_empty() {
        return Err("Địa chỉ phải là https. Chỉ địa chỉ trên chính máy này (localhost) mới dùng được http.".into());
    }
    if !u.username().is_empty() || u.password().is_some() || u.query().is_some() || u.fragment().is_some() {
        return Err("Địa chỉ không được kèm tên đăng nhập hay tham số.".into());
    }
    Ok(u.as_str().trim_end_matches('/').to_string())
}

impl Config {
    pub fn load(profile: &Path) -> Config {
        std::fs::read(dir(profile).join("ai.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, profile: &Path) -> Result<(), String> {
        crate::safefile::write(&dir(profile).join("ai.json"), &serde_json::to_vec_pretty(self).unwrap_or_default()).map_err(|e| e.to_string())
    }

    pub fn base_url(&self) -> String {
        if self.base.is_empty() { default_base(&self.provider).to_string() } else { self.base.clone() }
    }

    /// Nơi nhận dữ liệu, để hiện cho người dùng.
    pub fn target(&self) -> String {
        super::policy::site(&self.base_url()).unwrap_or_default()
    }

    pub fn consented(&self) -> bool {
        !self.consent.is_empty() && self.consent == self.base_url()
    }
}

pub fn save_key(profile: &Path, base: &str, key: &str) -> Result<(), String> {
    let k = key.trim();
    if k.is_empty() {
        forget_key(profile);
        return Ok(());
    }
    if k.len() > 4096 || k.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Khoá có khoảng trắng hoặc ký tự lạ, bạn chép lại giúp.".into());
    }
    let data = serde_json::to_vec(&Key { base: base.into(), key: k.into() }).map_err(|e| e.to_string())?;
    let enc = crate::vault::protect(&data, profile)?;
    // Không giữ bản sao lưu của khoá: xoá khoá là hết, khoá cũ không nằm lại trên đĩa.
    write_atomic(&key_path(profile), &enc)
}

fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Khoá cho đúng địa chỉ này; địa chỉ khác thì coi như không có.
pub fn load_key(profile: &Path, base: &str) -> Option<String> {
    let raw = std::fs::read(key_path(profile)).ok()?;
    let k: Key = serde_json::from_slice(&crate::vault::unprotect(&raw, profile)?).ok()?;
    (k.base == base).then_some(k.key)
}

pub fn forget_key(profile: &Path) {
    let _ = std::fs::remove_file(key_path(profile));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_rules() {
        assert_eq!(check_base("http://localhost:20128/v1/").unwrap(), "http://localhost:20128/v1");
        assert!(check_base("http://127.0.0.1:1234/v1").is_ok());
        assert!(check_base("https://api.anthropic.com").is_ok());
        for bad in ["http://192.168.1.5/v1", "http://localhost.evil.vn/v1", "ftp://a", "abc", "https://a:b@c.vn/v1", "https://a.vn/v1?key=1"] {
            assert!(check_base(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn key_is_encrypted_and_tied_to_address() {
        let d = std::env::temp_dir().join(format!("dw-ai-key-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        save_key(&d, "https://a.vn", "sk-bi-mat-123").unwrap();
        let mut all = Vec::new();
        for e in std::fs::read_dir(dir(&d)).unwrap().flatten() {
            all.extend(std::fs::read(e.path()).unwrap());
        }
        assert!(!String::from_utf8_lossy(&all).contains("bi-mat"));
        assert_eq!(load_key(&d, "https://a.vn").as_deref(), Some("sk-bi-mat-123"));
        assert_eq!(load_key(&d, "https://b.vn"), None);
        assert!(save_key(&d, "https://a.vn", "a b").is_err());
        forget_key(&d);
        assert_eq!(load_key(&d, "https://a.vn"), None);
        assert_eq!(std::fs::read_dir(dir(&d)).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }
}
