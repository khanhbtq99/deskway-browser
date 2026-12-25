//! Cài đặt người dùng, lưu ở `<hồ sơ>/settings.json`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Cho tab ngủ sau bao nhiêu phút không dùng. 0 là không bao giờ.
    pub sleep_minutes: u32,
    /// google, duckduckgo, bing, coccoc
    pub search: String,
    pub adblock: bool,
    /// Trang tắt chặn quảng cáo.
    pub allow_sites: Vec<String>,
    /// Danh sách lọc đang bật (địa chỉ).
    pub lists: Vec<String>,
    /// Thanh bên thu gọn chỉ còn biểu tượng (như Compact mode của Zen).
    pub compact: bool,
    pub sidebar_width: i32,
    /// auto, light, dark
    pub theme: String,
    /// Hiện thanh tiện ích mở rộng của Chromium phía trên trang.
    pub extension_bar: bool,
    /// balanced: như Chrome. saver: gộp tiến trình cho cùng một trang (ít RAM hơn khi mở nhiều tab cùng trang).
    pub memory_mode: String,
    pub restore_session: bool,
    /// Tự bỏ qua đoạn tài trợ trong video YouTube (dữ liệu cộng đồng SponsorBlock).
    pub sponsorblock: bool,
    pub sponsorblock_categories: Vec<String>,
    /// Quyền đã nhớ theo trang: origin -> (bit cho phép, bit chặn).
    pub site_permissions: std::collections::BTreeMap<String, (u32, u32)>,
    /// Bảng web bên cạnh (như thanh nhắn tin của Opera): Zalo, Messenger, Telegram...
    pub panels: Vec<WebPanel>,
    /// Tự lưu trữ (đóng) tab không dùng sau bao nhiêu giờ, như Arc. 0 là tắt.
    pub archive_hours: u32,
    /// Vị trí và kích thước cửa sổ lần trước (x, y, rộng, cao), và có phóng to không.
    pub window: Option<(i32, i32, i32, i32)>,
    pub window_maximized: bool,
    /// Phần tử người dùng đã ẩn theo từng trang (bộ chọn CSS), như Zap của Arc.
    pub zapped: BTreeMap<String, Vec<String>>,
    /// Phím tắt người dùng đổi: tên lệnh → tổ hợp (chuỗi rỗng là tắt). Xem keys.rs.
    pub keys: BTreeMap<String, String>,
    /// Số tab được thức cùng lúc (0 = không giới hạn); tab lâu không dùng nhất ngủ trước.
    pub max_awake: u32,
    /// Tab ẩn quá số giây này thì thành tab lạnh (xả bộ nhớ đệm, đóng băng, đẩy bộ nhớ vào vùng nén). 0 = tắt.
    pub cold_seconds: u32,
    /// Tự tải bản mới ở nền; cài khi tắt Deskway.
    pub auto_update: bool,
    /// Địa chỉ thư mục chứa manifest.json của bản cập nhật; trống thì dùng địa chỉ đặt lúc biên dịch.
    pub update_url: String,
    /// Tự điền mật khẩu đã lưu vào trang đăng nhập https.
    pub autofill_passwords: bool,
    /// Hỏi lưu mật khẩu khi đăng nhập một trang.
    pub offer_save_passwords: bool,
    /// Trang đã chọn "Không bao giờ lưu".
    pub never_save_passwords: Vec<String>,
    /// Ctrl+Tab đi theo thứ tự dùng gần nhất thay vì thứ tự danh sách.
    pub ctrl_tab_recent: bool,
    /// Rời tab đang phát video thì video tự nổi (picture-in-picture), quay lại thì thu về.
    pub auto_pip: bool,
    /// Phím giữ khi bấm liên kết để xem nhanh: "shift" (luôn có), thêm "alt" hoặc "ctrl" như Zen.
    pub glance_key: String,
    /// Thanh bên nằm bên phải cửa sổ (Zen có tuỳ chọn này).
    pub sidebar_right: bool,
    /// Thanh bên chỉ còn cột biểu tượng 64 px; rê chuột vào thì hiện đầy đủ đè lên trang.
    pub sidebar_icons: bool,
    /// Mở Deskway khi đăng nhập Windows.
    pub launch_on_login: bool,
    /// Bấm Lùi khi tab không còn trang trước: đóng tab, quay về tab đã mở nó.
    pub close_on_back: bool,
    /// Gợi ý tìm kiếm từ bộ máy tìm kiếm khi gõ ở thanh lệnh (gửi chữ đang gõ cho bộ máy đó).
    pub search_suggestions: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WebPanel {
    pub name: String,
    pub url: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            sleep_minutes: 30,
            search: "google".into(),
            adblock: true,
            allow_sites: vec![],
            lists: crate::blocker::DEFAULT_LISTS.iter().map(|(_, u)| u.to_string()).collect(),
            compact: false,
            sidebar_width: 264,
            theme: "auto".into(),
            extension_bar: false,
            memory_mode: "balanced".into(),
            restore_session: true,
            sponsorblock: true,
            sponsorblock_categories: vec!["sponsor".into(), "selfpromo".into(), "interaction".into()],
            site_permissions: Default::default(),
            panels: vec![
                WebPanel { name: "Zalo".into(), url: "https://chat.zalo.me/".into() },
                WebPanel { name: "Messenger".into(), url: "https://www.messenger.com/".into() },
                WebPanel { name: "Telegram".into(), url: "https://web.telegram.org/a/".into() },
            ],
            archive_hours: 0,
            window: None,
            window_maximized: false,
            zapped: BTreeMap::new(),
            keys: BTreeMap::new(),
            max_awake: 8,
            cold_seconds: 30,
            auto_update: true,
            update_url: String::new(),
            autofill_passwords: true,
            offer_save_passwords: true,
            never_save_passwords: vec![],
            ctrl_tab_recent: false,
            auto_pip: true,
            glance_key: "shift".into(),
            sidebar_right: false,
            sidebar_icons: false,
            launch_on_login: false,
            close_on_back: true,
            search_suggestions: true,
        }
    }
}

