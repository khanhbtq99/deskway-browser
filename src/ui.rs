//! Giao diện thanh bên và trang tab mới, nhúng thẳng vào file chạy.
pub const FILES: &[(&str, &str)] = &[
    ("sidebar.html", include_str!("../ui/sidebar.html")),
    ("sidebar.css", include_str!("../ui/sidebar.css")),
    ("sidebar.js", include_str!("../ui/sidebar.js")),
    ("look.js", include_str!("../ui/look.js")),
    ("calm.css", include_str!("../ui/calm.css")),
    ("calm-settings.css", include_str!("../ui/calm-settings.css")),
    ("calm-newtab.css", include_str!("../ui/calm-newtab.css")),
    ("newtab.html", include_str!("../ui/newtab.html")),
    ("settings.html", include_str!("../ui/settings.html")),
    ("settings.css", include_str!("../ui/settings.css")),
    ("settings.js", include_str!("../ui/settings.js")),
    ("library.html", include_str!("../ui/library.html")),
    ("library.js", include_str!("../ui/library.js")),
    ("blocked.html", include_str!("../ui/blocked.html")),
    ("safety.js", include_str!("../ui/safety.js")),
    ("fonts.css", include_str!("../ui/fonts.css")),
];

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
];

pub const ICON_32: &[u8] = include_bytes!("../assets/icon/deskway-32.png");
pub const ICON_64: &[u8] = include_bytes!("../assets/icon/deskway-64.png");
pub const ICON_256: &[u8] = include_bytes!("../assets/icon/deskway-256.png");

/// Dùng ngay trong tài liệu lỗi của Chromium, không điều hướng tới file cục bộ.
pub const ERROR_HTML: &str = include_str!("../ui/error.html");

pub const ZAP_JS: &str = include_str!("../assets/zap.js");
