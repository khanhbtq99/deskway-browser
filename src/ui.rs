//! Giao diện thanh bên và trang tab mới, nhúng thẳng vào file chạy.
pub const FILES: &[(&str, &str)] = &[
    ("sidebar.html", include_str!("../ui/sidebar.html")),
    ("sidebar.css", include_str!("../ui/sidebar.css")),
    ("sidebar.js", include_str!("../ui/sidebar.js")),
    ("translate-host.html", include_str!("../ui/translate-host.html")),
    ("translate-host.js", include_str!("../ui/translate-host.js")),
    ("panes.js", include_str!("../ui/panes.js")),
    ("look.js", include_str!("../ui/look.js")),
    ("calm.css", include_str!("../ui/calm.css")),
    ("calm-settings.css", include_str!("../ui/calm-settings.css")),
    ("calm-newtab.css", include_str!("../ui/calm-newtab.css")),
    // Liquid Glass: thư viện LiquidGlass (ui/liquidglass.js, xem tools/vendor-liquidglass.sh) và phần của Deskway.
    ("liquidglass.js", include_str!("../ui/liquidglass.js")),
    ("glass.js", include_str!("../ui/glass.js")),
    ("glass.css", include_str!("../ui/glass.css")),
    ("glass-settings.css", include_str!("../ui/glass-settings.css")),
    ("glass-newtab.css", include_str!("../ui/glass-newtab.css")),
    ("newtab.html", include_str!("../ui/newtab.html")),
    ("settings.html", include_str!("../ui/settings.html")),
    ("settings.css", include_str!("../ui/settings.css")),
    ("settings.js", include_str!("../ui/settings.js")),
    ("passwords.js", include_str!("../ui/passwords.js")),
    ("passwords.css", include_str!("../ui/passwords.css")),
    ("library.html", include_str!("../ui/library.html")),
    ("library.js", include_str!("../ui/library.js")),
    ("ai.html", include_str!("../ui/ai.html")),
    ("ai.js", include_str!("../ui/ai.js")),
    ("tab-search.js", include_str!("../ui/tab-search.js")),
    ("ai-mark.js", include_str!("../ui/ai-mark.js")),
    ("blocked.html", include_str!("../ui/blocked.html")),
    ("safety.js", include_str!("../ui/safety.js")),
    ("fonts.css", include_str!("../ui/fonts.css")),
];

/// Một số RequestContext có Accept-Language riêng. Truyền ngôn ngữ hồ sơ
/// trực tiếp, không phụ thuộc vào navigator.language của từng không gian.
pub fn install_language(profile: &std::path::Path, english: bool) -> std::io::Result<()> {
    let dir = profile.join("ui");
    let install = |name: &str, body: &str| {
        let path = dir.join(name);
        if std::fs::read(&path).as_deref().ok() == Some(body.as_bytes()) {
            return Ok(());
        }
        std::fs::write(path, body)
    };
    let script = if english {
        install("en.js", include_str!("../ui/en.js"))?;
        concat!("window.deskwayLanguage = 'en';\n", include_str!("../ui/i18n.js"))
    } else {
        concat!("window.deskwayLanguage = 'vi';\n", include_str!("../ui/i18n.js"))
    };
    install("i18n.js", script)
}

/// Ảnh nền của theme Liquid Glass, mỗi ảnh có bản sáng và bản tối. Vẽ bằng mã của Deskway (tools/anh-nen), không lấy của ai.
pub const PICTURES: &[(&str, &[u8])] = &[
    ("water-light", include_bytes!("../ui/pics/water-light.webp")),
    ("water-dark", include_bytes!("../ui/pics/water-dark.webp")),
    ("sand-light", include_bytes!("../ui/pics/sand-light.webp")),
    ("sand-dark", include_bytes!("../ui/pics/sand-dark.webp")),
    ("bamboo-light", include_bytes!("../ui/pics/bamboo-light.webp")),
    ("bamboo-dark", include_bytes!("../ui/pics/bamboo-dark.webp")),
];

/// Một ảnh gói trong file JS: trang mở bằng file:// không được đọc điểm ảnh của file ảnh (WebGL cần đọc), còn dữ liệu nằm trong
/// JS thì được. `name` là tên cố định trong mã, `b64` chỉ có chữ base64.
pub fn picture_js(name: &str, b64: &str) -> String {
    format!("DwGlass.pic(\"{name}\",\"{b64}\")")
}

/// Ghi các ảnh nền vào hồ sơ, chỉ khi chưa có hoặc đã khác.
pub fn install_pictures(profile: &std::path::Path) -> std::io::Result<()> {
    use base64::Engine;
    let dir = profile.join("ui").join("pics");
    std::fs::create_dir_all(&dir)?;
    // File tạm của lượt nhận ảnh bị ngắt giữa chừng (máy tắt).
    for e in std::fs::read_dir(&dir)?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "moi")) {
        let _ = std::fs::remove_file(e.path());
    }
    for (name, body) in PICTURES {
        let js = picture_js(name, &base64::engine::general_purpose::STANDARD.encode(body));
        let path = dir.join(format!("{name}.js"));
        if std::fs::read(&path).ok().as_deref() != Some(js.as_bytes()) {
            std::fs::write(path, js)?;
        }
    }
    Ok(())
}