impl Settings {
    pub fn path(profile: &Path) -> PathBuf {
        profile.join("settings.json")
    }

    pub fn load(profile: &Path) -> Settings {
        std::fs::read_to_string(Self::path(profile))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, profile: &Path) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = write_atomic(&Self::path(profile), t.as_bytes());
        }
    }

    /// Áp các trường do giao diện gửi lên, bỏ qua giá trị sai kiểu.
    pub fn patch(&mut self, v: &serde_json::Value) {
        let mut cur = serde_json::to_value(&*self).unwrap_or_default();
        if let (Some(obj), Some(p)) = (cur.as_object_mut(), v.as_object()) {
            for (k, val) in p {
                if obj.contains_key(k) {
                    obj.insert(k.clone(), val.clone());
                }
            }
        }
        if let Ok(next) = serde_json::from_value::<Settings>(cur) {
            *self = next;
        }
        self.sidebar_width = self.sidebar_width.clamp(200, 420);
    }

    /// CSS ẩn các phần tử đã zap trên trang này.
    pub fn zap_css(&self, host: &str) -> Option<String> {
        let h = host.trim_start_matches("www.");
        let list = self.zapped.get(h)?;
        let sel: Vec<&str> = list.iter().map(|s| s.as_str()).filter(|s| !s.contains('{') && !s.contains('}')).collect();
        if sel.is_empty() { return None; }
        Some(format!("{}{{display:none!important}}", sel.join(",")))
    }

    pub fn search_url(&self, q: &str) -> String {
        let q: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
        match self.search.as_str() {
            "duckduckgo" => format!("https://duckduckgo.com/?q={q}"),
            "bing" => format!("https://www.bing.com/search?q={q}"),
            "coccoc" => format!("https://coccoc.com/search?query={q}"),
            _ => format!("https://www.google.com/search?q={q}"),
        }
    }
}

