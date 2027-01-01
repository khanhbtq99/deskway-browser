//! Cài đặt người dùng, lưu ở `<hồ sơ>/settings.json`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::collections::BTreeMap;

/// Hồ sơ mới theo ngôn ngữ của Windows. Tắt cho tới khi thanh bên và Cài đặt dịch xong (giao diện tiếng Anh phần 3):
/// nếu bật sớm, máy Windows tiếng Anh sẽ có trang nhỏ tiếng Anh nằm trong thanh bên tiếng Việt.
pub const NEW_PROFILE_FOLLOWS_WINDOWS: bool = true;

/// Ngôn ngữ cho hồ sơ mới theo LANGID của Windows: tiếng Việt thì "vi", còn lại "en". 10 bit thấp là mã ngôn ngữ.
pub fn language_for(langid: u16) -> &'static str {
    if langid & 0x03ff == 0x2a { "vi" } else { "en" }
}

fn read_language<'de, D: serde::Deserializer<'de>>(input: D) -> Result<String, D::Error> {
    let value = serde_json::Value::deserialize(input)?;
    Ok(if value == "en" { "en" } else { "vi" }.into())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    #[serde(deserialize_with = "read_language")]
    pub language: String,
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
    /// Theme giao diện: "frost" (gốc), "calm" (Calm Workspace) hoặc "glass" (Liquid Glass). Giá trị lạ thì dùng Frost. Tên hiện ở ui/look.js.
    pub look: String,
    /// Ảnh nền của Liquid Glass: "water", "sand", "bamboo" hoặc "own" (ảnh của người dùng). Theme khác không dùng.
    pub glass_pic: String,
    /// Lúc cất ảnh của người dùng (0: chưa có). Đổi ảnh thì số đổi, để các trang đang mở nạp lại.
    pub glass_own: u64,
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
    /// Quyền chỉ cho lần này, chưa thu lại (hồ sơ, origin, bit). Chromium tự ghi nhớ mọi lần "cho phép", nên Deskway
    /// giữ danh sách này để trả quyền về "hỏi lại"; còn sót (tắt đột ngột) thì thu lại ở lần mở sau.
    pub once_permissions: Vec<(String, String, u32)>,
    /// Bảng web bên cạnh (như thanh nhắn tin của Opera): Zalo, Messenger, Telegram...
    pub panels: Vec<WebPanel>,
    /// Tự lưu trữ (đóng) tab không dùng sau bao nhiêu giờ, như Arc. 0 là tắt.
    pub archive_hours: u32,
    /// Vị trí và kích thước cửa sổ lần trước (x, y, rộng, cao), và có phóng to không.
    pub window: Option<(i32, i32, i32, i32)>,
    pub window_maximized: bool,
    /// Phần tử người dùng đã ẩn theo từng trang (bộ chọn CSS), như Zap của Arc.
    pub zapped: BTreeMap<String, Vec<String>>,
    /// Boosts kiểu Zen: chỉnh màu, phông, CSS riêng cho từng trang.
    pub boosts: BTreeMap<String, Boost>,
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
    /// Kênh cập nhật: "stable" (bản Khánh đã duyệt) hoặc "beta" (bản thử, mới hơn). Giá trị khác coi như "stable".
    pub update_channel: String,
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
    /// Vuốt ngang bằng hai ngón để lùi/tiến trong lịch sử.
    pub history_swipe: bool,
    /// Thanh bên nằm bên phải cửa sổ (Zen có tuỳ chọn này).
    pub sidebar_right: bool,
    /// Thanh bên chỉ còn cột biểu tượng 64 px; rê chuột vào thì hiện đầy đủ đè lên trang.
    pub sidebar_icons: bool,
    /// Liên kết từ tab ghim ra trang khác mở bằng Glance (như Zen).
    pub pinned_glance: bool,
    /// Ghim hay bỏ ghim tiện ích người dùng chọn trong Deskway (id -> ghim). Tiện ích không có ở đây theo
    /// danh sách ghim của Chromium (Chromium tự ghim tiện ích vừa cài từ cửa hàng).
    pub ext_pins: BTreeMap<String, bool>,
    /// Liên kết từ ứng dụng khác mở ở cửa sổ nhỏ riêng (Little Zen).
    pub little_window: bool,
    /// CSS riêng cho giao diện Deskway (thanh bên), như mod giao diện của Zen.
    pub ui_css: String,
    /// Không gian nhận liên kết từ ứng dụng khác; 0 là không gian đang xem.
    pub external_space: u64,
    /// Mở Deskway khi đăng nhập Windows.
    pub launch_on_login: bool,
    /// Thanh bên thu gọn: Ctrl+L, Ctrl+T mở thanh lệnh nổi giữa màn hình (như Zen).
    pub floating_bar: bool,
    /// Tab nóng lạnh: chấm nhiệt độ trên tab, lớp băng cho tab ngủ, dải RAM ở chân thanh bên.
    pub tab_temps: bool,
    /// Bấm Lùi khi tab không còn trang trước: đóng tab, quay về tab đã mở nó.
    pub close_on_back: bool,
    /// Gợi ý tìm kiếm từ bộ máy tìm kiếm khi gõ ở thanh lệnh (gửi chữ đang gõ cho bộ máy đó).
    pub search_suggestions: bool,
    /// Thanh địa chỉ nằm trên trang như trình duyệt thường (false: trong thanh bên, như Zen).
    pub bar_top: bool,
    /// Đang chia cột mà mỗi trang quá hẹp: thanh bên tạm còn cột biểu tượng, hết chia thì trở lại.
    pub split_fold: bool,
    /// Cảnh báo trước khi vào trang lừa đảo, mã độc (so khớp trên máy).
    pub safe_browsing: bool,
    /// Hỏi trước khi giữ file chạy được, lối tắt, ổ đĩa ảo...
    pub safe_downloads: bool,
    /// Không đặt thư mục riêng thì dùng thư mục Tải xuống của hệ thống.
    pub download_dir: Option<PathBuf>,
    /// Hỏi nơi lưu từng file; ảnh chụp luôn dùng thư mục mặc định.
    pub download_ask: bool,
    /// Tên miền người dùng chọn "Không cảnh báo trang này nữa".
    pub safe_sites: Vec<String>,
    /// Gợi ý lần đầu đã thấy: 1 chia, 2 xem nhanh, 4 mặt bàn.
    pub feature_hints_seen: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WebPanel {
    pub name: String,
    pub url: String,
    /// Nhớ ghim bảng; chỉ Calm Workspace dùng.
    #[serde(default)]
    pub pinned: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "vi".into(),
            sleep_minutes: 30,
            search: "google".into(),
            adblock: true,
            allow_sites: vec![],
            lists: crate::blocker::DEFAULT_LISTS.iter().map(|(_, u)| u.to_string()).collect(),
            compact: false,
            sidebar_width: 264,
            theme: "auto".into(),
            look: "frost".into(),
            glass_pic: "water".into(),
            glass_own: 0,
            extension_bar: false,
            memory_mode: "balanced".into(),
            restore_session: true,
            sponsorblock: true,
            sponsorblock_categories: vec!["sponsor".into(), "selfpromo".into(), "interaction".into()],
            site_permissions: Default::default(),
            once_permissions: vec![],
            panels: vec![
                WebPanel { name: "Zalo".into(), url: "https://chat.zalo.me/".into(), pinned: false },
                WebPanel { name: "Messenger".into(), url: "https://www.messenger.com/".into(), pinned: false },
                WebPanel { name: "Telegram".into(), url: "https://web.telegram.org/a/".into(), pinned: false },
            ],
            archive_hours: 0,
            window: None,
            window_maximized: false,
            zapped: BTreeMap::new(),
            boosts: BTreeMap::new(),
            keys: BTreeMap::new(),
            max_awake: 8,
            cold_seconds: 30,
            auto_update: true,
            update_url: String::new(),
            update_channel: "stable".into(),
            autofill_passwords: true,
            offer_save_passwords: true,
            never_save_passwords: vec![],
            ctrl_tab_recent: false,
            auto_pip: true,
            glance_key: "shift".into(),
            history_swipe: true,
            sidebar_right: false,
            sidebar_icons: false,
            pinned_glance: true,
            ext_pins: BTreeMap::new(),
            little_window: false,
            ui_css: String::new(),
            external_space: 0,
            launch_on_login: false,
            floating_bar: true,
            tab_temps: true,
            close_on_back: true,
            search_suggestions: true,
            bar_top: false,
            split_fold: true,
            safe_browsing: true,
            safe_downloads: true,
            download_dir: None,
            download_ask: false,
            safe_sites: vec![],
            feature_hints_seen: 0,
        }
    }
}