/// Phông chữ giống Deskmark (Inter, Space Grotesk, JetBrains Mono; giấy phép SIL OFL 1.1), chỉ phần Latin và tiếng Việt.
pub const FONTS: &[(&str, &[u8])] = &[
    ("fonts/inter-latin.woff2", include_bytes!("../ui/fonts/inter-latin.woff2")),
    ("fonts/inter-vietnamese.woff2", include_bytes!("../ui/fonts/inter-vietnamese.woff2")),
    ("fonts/space-grotesk-latin.woff2", include_bytes!("../ui/fonts/space-grotesk-latin.woff2")),
    ("fonts/space-grotesk-vietnamese.woff2", include_bytes!("../ui/fonts/space-grotesk-vietnamese.woff2")),
    ("fonts/jetbrains-mono-latin.woff2", include_bytes!("../ui/fonts/jetbrains-mono-latin.woff2")),
    ("fonts/jetbrains-mono-vietnamese.woff2", include_bytes!("../ui/fonts/jetbrains-mono-vietnamese.woff2")),
    // Icon Deskway cho logo trong thanh bên và trang cài đặt.
    ("icon-64.png", include_bytes!("../assets/icon/deskway-64.png")),
    // Biểu tượng của các trang nhắn tin ghim sẵn ở đầu thanh bên, lấy từ chính trang đó (messenger.com/favicon.ico trả 404
    // khi chưa đăng nhập, nên trước đây ô Messenger bị trống).
    ("icons/messenger.png", include_bytes!("../ui/icons/messenger.png")),
    ("icons/zalo.png", include_bytes!("../ui/icons/zalo.png")),
    ("icons/telegram.png", include_bytes!("../ui/icons/telegram.png")),
    // Liquid Glass: ảnh nhỏ cho ô chọn ảnh nền, và băng ở hai đầu tab đang ngủ (một ảnh dùng chung cho mọi tab).
    ("pics/water-light.webp", include_bytes!("../ui/pics/water-light-nho.webp")),
    ("pics/water-dark.webp", include_bytes!("../ui/pics/water-dark-nho.webp")),
    ("pics/sand-light.webp", include_bytes!("../ui/pics/sand-light-nho.webp")),
    ("pics/sand-dark.webp", include_bytes!("../ui/pics/sand-dark-nho.webp")),
    ("pics/bamboo-light.webp", include_bytes!("../ui/pics/bamboo-light-nho.webp")),
    ("pics/bamboo-dark.webp", include_bytes!("../ui/pics/bamboo-dark-nho.webp")),
    ("pics/ice-light.webp", include_bytes!("../ui/pics/ice-light.webp")),
    ("pics/ice-dark.webp", include_bytes!("../ui/pics/ice-dark.webp")),
];

pub const ICON_32: &[u8] = include_bytes!("../assets/icon/deskway-32.png");
pub const ICON_64: &[u8] = include_bytes!("../assets/icon/deskway-64.png");
pub const ICON_256: &[u8] = include_bytes!("../assets/icon/deskway-256.png");

/// Dùng ngay trong tài liệu lỗi của Chromium, không điều hướng tới file cục bộ.
pub const ERROR_HTML: ErrorPage = ErrorPage(crate::i18n::english);

pub struct ErrorPage(fn() -> bool);

impl serde::Serialize for ErrorPage {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        const HTML: &str = include_str!("../ui/error.html");
        if !(self.0)() {
            return serializer.serialize_str(HTML);
        }
        // chrome-error không đọc được file://. Chỉ nhúng bảng nhỏ cho trang lỗi.
        let Some((_, tail)) = include_str!("../ui/en.js")
            .split_once("Object.assign(window.deskwayEnglish, ")
        else {
            return serializer.serialize_str(HTML);
        };
        let table = tail.trim().trim_end_matches(");").replace('<', r"\u003c");
        serializer.serialize_str(&HTML.replace("/* deskway-error */ null", &table))
    }
}

/// Lệnh bắt đầu ẩn phần tử: chỉ phát sự kiện để script khởi đầu (giữ `send` trong closure, xem
/// assets/zap.js và app.rs) mở khung chọn. Bản thân sự kiện không mang selector nào.
pub const ZAP_JS: &str = "dispatchEvent(new Event('deskway-zap-start'));";

#[test]
fn error_language() {
    let vi = serde_json::json!(ErrorPage(|| false));
    let en = serde_json::json!(ErrorPage(|| true));
    assert!(!vi.as_str().unwrap().contains("Retry"));
    let html = en.as_str().unwrap();
    assert!(html.contains("Retry"));
    assert!(!html.contains("/* deskway-error */"));
    assert!(!html.contains("Bookmarks"));
}