pub fn profile_dir() -> PathBuf {
    if let Ok(p) = std::env::var("DESKWAY_PROFILE") {
        return PathBuf::from(p);
    }
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Deskway")
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Từ khoá tìm trên một trang như @youtube của Zen, Firefox: (các tên gọi, địa chỉ tìm, tên hiển thị).
pub const SITE_KEYWORDS: &[(&[&str], &str, &str)] = &[
    (&["yt", "youtube"], "https://www.youtube.com/results?search_query=", "YouTube"),
    (&["w", "wiki"], "https://vi.wikipedia.org/w/index.php?search=", "Wikipedia"),
    (&["gh", "github"], "https://github.com/search?q=", "GitHub"),
    (&["maps", "bando"], "https://www.google.com/maps/search/", "Google Maps"),
    (&["dich", "translate"], "https://translate.google.com/?sl=auto&tl=vi&op=translate&text=", "Google Dịch"),
    (&["g", "google"], "https://www.google.com/search?q=", "Google"),
    (&["b", "bing"], "https://www.bing.com/search?q=", "Bing"),
    (&["ddg", "duckduckgo"], "https://duckduckgo.com/?q=", "DuckDuckGo"),
    (&["img", "anh"], "https://www.google.com/search?tbm=isch&q=", "Ảnh Google"),
];

/// "@yt mèo" → tìm "mèo" trên YouTube.
pub fn keyword_url(t: &str) -> Option<String> {
    let rest = t.strip_prefix('@')?;
    let (kw, q) = rest.split_once(char::is_whitespace)?;
    let q = q.trim();
    if q.is_empty() {
        return None;
    }
    let kw = kw.to_ascii_lowercase();
    let (_, base, _) = SITE_KEYWORDS.iter().find(|(names, _, _)| names.contains(&kw.as_str()))?;
    let enc: String = if base.ends_with("/search/") {
        url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>().replace('+', "%20")
    } else {
        url::form_urlencoded::byte_serialize(q.as_bytes()).collect()
    };
    Some(format!("{base}{enc}"))
}

/// Biến chữ người dùng gõ thành địa chỉ: có dạng tên miền thì mở, không thì tìm kiếm.
pub fn to_url(input: &str, settings: &Settings) -> String {
    let t = input.trim();
    if t.is_empty() {
        return String::new();
    }
    if let Some(u) = keyword_url(t) {
        return u;
    }
    let lower = t.to_ascii_lowercase();
    for scheme in ["http://", "https://", "file://", "chrome://", "about:", "data:", "view-source:", "chrome-extension://"] {
        if lower.starts_with(scheme) {
            return t.to_string();
        }
    }
    if t.contains(char::is_whitespace) {
        return settings.search_url(t);
    }
    let host = t.split(['/', '?', '#']).next().unwrap_or("");
    let host_only = host.rsplit_once(':').map(|(h, p)| if p.chars().all(|c| c.is_ascii_digit()) { h } else { host }).unwrap_or(host);
    if host_only == "localhost" || host_only.parse::<std::net::Ipv4Addr>().is_ok() {
        return format!("http://{t}");
    }
    let looks_domain = host_only.contains('.')
        && !host_only.starts_with('.')
        && !host_only.ends_with('.')
        && host_only.rsplit('.').next().map(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_alphabetic())).unwrap_or(false);
    if looks_domain {
        format!("https://{t}")
    } else {
        settings.search_url(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        let s = Settings::default();
        assert_eq!(to_url("vnexpress.net", &s), "https://vnexpress.net");
        assert_eq!(to_url("github.com/an?x=1", &s), "https://github.com/an?x=1");
        assert_eq!(to_url("localhost:3000", &s), "http://localhost:3000");
        assert_eq!(to_url("192.168.1.1", &s), "http://192.168.1.1");
        assert_eq!(to_url("chrome://extensions", &s), "chrome://extensions");
        assert_eq!(to_url("thời tiết hà nội", &s), "https://www.google.com/search?q=th%E1%BB%9Di+ti%E1%BA%BFt+h%C3%A0+n%E1%BB%99i");
        assert_eq!(to_url("rust", &s), "https://www.google.com/search?q=rust");
        assert_eq!(to_url("@yt nhạc lofi", &s), "https://www.youtube.com/results?search_query=nh%E1%BA%A1c+lofi");
        assert_eq!(to_url("@gh deskway", &s), "https://github.com/search?q=deskway");
        assert_eq!(to_url("@maps hồ gươm", &s), "https://www.google.com/maps/search/h%E1%BB%93%20g%C6%B0%C6%A1m");
        assert_eq!(to_url("@khong co", &s), "https://www.google.com/search?q=%40khong+co");
        assert_eq!(to_url("v1.2", &s), "https://www.google.com/search?q=v1.2");
    }

    #[test]
    fn patch_ignores_bad_fields() {
        let mut s = Settings::default();
        s.patch(&serde_json::json!({"sleep_minutes": 5, "nope": 1, "sidebar_width": 9999}));
        assert_eq!(s.sleep_minutes, 5);
        assert_eq!(s.sidebar_width, 420);
        s.patch(&serde_json::json!({"sleep_minutes": "abc"}));
        assert_eq!(s.sleep_minutes, 5);
    }
}