impl Settings {
    pub fn path(profile: &Path) -> PathBuf {
        profile.join("settings.json")
    }

    /// File hỏng không bị lặng lẽ thay bằng mặc định rồi ghi đè: xem safefile (để riêng, khôi phục bản sao lưu).
    pub fn load(profile: &Path) -> Settings {
        Self::load_with_language(profile, crate::i18n::windows_language)
    }

    fn load_with_language(profile: &Path, language: impl FnOnce() -> u16) -> Settings {
        let loaded = crate::safefile::load(&Self::path(profile), "Cài đặt", |b| {
            serde_json::from_slice::<Settings>(b.strip_prefix(b"\xEF\xBB\xBF".as_slice()).unwrap_or(b)).ok()
        });
        // Chỉ hồ sơ mới theo Windows (khi đã bật NEW_PROFILE_FOLLOWS_WINDOWS).
        if matches!(loaded, crate::safefile::Loaded::Missing) {
            let language = if NEW_PROFILE_FOLLOWS_WINDOWS { language_for(language()) } else { "vi" };
            return Settings { language: language.into(), ..Self::default() };
        }
        let mut settings = loaded.value().unwrap_or_default();
        crate::keys::normalize(&mut settings.keys, None);
        settings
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
                if obj.contains_key(k) && k != "feature_hints_seen" && k != "glass_own" {
                    obj.insert(k.clone(), val.clone());
                }
            }
        }
        if let Ok(mut next) = serde_json::from_value::<Settings>(cur) {
            // Ba chế độ thanh bên loại trừ nhau. Lệnh bật chỉ biểu tượng thắng
            // tự ẩn cũ; nếu cả hai cùng true (hồ sơ cũ/lệnh trùng), ưu tiên tự ẩn
            // như cách xếp thanh bên trước đây. Ctrl+Shift+S vẫn bật/tắt compact.
            if next.compact && next.sidebar_icons {
                if v.get("sidebar_icons").and_then(serde_json::Value::as_bool) == Some(true)
                    && v.get("compact").and_then(serde_json::Value::as_bool) != Some(true)
                {
                    next.compact = false;
                } else {
                    next.sidebar_icons = false;
                }
            }
            crate::keys::normalize(&mut next.keys, Some(&self.keys));
            *self = next;
        }
        self.sidebar_width = self.sidebar_width.clamp(200, 420);
    }

    /// CSS của Boost cho trang này (nếu có).
    pub fn boost_css(&self, host: &str) -> Option<String> {
        self.boosts.get(host.trim_start_matches("www.")).and_then(Boost::css)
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
    if let Some(d) = crate::store::data_dir() {
        return d;
    }
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Deskway")
}

/// Ghi an toàn có sao lưu xoay vòng và fsync (xem safefile).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    crate::safefile::write(path, bytes)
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
/// Đường dẫn tệp Windows (D:\\thư mục\\tệp.html, D:/..., \\\\máy\\chia sẻ\\...), có thể có ngoặc kép bao quanh
/// như khi dán từ "Copy as path": đổi thành file:///. Trước đây "D:\\x.html" bị coi là tên miền.
pub fn windows_path_url(input: &str) -> Option<String> {
    let t = input.trim();
    let t = t.strip_prefix('"').and_then(|x| x.strip_suffix('"')).unwrap_or(t).trim();
    let b = t.as_bytes();
    let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/');
    let unc = t.starts_with("\\\\") && t[2..].split('\\').next().is_some_and(|h| !h.is_empty()) && t[2..].contains('\\');
    if !drive && !unc {
        return None;
    }
    let mut out = String::from(if drive { "file:///" } else { "file://" });
    let body = if drive { t } else { &t[2..] };
    for (i, ch) in body.chars().enumerate() {
        match ch {
            '\\' => out.push('/'),
            ':' if drive && i == 1 => out.push(':'),
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '.' | '_' | '~' | '/' | '!' | '$' | '&' | '\'' | '(' | ')' | '*' | '+' | ',' | ';' | '=' | '@' => out.push(ch),
            _ => {
                let mut buf = [0u8; 4];
                for byte in ch.encode_utf8(&mut buf).bytes() {
                    out.push_str(&format!("%{byte:02X}"));
                }
            }
        }
    }
    Some(out)
}

pub fn to_url(input: &str, settings: &Settings) -> String {
    let t = input.trim();
    if t.is_empty() {
        return String::new();
    }
    if let Some(u) = windows_path_url(t) {
        return u;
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

/// Các cài đặt mà script trên trang đọc (xem handlers::send_page_config): đổi thì phải gửi lại cho trang đang mở.
pub fn page_config_changed(before: &Settings, after: &Settings) -> bool {
    before.glance_key != after.glance_key || before.history_swipe != after.history_swipe
        || before.adblock != after.adblock || before.allow_sites != after.allow_sites
}

#[cfg(test)]
mod tests {
    #[test]
    fn page_config_resent_when_glance_key_changes() {
        let a = Settings::default();
        let mut b = a.clone();
        assert!(!page_config_changed(&a, &b));
        b.glance_key = "alt".into();
        assert!(page_config_changed(&a, &b));
        let mut c = a.clone();
        c.history_swipe = !a.history_swipe;
        assert!(page_config_changed(&a, &c));
    }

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
        assert_eq!(to_url(r"D:\workspace\Projects\deskway\thu-trackpad.html", &s), "file:///D:/workspace/Projects/deskway/thu-trackpad.html");
        assert_eq!(to_url("D:/a/b.html", &s), "file:///D:/a/b.html");
        assert_eq!(to_url(r#""C:\Users\Khánh\Tài liệu\báo cáo #2 (100%).pdf""#, &s), "file:///C:/Users/Kh%C3%A1nh/T%C3%A0i%20li%E1%BB%87u/b%C3%A1o%20c%C3%A1o%20%232%20(100%25).pdf");
        assert_eq!(to_url(r"\\may-chu\chung\tep.txt", &s), "file://may-chu/chung/tep.txt");
        assert_eq!(to_url(r"  e:\x y.html  ", &s), "file:///e:/x%20y.html");
        assert_eq!(to_url("D:", &s), "https://www.google.com/search?q=D%3A");
        assert_eq!(to_url(r"\\", &s), "https://www.google.com/search?q=%5C%5C");
    }

    #[test]
    fn sidebar_modes_cannot_both_be_enabled() {
        let mut s = Settings::default();
        let mode = |s: &Settings| (s.compact, s.sidebar_icons);
        s.patch(&serde_json::json!({"compact": true}));
        assert_eq!(mode(&s), (true, false));
        s.patch(&serde_json::json!({"sidebar_icons": true}));
        assert_eq!(mode(&s), (false, true));
        s.patch(&serde_json::json!({"compact": true}));
        assert_eq!(mode(&s), (true, false));
        s.patch(&serde_json::json!({"compact": false}));
        assert_eq!(mode(&s), (false, false));
        s.patch(&serde_json::json!({"compact": true, "sidebar_icons": true}));
        assert_eq!(mode(&s), (true, false));
        // Chỉnh trường khác trên hồ sơ cũ có cả hai giữ chế độ hiệu lực cũ.
        s.sidebar_icons = true;
        s.patch(&serde_json::json!({"split_fold": false}));
        assert_eq!(mode(&s), (true, false));
        assert!(!s.split_fold);
        s.patch(&serde_json::json!({"compact": false, "sidebar_icons": true}));
        assert_eq!(mode(&s), (false, true));
        s.patch(&serde_json::json!({"compact": false, "sidebar_icons": false}));
        assert_eq!(mode(&s), (false, false));
    }

    #[test]
    fn feature_hints_default_and_old_patch_do_not_reset_seen_state() {
        let mut s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.feature_hints_seen, 0);
        s.feature_hints_seen = 3;
        s.patch(&serde_json::json!({"feature_hints_seen":0,"theme":"dark"}));
        assert_eq!(s.feature_hints_seen, 3);
        assert_eq!(s.theme, "dark");
        let restored: Settings = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(restored.feature_hints_seen, 3);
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

/// Một Boost: chỉnh giao diện của một trang (như Boosts của Zen và Arc).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Boost {
    /// Phủ màu lên trang (độ màu 0–360), -1 là không phủ.
    pub hue: i32,
    /// Đảo sang nền tối cho trang chưa có chế độ tối.
    pub dark: bool,
    /// Phần trăm, 100 là giữ nguyên.
    pub contrast: u32,
    pub brightness: u32,
    pub saturate: u32,
    /// "", "serif", "sans", "mono".
    pub font: String,
    pub css: String,
}

impl Default for Boost {
    fn default() -> Self {
        Boost { hue: -1, dark: false, contrast: 100, brightness: 100, saturate: 100, font: String::new(), css: String::new() }
    }
}

impl Boost {
    pub fn is_empty(&self) -> bool { *self == Boost::default() }

    pub fn css(&self) -> Option<String> {
        if self.is_empty() { return None; }
        let mut out = String::new();
        let mut filter = String::new();
        if self.dark { filter.push_str("invert(1) hue-rotate(180deg) "); }
        let pct = |n: u32| n.clamp(30, 200);
        if self.contrast != 100 { filter.push_str(&format!("contrast({}%) ", pct(self.contrast))); }
        if self.brightness != 100 { filter.push_str(&format!("brightness({}%) ", pct(self.brightness))); }
        if self.saturate != 100 { filter.push_str(&format!("saturate({}%) ", pct(self.saturate).min(200).max(0))); }
        if !filter.is_empty() {
            out.push_str(&format!("html{{filter:{}!important}}", filter.trim()));
            if self.dark {
                // Ảnh và video đảo lại để giữ màu thật.
                out.push_str("img,video,picture,canvas,iframe,embed,object,[style*=\"background-image\"]{filter:invert(1) hue-rotate(180deg)!important}html{background:#fff!important}");
            }
        }
        if (0..=360).contains(&self.hue) {
            out.push_str(&format!(
                "html::after{{content:\"\";position:fixed;inset:0;pointer-events:none;z-index:2147483647;background:hsl({} 85% 50%);mix-blend-mode:color;opacity:.32}}",
                self.hue
            ));
        }
        let family = match self.font.as_str() {
            "serif" => "Cambria,Georgia,\"Times New Roman\",serif",
            "sans" => "\"Segoe UI\",Inter,Arial,sans-serif",
            "mono" => "\"Cascadia Mono\",Consolas,monospace",
            _ => "",
        };
        if !family.is_empty() {
            out.push_str(&format!(
                "body,body *:not(i):not(code):not(pre):not(kbd):not(samp):not([class*=\"icon\"]):not([class*=\"material\"]):not([class*=\"fa-\"]):not([class*=\"glyph\"]){{font-family:{family}!important}}"
            ));
        }
        let css = self.css.trim();
        if !css.is_empty() && !css.to_ascii_lowercase().contains("</") {
            out.push_str(css);
        }
        if out.is_empty() { None } else { Some(out) }
    }
}

#[cfg(test)]
mod boost_tests {
    use super::*;

    #[test]
    fn empty_boost_adds_nothing() {
        assert_eq!(Boost::default().css(), None);
    }

    #[test]
    fn boost_builds_css() {
        let b = Boost { dark: true, hue: 200, font: "serif".into(), ..Boost::default() };
        let css = b.css().unwrap();
        assert!(css.contains("invert(1)"));
        assert!(css.contains("hsl(200"));
        assert!(css.contains("Cambria"));
        let mut s = Settings::default();
        s.boosts.insert("vnexpress.net".into(), b);
        assert!(s.boost_css("www.vnexpress.net").is_some());
        assert!(s.boost_css("example.com").is_none());
    }
}

#[cfg(test)]
mod look_tests {
    use super::*;

    #[test]
    fn old_settings_file_keeps_frost() {
        // File của bản trước chưa có trường "look": đọc được, theme là Frost, các lựa chọn cũ còn nguyên.
        let s: Settings = serde_json::from_str(r#"{"theme":"dark","sidebar_width":300}"#).unwrap();
        assert_eq!((s.look.as_str(), s.theme.as_str(), s.sidebar_width), ("frost", "dark", 300));
    }

    #[test]
    fn look_and_theme_are_separate() {
        let mut s = Settings::default();
        s.patch(&serde_json::json!({"look": "calm"}));
        assert_eq!((s.look.as_str(), s.theme.as_str()), ("calm", "auto"));
        s.patch(&serde_json::json!({"theme": "light"}));
        assert_eq!((s.look.as_str(), s.theme.as_str()), ("calm", "light"));
        // Ảnh nền đổi được từ trang; dấu "đã có ảnh của bạn" thì chỉ vỏ đặt, sau khi đã kiểm ảnh.
        assert_eq!((s.glass_pic.as_str(), s.glass_own), ("water", 0));
        s.patch(&serde_json::json!({"glass_pic": "sand", "glass_own": 5}));
        assert_eq!((s.glass_pic.as_str(), s.glass_own), ("sand", 0));
        s.patch(&serde_json::json!({"look": "glass"}));
        assert_eq!((s.look.as_str(), s.theme.as_str()), ("glass", "light"));
        s.patch(&serde_json::json!({"look": "calm"}));
        // Bản cũ hơn đọc file mới: trường lạ bị bỏ qua, không hỏng file.
        assert!(serde_json::to_string(&s).unwrap().contains(r#""look":"calm""#));
    }
}

/// Mọi file mà theme nạp thêm lúc chạy đều phải nằm trong danh sách nhúng, không thì theme đó trống trơn.
#[test]
fn look_files_are_embedded() {
    let have = |n: &str| crate::ui::FILES.iter().any(|(f, _)| *f == n);
    for page in ["sidebar.html", "settings.html", "library.html", "newtab.html"] {
        let html = crate::ui::FILES.iter().find(|(f, _)| *f == page).unwrap().1;
        for key in ["data-calm=\"", "data-glass=\""] {
            let file = html.split(key).nth(1).unwrap().split('"').next().unwrap();
            assert!(have(file), "{page}: {file}");
        }
    }
    assert!(have("liquidglass.js") && have("glass.js"));
}

#[test]
fn profile_language() {
    let dir = std::env::temp_dir().join(format!("deskway-language-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let load = |lang| Settings::load_with_language(&dir, || lang).language;
    assert_eq!(language_for(0x042a), "vi");
    assert_eq!(language_for(0x0409), "en");
    assert_eq!(load(0x042a), "vi");
    assert_eq!(load(0x0409), "en");
    let path = Settings::path(&dir);
    std::fs::write(&path, "{}").unwrap();
    assert_eq!(load(0x0409), "vi");
    std::fs::write(&path, r#"{"language":"en"}"#).unwrap();
    assert_eq!(load(0x042a), "en");
    std::fs::write(&path, r#"{"language":"unknown"}"#).unwrap();
    assert_eq!(load(0x0409), "vi");
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn download_settings_default_and_roundtrip() {
    let old: Settings = serde_json::from_str(r#"{"language":"en"}"#).unwrap();
    assert_eq!(old.download_dir, None);
    assert!(!old.download_ask);
    let mut changed = old;
    changed.patch(&serde_json::json!({"download_dir":"D:\\Tải xuống","download_ask":true}));
    assert_eq!(changed.download_dir, Some(PathBuf::from(r"D:\Tải xuống")));
    assert!(changed.download_ask);
    let saved: Settings = serde_json::from_str(&serde_json::to_string(&changed).unwrap()).unwrap();
    assert_eq!(saved.download_dir, changed.download_dir);
    assert!(saved.download_ask);
    changed.patch(&serde_json::json!({"download_dir":null,"download_ask":false}));
    assert_eq!(changed.download_dir, None);
    assert!(!changed.download_ask);
}
