//! Vỏ trình duyệt: cửa sổ, thanh bên, khung nội dung, quản lý tab sống / ngủ.
//! Mọi thứ ở đây chạy trên luồng UI của CEF.

use crate::i18n::{format as trf, tr};
use crate::handlers::{self, MainWindowDelegate, TabViewDelegate, UiViewDelegate};
use crate::model::{host_of, now, Session, SpaceId, TabId};
use crate::protocol::{self, Command, Extra};
use crate::settings::{to_url, write_atomic, Settings};
use crate::tasks::{post_ui, post_ui_delayed};
use cef::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::OnceLock;

/// Phần nối AI với CEF (nút, bảng, tab AI đang điều khiển).
#[path = "ai/glue.rs"]
pub mod ai;
mod glass;
mod pane_buttons;
mod pane_layout;
mod passwords;
mod print_preview;
pub(crate) use pane_buttons::pane_keyboard_event;
pub(crate) mod translate;

static UI_URL: OnceLock<String> = OnceLock::new();
static PROFILE: OnceLock<PathBuf> = OnceLock::new();

/// Vị trí con trỏ chuột trên màn hình, đơn vị DIP như bounds_in_screen của CEF.
fn cursor_dip() -> Option<Point> {
    #[cfg(windows)]
    {
        let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
        if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) } == 0 {
            return None;
        }
        return Some(display_convert_screen_point_from_pixels(Some(&Point { x: p.x, y: p.y })));
    }
    #[allow(unreachable_code)]
    None
}

fn esc_down() -> bool {
    #[cfg(windows)]
    unsafe {
        // Bit cao: đang giữ; bit thấp: vừa bấm kể từ lần hỏi trước (bấm nhả rất nhanh vẫn bắt được).
        return windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x1B) as u16 & 0x8001 != 0;
    }
    #[allow(unreachable_code)]
    false
}

/// Nút chuột vẫn đang giữ: kết thúc kéo mà chưa nhả chuột là kéo bị huỷ (Esc), không phải thả.
fn mouse_held() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        return GetAsyncKeyState(0x01) < 0 || GetAsyncKeyState(0x02) < 0;
    }
    #[allow(unreachable_code)]
    false
}

/// Ảnh khung xem trước khi kéo tab vào trang: nền xanh nhạt trong suốt, viền xanh, góc bo.
/// `calm`: màu nhấn của Calm Workspace; `hint`: thêm nhãn "Thả để chia đôi" ở giữa vùng.
fn drop_preview_png(w: u32, h: u32, calm: bool, hint: bool) -> Vec<u8> {
    let (r, g, b) = if calm { (0x3a, 0x63, 0xc9) } else { (0x4c, 0x7d, 0xff) };
    let rad = 12.0f32;
    let mut img = image::RgbaImage::new(w.max(1), h.max(1));
    let (fw, fh) = (w as f32, h as f32);
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let cx = px.clamp(rad, fw - rad);
            let cy = py.clamp(rad, fh - rad);
            let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let inside = (rad - d + 0.5).clamp(0.0, 1.0);
            if inside <= 0.0 {
                continue;
            }
            let edge = px.min(py).min(fw - px).min(fh - py);
            let border = d > rad - 2.5 || edge < 2.5;
            let a = if border { 220.0 } else { 46.0 } * inside;
            img.put_pixel(x, y, image::Rgba([r, g, b, a as u8]));
        }
    }
    if calm && hint {
        if let Ok(label) = image::load_from_memory(include_bytes!("../assets/theme/drop-hint.png")) {
            let (lw, lh) = (label.width(), label.height());
            if lw + 16 < w && lh + 16 < h {
                image::imageops::overlay(&mut img, &label.to_rgba8(), ((w - lw) / 2) as i64, ((h - lh) / 2) as i64);
            }
        }
    }
    let mut out = Vec::new();
    let _ = image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png);
    out
}

/// Địa chỉ trỏ tới file PDF (theo đuôi tên file).
fn is_pdf_url(url: &str) -> bool {
    url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase().ends_with(".pdf")
}

/// Các mức phóng to như Chrome, tính bằng phần trăm.
const ZOOM_STEPS: [u32; 17] = [25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500];

/// Mức phóng to của Chromium (1,2 mũ mức) ra phần trăm, làm tròn.
fn zoom_pct(level: f64) -> u32 {
    (100.0 * 1.2f64.powf(level)).round().clamp(1.0, 1000.0) as u32
}

fn zoom_level_of(pct: u32) -> f64 {
    if pct == 100 { 0.0 } else { (pct as f64 / 100.0).ln() / 1.2f64.ln() }
}

pub fn ui_url() -> String {
    UI_URL.get().cloned().unwrap_or_default()
}

pub fn set_profile(p: PathBuf) {
    let _ = PROFILE.set(p);
}

fn profile() -> PathBuf {
    PROFILE.get().cloned().unwrap_or_else(crate::settings::profile_dir)
}

/// Ghi các file giao diện ra thư mục hồ sơ (chúng được nhúng trong file chạy).
pub fn install_ui() -> String {
    let dir = profile().join("ui");
    let _ = std::fs::create_dir_all(&dir);
    for (name, body) in crate::ui::FILES {
        let path = dir.join(name);
        if std::fs::read(&path).map(|b| b != body.as_bytes()).unwrap_or(true) {
            let _ = std::fs::write(&path, body);
        }
    }
    let _ = std::fs::create_dir_all(dir.join("fonts"));
    let _ = std::fs::create_dir_all(dir.join("icons"));
    let _ = std::fs::create_dir_all(dir.join("pics"));
    for (name, body) in crate::ui::FONTS {
        let path = dir.join(name);
        if std::fs::read(&path).map(|b| b != *body).unwrap_or(true) {
            let _ = std::fs::write(&path, body);
        }
    }
    if let Err(e) = crate::ui::install_pictures(&profile()) {
        eprintln!("Không ghi được ảnh nền: {e}");
    }
    let url = url::Url::from_file_path(dir.join("sidebar.html"))
        .map(|u| u.to_string())
        .unwrap_or_default();
    let _ = UI_URL.set(url.clone());
    url
}

/// Trang cài đặt mở như một tab; đằng sau là file settings.html của Deskway.
pub const SETTINGS_URL: &str = "deskway://settings";

pub fn settings_page_url() -> String {
    ui_url().replace("sidebar.html", "settings.html")
}

/// Trang Thư viện (dấu trang, lịch sử, xoá dữ liệu duyệt), cũng mở như một tab.
pub const LIBRARY_URL: &str = "deskway://library";

/// Trang nội bộ của Deskway: địa chỉ thật, tiêu đề tab.
fn internal_page(url: &str) -> Option<(String, &'static str)> {
    match url {
        SETTINGS_URL => Some((settings_page_url(), tr("Cài đặt"))),
        LIBRARY_URL => Some((ui_url().replace("sidebar.html", "library.html"), tr("Thư viện"))),
        ai::AI_URL => Some((ui_url().replace("sidebar.html", "ai.html"), "AI")),
        _ => None,
    }
}

/// Trang giao diện của chính Deskway (thanh bên, cài đặt) được gửi lệnh cho vỏ.
/// Trang thanh bên (không phải trang cài đặt hay Thư viện dùng chung client).
pub fn is_sidebar_page(url: &str) -> bool {
    // So theo đuôi đường dẫn: địa chỉ file trên Windows có thể khác cách viết (hoa thường, mã hoá ký tự).
    let path = url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    path.starts_with("file:") && path.ends_with("/ui/sidebar.html")
}

/// Ảnh nút cạnh khung xem nhanh: [thường 1x, thường 2x, rê chuột 1x, rê chuột 2x].
macro_rules! glance_png {
    ($k:literal, $t:literal) => {
        [
            include_bytes!(concat!("../assets/glance/", $k, "-", $t, "@1x.png")) as &[u8],
            include_bytes!(concat!("../assets/glance/", $k, "-", $t, "@2x.png")) as &[u8],
            include_bytes!(concat!("../assets/glance/", $k, "-", $t, "-hover@1x.png")) as &[u8],
            include_bytes!(concat!("../assets/glance/", $k, "-", $t, "-hover@2x.png")) as &[u8],
            include_bytes!(concat!("../assets/glance/", $k, "-", $t, "-press@1x.png")) as &[u8],
            include_bytes!(concat!("../assets/glance/", $k, "-", $t, "-press@2x.png")) as &[u8],
        ]
    };
}

/// Chiều cao thanh địa chỉ khi đặt trên trang.
const TOP_BAR_H: i32 = 44;
/// Mép trên của các trang trong khung nội dung: 8 px như Zen, hoặc chừa chỗ cho thanh địa chỉ trên trang.
static TOP_INSET: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(CARD_GAP);
fn top_inset() -> i32 {
    TOP_INSET.load(std::sync::atomic::Ordering::Relaxed)
}

/// Cửa sổ con của thanh bên: một BrowserView cùng tiến trình với thanh bên, nổi trên trang.
struct Pop {
    name: String,
    view: BrowserView,
    ctrl: OverlayController,
    regions: Vec<DraggableRegion>,
    shown: bool,
    focus_requested: bool,
}

/// Nguồn của Glance: tab thật (hoặc bảng web), cửa sổ và hồ sơ đã mở khung.
#[derive(Clone)]
struct PeekSource {
    browser: i32,
    tab: Option<TabId>,
    win: u32,
    space: SpaceId,
    profile: String,
}

pub fn is_ui_page(url: &str, sidebar_url: &str) -> bool {
    if sidebar_url.is_empty() {
        return false;
    }
    let base = sidebar_url.trim_end_matches("sidebar.html");
    let path = url.split(['?', '#']).next().unwrap_or("");
    path == sidebar_url || path == format!("{base}settings.html") || path == format!("{base}library.html") || path == format!("{base}ai.html")
}

fn apply_safety(s: &crate::settings::Settings) {
    crate::safety::set_enabled(s.safe_browsing);
    crate::safety::set_downloads(s.safe_downloads);
    crate::safety::set_always_ok(s.safe_sites.iter().cloned());
}

pub fn newtab_url() -> String {
    ui_url().replace("sidebar.html", "newtab.html")
}

// Mã lệnh phím tắt.
/// Khoảng cách quanh thẻ trang web (Zen dùng 8 px).
const CARD_GAP: i32 = 8;
/// Khe thanh bên khi thu gọn: rộng hơn viền kéo đổi cỡ cửa sổ của Windows (khoảng 6-8 px ở mép trong),
/// để rê chuột ra mép trái vẫn chạm được khe.
const HOVER_STRIP: i32 = 14;
/// Bán kính bo góc khung trang (px ở tỉ lệ 1x).
const CORNER_R: i32 = 8;
/// Bán kính của Calm Workspace.
const CORNER_R_CALM: i32 = 12;

/// Một lớp nổi ở viền khung trang.
struct Corner {
    /// 0..3: góc trên trái, trên phải, dưới trái, dưới phải. 4..7: cạnh trên, dưới, trái, phải của viền trang đang tập trung.
    kind: u8,
    /// Màu nền quanh trang và bán kính lúc tạo; khác hiện tại thì phải tạo lại.
    rgb: u32,
    radius: i32,
    /// Màu viền trang đang tập trung (Calm Workspace, khi chia màn hình); 0 là không viền.
    ring: u32,
    oc: OverlayController,
}

/// Mã điền một lần (không để lại hàm trên trang). `new_pw`: điền mật khẩu mới vào các ô mật khẩu (trang đăng ký).
fn fill_js(user: &str, pass: &str, new_pw: bool) -> String {
    let u = serde_json::to_string(user).unwrap_or_default();
    let p = serde_json::to_string(pass).unwrap_or_default();
    format!("(()=>{{const U={u},P={p},NEW={new_pw};const vis=e=>e&&!e.disabled&&e.offsetParent!==null&&e.getClientRects().length>0;\
const d=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value');const set=(e,v)=>{{if(!e)return;d.set.call(e,v);\
e.dispatchEvent(new Event('input',{{bubbles:true}}));e.dispatchEvent(new Event('change',{{bubbles:true}}));}};\
const pw=[...document.querySelectorAll('input[type=password]')].filter(vis);\
if(NEW){{for(const e of pw){{if((e.getAttribute('autocomplete')||'').includes('current-password'))continue;set(e,P);}}return;}}\
const box=pw.filter(e=>!(e.getAttribute('autocomplete')||'').includes('new-password'))[0];\
const users=[...document.querySelectorAll('input[autocomplete~=username],input[type=email],input[name*=user i],input[name*=login i],input[name*=email i],input[id*=user i],input[id*=email i]')].filter(e=>vis(e)&&e.type!=='password'&&e.type!=='hidden');\
let user=null;if(box){{const all=[...document.querySelectorAll('input')].filter(e=>vis(e)&&['text','email','tel',''].includes(e.type));\
user=all.filter(e=>e.compareDocumentPosition(box)&Node.DOCUMENT_POSITION_FOLLOWING).pop()||users[0];if(!box.value)set(box,P);}}else user=users[0];\
if(U&&user&&!user.value)set(user,U);}})();")
}

/// Mật khẩu mạnh 17 ký tự từ bộ sinh số ngẫu nhiên của hệ điều hành (trước đây trang tự tạo bằng JavaScript).
fn strong_password() -> String {
    use rand_core::RngCore;
    const A: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    const S: &[u8] = b"!@#$%&*-_?";
    let mut r = [0u32; 18];
    for x in r.iter_mut() {
        *x = rand_core::OsRng.next_u32();
    }
    let mut p: String = (0..15).map(|i| A[(r[i] % A.len() as u32) as usize] as char).collect();
    p.insert(8, S[(r[16] % S.len() as u32) as usize] as char);
    p.push(char::from(b'0' + (r[17] % 10) as u8));
    p
}

/// Màu nền này là của giao diện tối?
fn is_dark(rgb: u32) -> bool {
    ((rgb >> 16) & 255) * 299 + ((rgb >> 8) & 255) * 587 + (rgb & 255) * 114 < 128_000
}

/// Nét thẳng của viền trang: dài 4096 px (hơn mọi cỡ trang), dày 1 px, vẽ ở tỉ lệ `scale`.
fn edge_png(color: u32, horizontal: bool, scale: u32) -> Vec<u8> {
    let (long, thin) = (4096 * scale, scale);
    let (w, h) = if horizontal { (long, thin) } else { (thin, long) };
    let c = image::Rgba([(color >> 16) as u8, (color >> 8) as u8, color as u8, 255]);
    let img = image::RgbaImage::from_pixel(w, h, c);
    let mut out = std::io::Cursor::new(Vec::new());
    let _ = img.write_to(&mut out, image::ImageFormat::Png);
    out.into_inner()
}

/// Một khung nổi (thẻ, menu) có chạm vào đường viền của trang `(x, y, rộng, cao)` không: nằm gọn trong trang,
/// cách mép, hay nằm hẳn ngoài trang thì không chạm. Bốn góc tính cả ô bo `radius` px.
fn crosses_frame(c: &Rect, page: (i32, i32, i32, i32), radius: i32) -> bool {
    let (x, y, w, h) = page;
    let hit = |px: i32, py: i32, pw: i32, ph: i32| c.x < px + pw && px < c.x + c.width && c.y < py + ph && py < c.y + c.height;
    hit(x, y, w, 1)
        || hit(x, y + h - 1, w, 1)
        || hit(x, y, 1, h)
        || hit(x + w - 1, y, 1, h)
        || [(x, y), (x + w - radius, y), (x, y + h - radius), (x + w - radius, y + h - radius)].iter().any(|(a, b)| hit(*a, *b, radius, radius))
}

/// Ảnh một góc bo: phần ngoài cung tròn tô màu nền, phần trong trong suốt, khử răng cưa 4x4 mẫu mỗi điểm.
/// Góc: 0 trên trái, 1 trên phải, 2 dưới trái, 3 dưới phải.
/// `ring` khác 0: thêm một nét màu đó dày `line` điểm ảnh, sát phía trong cung.
fn corner_png(rgb: u32, corner: u8, px: u32, ring: u32, line: u32) -> Vec<u8> {
    let r = px as f32;
    let (cx, cy) = match corner { 0 => (r, r), 1 => (0.0, r), 2 => (r, 0.0), _ => (0.0, 0.0) };
    let ch = |c: u32| [(c >> 16) & 255, (c >> 8) & 255, c & 255];
    let (bg, rc) = (ch(rgb), ch(ring));
    let inner = (r - line as f32).max(0.0);
    let mut img = image::RgbaImage::new(px, px);
    const SS: u32 = 4;
    for y in 0..px {
        for x in 0..px {
            let (mut out, mut on) = (0u32, 0u32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let fy = y as f32 + (sy as f32 + 0.5) / SS as f32;
                    let d = (fx - cx).powi(2) + (fy - cy).powi(2);
                    if d > r * r {
                        out += 1;
                    } else if ring != 0 && d > inner * inner {
                        on += 1;
                    }
                }
            }
            let n = (out + on).max(1);
            let mix = |i: usize| if on == 0 { bg[i] as u8 } else { ((bg[i] * out + rc[i] * on) / n) as u8 };
            img.put_pixel(x, y, image::Rgba([mix(0), mix(1), mix(2), ((out + on) * 255 / (SS * SS)) as u8]));
        }
    }
    let mut buf = std::io::Cursor::new(Vec::new());
    let _ = img.write_to(&mut buf, image::ImageFormat::Png);
    buf.into_inner()
}
/// Bề rộng thanh bên khi chỉ còn biểu tượng.
const ICON_STRIP: i32 = 60;
/// Số tab tối đa trong một thư mục sống.
const FEED_CAP: usize = 12;

/// Một BoxLayout duy nhất cho khung nội dung. Lề động nằm ở chính Panel, không tạo lại layout.
fn content_box(horizontal: bool) -> BoxLayoutSettings {
    BoxLayoutSettings {
        horizontal: horizontal as i32,
        between_child_spacing: CARD_GAP,
        cross_axis_alignment: AxisAlignment::STRETCH,
        ..Default::default()
    }
}

/// Cùng lề với pane_rects và reserved_pane_rects, kể cả thanh địa chỉ và bảng ghim.
fn content_insets(top: i32, right: bool, reserve: i32) -> Insets {
    Insets {
        top,
        bottom: CARD_GAP,
        left: if right { CARD_GAP + reserve } else { 0 },
        right: if right { 0 } else { CARD_GAP + reserve },
    }
}

/// Ô của từng trang trong khung nội dung rộng `w`, cao `h`: thẻ cách mép 8 px, phía giáp thanh bên không chừa.
/// `ratio`: phần của trang đầu khi chia đúng hai trang (0,5 là bằng nhau); mỗi trang giữ ít nhất MIN_PANE.
fn pane_rects(n: usize, mode: u8, w: i32, h: i32, right: bool, ratio: f32) -> Vec<Rect> {
    let (x0, y0) = (if right { CARD_GAP } else { 0 }, top_inset());
    let (w, h) = ((w - CARD_GAP).max(1), (h - top_inset() - CARD_GAP).max(1));
    if n <= 1 {
        return vec![Rect { x: x0, y: y0, width: w, height: h }];
    }
    let n32 = n as i32;
    let split = |len: i32, i: i32| -> (i32, i32) {
        if n32 == 2 {
            let free = len - CARD_GAP;
            let lo = MIN_PANE.min(free / 2);
            let a = ((free as f32 * ratio).round() as i32).clamp(lo, free - lo);
            return if i == 0 { (0, a) } else { (a + CARD_GAP, free - a) };
        }
        let each = (len - CARD_GAP * (n32 - 1)) / n32;
        let start = i * (each + CARD_GAP);
        let size = if i == n32 - 1 { len - start } else { each };
        (start, size)
    };
    match mode {
        1 => (0..n32).map(|i| { let (s, sz) = split(h, i); Rect { x: x0, y: y0 + s, width: w, height: sz } }).collect(),
        2 if n >= 3 => grid_rects(n, x0, y0, w, h, (w - CARD_GAP) / 2, (h - CARD_GAP) / 2),
        _ => (0..n32).map(|i| { let (s, sz) = split(w, i); Rect { x: x0 + s, y: y0, width: sz, height: h } }).collect(),
    }
}

/// Đầu bảng web Calm: chiều cao bằng CSS, bề rộng tính theo vùng trang thực tế.
const PANEL_HEADER_H: i32 = 36;
fn is_panel_header(name: &str) -> bool { name.starts_with("dw-panel-") }

/// Khung bảng tính từ góc vùng nội dung; reserve là phần ngang cần chừa cho trang.
fn panel_geometry(w: i32, h: i32, window_w: i32, top: i32, right: bool, pinned: bool, n: usize, mode: u8) -> Option<(Rect, i32)> {
    let width = 420.min(window_w / 2).min(w - CARD_GAP * 2);
    let height = h - top - CARD_GAP;
    if width < 120 || height < PANEL_HEADER_H + 40 {
        return None;
    }
    let cols = match (n, mode) {
        (0 | 1, _) | (_, 1) => 1,
        (n, 2) if n >= 3 => 2,
        (n, _) => n as i32,
    };
    // Không ép ghim khi thiếu chỗ cho bảng và ô trang; vẫn nhớ lựa chọn khi cửa sổ rộng lại.
    let reserve = if pinned && width >= 240 && w - width - CARD_GAP >= (cols * (MIN_PANE + CARD_GAP)).max(480) {
        width + CARD_GAP
    } else { 0 };
    let x = if right { CARD_GAP } else { w - width - CARD_GAP };
    Some((Rect { x, y: top, width, height }, reserve))
}

fn reserved_pane_rects(n: usize, mode: u8, w: i32, h: i32, right: bool, ratio: f32, reserve: i32) -> Vec<Rect> {
    let mut rects = pane_rects(n, mode, w - reserve, h, right, ratio);
    if right && reserve > 0 {
        for r in &mut rects { r.x += reserve; }
    }
    rects
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// Trang hẹp hơn cỡ này (px) thì nhiều trang web bắt đầu cắt menu, đẩy chữ ra ngoài: thanh bên tạm thu lại.
const NARROW_PANE: i32 = 600;
/// Kéo vách giữa hai trang: không trang nào nhỏ hơn cỡ này.
const MIN_PANE: i32 = 240;

/// Bề ngang trung bình một trang khi chia, theo bề ngang cửa sổ và thanh bên. None: chỉ có một cột.
fn pane_width(n: usize, mode: u8, window: i32, sidebar: i32) -> Option<i32> {
    let cols = match (n, mode) {
        (0 | 1, _) | (_, 1) => return None,
        (n, 2) if n >= 3 => 2,
        (n, _) => n as i32,
    };
    Some((window - sidebar - CARD_GAP * cols) / cols)
}

/// Ô lưới chia màn hình: 3 ô thì ô đầu cao hết bên trái, 4 ô thì 2×2.
fn grid_rects(n: usize, x0: i32, y0: i32, w: i32, h: i32, cw: i32, rh: i32) -> Vec<Rect> {
    if n == 3 {
        return vec![
            Rect { x: x0, y: y0, width: cw, height: h },
            Rect { x: x0 + cw + CARD_GAP, y: y0, width: w - cw - CARD_GAP, height: rh },
            Rect { x: x0 + cw + CARD_GAP, y: y0 + rh + CARD_GAP, width: w - cw - CARD_GAP, height: h - rh - CARD_GAP },
        ];
    }
    (0..4)
        .map(|i| {
            let (c, r) = (i % 2, i / 2);
            Rect {
                x: x0 + c * (cw + CARD_GAP),
                y: y0 + r * (rh + CARD_GAP),
                width: if c == 0 { cw } else { w - cw - CARD_GAP },
                height: if r == 0 { rh } else { h - rh - CARD_GAP },
            }
        })
        .collect()
}

/// Tab của một đảo và mọi đảo con của nó, theo thứ tự vẽ: đảo cha trước, đảo con theo
/// thứ tự trong danh sách. Mô hình chỉ lồng một tầng, nhưng đi hết cây (chống vòng, như
/// `move_island`) để dữ liệu cũ lồng sâu hơn cũng không sót tab khi đóng cả đảo.
fn island_tree_tabs(session: &Session, island: crate::model::IslandId) -> Vec<TabId> {
    let Some(space) = session
        .spaces
        .iter()
        .find(|s| s.items.iter().any(|it| matches!(it, crate::model::Item::Island(i) if i.id == island)))
    else {
        return vec![];
    };
    let mut ids = vec![island];
    let mut seen: HashSet<crate::model::IslandId> = HashSet::from([island]);
    loop {
        let more: Vec<crate::model::IslandId> = space
            .items
            .iter()
            .filter_map(|it| match it {
                crate::model::Item::Island(i)
                    if i.parent.map(|p| seen.contains(&p)).unwrap_or(false) && !seen.contains(&i.id) =>
                {
                    Some(i.id)
                }
                _ => None,
            })
            .collect();
        if more.is_empty() {
            break;
        }
        seen.extend(more.iter().copied());
        ids.extend(more);
    }
    ids.iter()
        .flat_map(|id| {
            space.items.iter().find_map(|it| match it {
                crate::model::Item::Island(i) if i.id == *id => Some(i.tabs.clone()),
                _ => None,
            })
        })
        .flatten()
        .collect()
}

pub mod acc {
    pub const NEW_TAB: i32 = 1001;
    pub const FOCUS_BAR: i32 = 1002;
    pub const CLOSE_TAB: i32 = 1003;
    pub const REOPEN: i32 = 1004;
    pub const NEXT: i32 = 1005;
    pub const PREV: i32 = 1006;
    pub const RELOAD: i32 = 1007;
    pub const RELOAD_F5: i32 = 1008;
    pub const BACK: i32 = 1009;
    pub const FORWARD: i32 = 1010;
    pub const COMPACT: i32 = 1011;
    pub const SPLIT: i32 = 1012;
    pub const DEVTOOLS: i32 = 1013;
    pub const PIN: i32 = 1014;
    pub const ZOOM_IN: i32 = 1015;
    pub const ZOOM_OUT: i32 = 1016;
    pub const ZOOM_RESET: i32 = 1017;
    pub const FULLSCREEN: i32 = 1018;
    pub const FIND: i32 = 1019;
    pub const PEEK_CLOSE: i32 = 1020;
    pub const PEEK_EXPAND: i32 = 1026;
    pub const SPACE_NEXT: i32 = 1027;
    pub const SPACE_PREV: i32 = 1028;
    pub const CLEAR_SPACE: i32 = 1029;
    pub const COPY_MD: i32 = 1030;
    pub const PRIVATE: i32 = 1031;
    pub const SPLIT_GRID: i32 = 1032;
    pub const SPLIT_COLS: i32 = 1033;
    pub const SPLIT_ROWS: i32 = 1034;
    pub const UNSPLIT: i32 = 1035;
    pub const NEW_WINDOW: i32 = 1036;
    pub const DESK: i32 = 1037;
    pub const AI: i32 = 1038;
    pub const TAB_SEARCH: i32 = 1044;
    pub const PANE_FOCUS: i32 = 1045;
    pub const PANE_NEXT: i32 = 1046;
    pub const PANE_PREV: i32 = 1047;
    pub const PANE_PRESS: i32 = 1048;
    pub const PANE_ESCAPE: i32 = 1049;
    pub const SPACE_ALT_BASE: i32 = 1300; // Alt+1..9 như Zen
    pub const COPY_URL: i32 = 1021;
    pub const BOOKMARK: i32 = 1022;
    pub const HISTORY: i32 = 1023;
    pub const BOOKMARKS: i32 = 1024;
    pub const PRINT: i32 = 1025;
    pub const GOTO_BASE: i32 = 1100; // +1..9
    pub const SPACE_BASE: i32 = 1200; // Ctrl+Alt+1..9
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Download {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub url: String,
    pub percent: i32,
    pub received: i64,
    pub total: i64,
    pub speed: i64,
    pub state: String,
}

/// Làm sạch tên trang để đặt tên file ảnh chụp: bỏ ký tự Windows cấm, ký tự ẩn/điều khiển,
/// gộp khoảng trắng, cắt ngắn; tên rỗng trả về rỗng để nơi gọi tự thay bằng tên miền.
fn clean_page_name(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.chars() {
        if crate::safety::is_hidden_char(c) {
            continue;
        }
        let c = if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c };
        if c.is_whitespace() {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
        if out.chars().count() >= 60 {
            break;
        }
    }
    let out = out.trim().trim_end_matches(['.', ' ']).to_string();
    // Tên Windows dành riêng (CON, NUL, COM1...) không đặt làm tên file được.
    let upper = out.to_ascii_uppercase();
    let reserved = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.len() == 4
            && upper.as_bytes()[3].is_ascii_digit());
    if reserved { format!("{out}_") } else { out }
}

fn format_stamp(y: i64, mo: u32, d: u32, h: u32, mi: u32, sec: u32) -> String {
    format!("{y:04}-{mo:02}-{d:02} {h:02}-{mi:02}-{sec:02}")
}

/// Ngày giờ UTC từ giây Unix (thuật toán lịch dân sự), chỉ dùng khi không hỏi được giờ máy.
fn stamp_from_epoch(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let tod = secs % 86_400;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    format_stamp(if mo <= 2 { y + 1 } else { y }, mo, d, (tod / 3600) as u32, (tod % 3600 / 60) as u32, (tod % 60) as u32)
}

/// Ngày giờ của máy cho tên file ảnh chụp, dạng "2026-12-29 14-36-05" (không có dấu hai chấm).
fn local_stamp() -> String {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime {
            year: u16,
            month: u16,
            _day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            _millis: u16,
        }
        extern "system" {
            fn GetLocalTime(out: *mut SystemTime);
        }
        let mut t = SystemTime { year: 0, month: 0, _day_of_week: 0, day: 0, hour: 0, minute: 0, second: 0, _millis: 0 };
        // GetLocalTime chỉ ghi vào cấu trúc vừa cấp, không giữ con trỏ.
        unsafe { GetLocalTime(&mut t) };
        if t.year > 0 {
            return format_stamp(t.year as i64, t.month as u32, t.day as u32, t.hour as u32, t.minute as u32, t.second as u32);
        }
    }
    #[cfg(target_os = "linux")]
    {
        let secs = crate::model::now() as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        // localtime_r ghi vào tm vừa cấp; trả null thì rơi xuống giờ UTC ở dưới.
        if !unsafe { libc::localtime_r(&secs, &mut tm) }.is_null() {
            return format_stamp(
                tm.tm_year as i64 + 1900,
                (tm.tm_mon + 1) as u32,
                tm.tm_mday as u32,
                tm.tm_hour as u32,
                tm.tm_min as u32,
                tm.tm_sec as u32,
            );
        }
    }
    stamp_from_epoch(crate::model::now())
}

/// Đường dẫn chưa bị dùng trong `dir`: trùng tên thì thêm " (2)", " (3)"... trước đuôi .png.
/// `taken` xét cả file đã có trên đĩa lẫn ảnh đang chụp dở chưa ghi xong.
fn unique_screenshot_path(dir: &std::path::Path, file_name: &str, taken: impl Fn(&std::path::Path) -> bool) -> PathBuf {
    let stem = file_name.strip_suffix(".png").unwrap_or(file_name);
    let first = dir.join(file_name);
    if !taken(&first) {
        return first;
    }
    for n in 2..10_000 {
        let p = dir.join(format!("{stem} ({n}).png"));
        if !taken(&p) {
            return p;
        }
    }
    dir.join(format!("{stem} {}.png", crate::model::now()))
}

enum PromptCb {
    Media(MediaAccessCallback),
    Prompt { cef_id: u64, cb: PermissionPromptCallback },
}

#[derive(PartialEq, Eq)]
struct PromptSource {
    browser: i32,
    window: u32,
    tab: Option<TabId>,
    profile: String,
    peek: bool,
}

struct Prompt {
    source: PromptSource,
    top: String,
    // Camera/micro có thể được yêu cầu từ iframe; không dùng lại thẻ khi iframe đã đổi trang.
    frame: Option<(String, String)>,
    origin: String,
    perms: u32,
    media: bool,
    cb: PromptCb,
}

/// Một thẻ hỏi thuộc về một browser của một tab, không phải cửa sổ vừa được focus.
struct TabCard<T> {
    id: u64,
    browser: i32,
    tab: TabId,
    payload: T,
}

/// Mỗi loại thẻ giữ tối đa một yêu cầu/browser, có mã mới khi nội dung đổi.
/// Giới hạn số thẻ để trang nền không giữ vô hạn dữ liệu trong RAM.
struct TabCards<T> {
    next: u64,
    entries: Vec<TabCard<T>>,
}

impl<T> Default for TabCards<T> {
    fn default() -> Self { Self { next: 1, entries: Vec::new() } }
}

impl<T: PartialEq> TabCards<T> {
    fn offer(&mut self, browser: i32, tab: TabId, payload: T) -> u64 {
        if let Some(c) = self.entries.iter().find(|c| c.browser == browser && c.tab == tab && c.payload == payload) {
            return c.id;
        }
        self.remove_browser(browser);
        if self.entries.len() >= 16 { self.entries.remove(0); }
        let id = self.next;
        self.next += 1;
        self.entries.push(TabCard { id, browser, tab, payload });
        id
    }

    fn visible<'a>(&'a self, front: &'a [TabId]) -> impl Iterator<Item = &'a TabCard<T>> + 'a {
        self.entries.iter().filter(move |c| front.contains(&c.tab))
    }

    fn take(&mut self, id: u64, front: &[TabId]) -> Option<TabCard<T>> {
        let i = self.entries.iter().position(|c| c.id == id && front.contains(&c.tab))?;
        Some(self.entries.remove(i))
    }

    fn remove_browser(&mut self, browser: i32) {
        self.entries.retain(|c| c.browser != browser);
    }
}

/// Tên quyền dễ hiểu.
fn perm_names(bits: u32, media: bool) -> Vec<&'static str> {
    let table: &[(u32, &str)] = if media {
        &[(1, tr("micro")), (2, "camera"), (4, tr("âm thanh màn hình")), (8, tr("chia sẻ màn hình"))]
    } else {
        &[(4, "camera"), (4096, tr("micro")), (256, tr("vị trí")), (32768, tr("thông báo")), (16, tr("bộ nhớ tạm")),
          (16384, tr("tải nhiều file")), (128, tr("phông chữ máy")), (8192, tr("thiết bị MIDI")), (8388608, tr("quản lý cửa sổ")),
          (16777216, tr("đọc ghi file")), (65536, tr("khoá bàn phím")), (131072, tr("khoá chuột")), (67108864, tr("mạng nội bộ")), (268435456, tr("cảm biến"))]
    };
    let v: Vec<&str> = table.iter().filter(|(b, _)| bits & b != 0).map(|(_, n)| *n).collect();
    if v.is_empty() { vec![tr("quyền khác")] } else { v }
}

/// Bit quyền (cef_permission_request_types_t) sang loại cài đặt trang của Chromium, để trả về "hỏi lại".
fn content_types(bits: u32) -> Vec<ContentSettingTypes> {
    use ContentSettingTypes as T;
    let table: [(u32, T); 19] = [
        (1, T::AR), (2, T::CAMERA_PAN_TILT_ZOOM), (4, T::MEDIASTREAM_CAMERA), (16, T::CLIPBOARD_READ_WRITE), (128, T::LOCAL_FONTS),
        (256, T::GEOLOCATION), (2048, T::IDLE_DETECTION), (4096, T::MEDIASTREAM_MIC), (8192, T::MIDI_SYSEX), (16384, T::AUTOMATIC_DOWNLOADS),
        (32768, T::NOTIFICATIONS), (65536, T::KEYBOARD_LOCK), (131072, T::POINTER_LOCK), (262144, T::PROTECTED_MEDIA_IDENTIFIER),
        (1 << 20, T::STORAGE_ACCESS), (1 << 21, T::VR), (1 << 23, T::WINDOW_MANAGEMENT), (1 << 28, T::SENSORS), (16777216, T::FILE_SYSTEM_WRITE_GUARD),
    ];
    table.into_iter().filter(|(b, _)| bits & b != 0).map(|(_, t)| t).collect()
}

/// "https://a.vn:8443" của một địa chỉ (cùng dạng với origin trang gửi khi xin quyền, bỏ dấu / cuối).
fn origin_of(url: &str) -> String {
    url::Url::parse(url).map(|u| u.origin().ascii_serialization()).unwrap_or_default()
}

/// Quyền đã cho "lần này", còn hiệu lực khi còn tab đang mở trang đó.
struct OnceGrant {
    profile: String,
    /// Trang ở thanh địa chỉ lúc cho phép.
    top: String,
    origin: String,
    bits: u32,
    /// Quyền từ khung xem nhanh/bảng web chỉ còn khi chính browser đó mở trang.
    auxiliary: Option<i32>,
}

/// M5: đã đủ 4 khung và tab xin chia chưa nằm trong nhóm thì từ chối, giữ nguyên nhóm.
fn split_is_full(split: &[TabId], tab: TabId) -> bool {
    split.len() >= 4 && !split.contains(&tab)
}

/// M5: chỉ số bảng đang mở sau khi bỏ bảng `removed` khỏi danh sách.
fn panel_open_after_remove(open: Option<usize>, removed: usize) -> Option<usize> {
    match open {
        Some(i) if i == removed => None,
        Some(i) if i > removed => Some(i - 1),
        other => other,
    }
}

pub struct Shell {
    pub session: Session,
    pane_buttons: pane_buttons::PaneButtons,
    translation: translate::TranslationState,
    pub settings: Settings,
    window: Option<Window>,
    sidebar: Option<BrowserView>,
    sidebar_ctrl: Option<OverlayController>,
    content: Option<Panel>,
    /// Góc bo của khung trang: lớp nổi nhỏ ở bốn góc mỗi trang, vẽ phần ngoài cung tròn bằng màu nền
    /// (trang Chromium là một lớp riêng, không bo bằng CSS được).
    corners: Vec<Corner>,
    corners_dead: Vec<OverlayController>,
    corner_build_pending: bool,
    corner_build_now: bool,
    /// Khung bo tròn có bóng và lớp làm tối do trang vẽ dưới thanh lệnh nổi (lần đặt gần nhất).
    bar_halo: std::cell::Cell<Option<(i32, i32, i32, i32)>>,
    halo_tabs: std::cell::RefCell<Vec<TabId>>,
    /// Khung đã vẽ ở từng trang: (vị trí khung trong trang theo px của trang x10). Trang chuyển chỗ, đổi mức phóng to
    /// hay tải lại thì vẽ lại, để khung bo tròn luôn nằm đúng dưới thanh lệnh.
    halo_done: std::cell::RefCell<HashMap<TabId, (i64, i64, i64, i64, bool)>>,
    /// Liquid Glass: lời báo vị trí gần nhất đã gửi cho từng trang, và ảnh nền đang nhận dở.
    glass_sent: std::cell::RefCell<HashMap<i32, String>>,
    glass_upload: glass::Upload,
    glass_gen: u64,
    /// Khoảng chừa cho thanh bên trong bố cục gốc (trái hoặc phải).
    slot: Option<Panel>,
    /// Vùng kéo cửa sổ thanh bên gửi lần cuối (toạ độ thanh bên).
    drag_regions: Vec<DraggableRegion>,
    content_layout: Option<BoxLayout>,
    native_panes: Option<pane_layout::NativePanes>,
    root_layout: Option<BoxLayout>,
    /// Tab đang có tiến trình Chromium.
    live: HashMap<TabId, BrowserView>,
    by_browser: HashMap<i32, TabId>,
    /// View của tab đang đóng trình duyệt, gỡ khỏi cửa sổ khi CEF báo đã đóng xong.
    closing: HashMap<i32, BrowserView>,
    /// Tab lạnh: lúc tab bắt đầu bị ẩn, và các tab đã lạnh.
    hidden_since: HashMap<TabId, std::time::Instant>,
    cold: std::collections::HashSet<TabId>,
    resume_probe: Option<(i32, std::time::Instant)>,
    /// Trạng thái tự cập nhật cho thanh bên.
    update_state: serde_json::Value,
    update_busy: bool,
    /// Kho mật khẩu, mở khi cần lần đầu.
    vault: Option<crate::vault::Vault>,
    password_request: Option<passwords::PasswordSource>,
    password_verified_request: Option<passwords::VerifiedPasswordAction>,
    /// Khung đang phát âm thanh của từng trình duyệt.
    media: HashMap<i32, std::collections::HashSet<String>>,
    /// Trang đang giữ kết nối trực tiếp (theo mã trình duyệt): tab lạnh không đóng băng các trang này.
    live_conn: std::collections::HashSet<i32>,
    /// Mục trang Thư viện cần mở khi tab Thư viện vừa tải xong.
    library_section: String,
    /// Các tab đang chia màn hình (0 hoặc 2..=4), như Zen.
    split: Vec<TabId>,
    /// 0: cạnh nhau theo cột, 1: chồng theo hàng, 2: lưới.
    split_mode: u8,
    /// Tỉ lệ người dùng đã kéo cho một cặp trang: (phần của trang đầu, trang đầu, trang sau).
    split_ratio: (f32, TabId, TabId),
    /// Thanh bên đang tự thu còn cột biểu tượng vì hai trang quá hẹp; người dùng bảo giữ lại thì thôi tới hết lần chia.
    split_fold: bool,
    split_keep: bool,
    /// Đang gỡ phím tắt để trang cài đặt bắt tổ hợp mới.
    keys_capture: bool,
    tab_client: Client,
    ui_client: Client,
    push_pending: bool,
    save_pending: bool,
    peek: bool,
    /// Thanh lệnh nổi giữa cửa sổ (thanh bên thu gọn).
    center_bar: bool,
    downloads: Vec<Download>,
    download_cbs: HashMap<u32, DownloadItemCallback>,
    /// Ảnh chụp đang chờ kết quả: đường dẫn -> địa chỉ trang. Xong thì đưa vào Tải xuống;
    /// quá hạn mà DevTools không trả lời thì báo lỗi thay vì im lặng.
    shot_pending: HashMap<PathBuf, String>,
    /// RAM của cả Deskway (mọi tiến trình) lần đọc gần nhất, MB.
    app_mb: u32,
    app_mb_at: Option<std::time::Instant>,
    /// Mã cho mục Tải xuống tự tạo (ảnh chụp): dải cao để không trùng mã CEF cấp cho file tải.
    next_shot_id: u32,
    /// Toast chờ thanh bên tải xong mới hiện (như thông báo file hỏng trong push_now).
    pending_toasts: Vec<String>,
    /// Chế độ ẩn phần tử đang mở trên trình duyệt này: đã chọn bao nhiêu phần tử trong lượt đó.
    zap_picked: HashMap<i32, usize>,
    /// Tab có video đang nổi do Deskway tự mở khi rời tab (không phải người dùng tự bấm).
    auto_pipped: HashSet<TabId>,
    pending_toast_retries: u32,
    prompts: HashMap<u64, Prompt>,
    /// RAM riêng của tiến trình render theo mã trình duyệt: (pid, MB). Đọc mỗi 5 giây.
    mem: HashMap<i32, (i32, u32)>,
    mem_flush: bool,
    /// Chiều cao nội dung thanh lệnh nổi (px), do trang thanh bên báo; 0 là chưa biết.
    center_h: i32,
    /// Mặt bàn đang mở: khung thanh bên phủ cả cửa sổ.
    desk: bool,
    /// Cửa sổ con của thanh bên trong cửa sổ đang dùng (thanh trên trang, bảng nổi).
    pops: Vec<Pop>,
    /// Lần chụp ảnh tab chưa có kết quả, theo tab: chưa xong thì không chụp chồng, kẹt lâu thì chữa cỡ trang.
    thumb_pending: HashMap<TabId, std::time::Instant>,
    /// Ảnh tab gần nhất: địa chỉ lúc chụp và lúc chụp, để không chụp lại khi trang không đổi.
    thumb_meta: HashMap<TabId, (String, std::time::Instant)>,
    /// Mỗi lần đổi tab tăng lên: lần chụp đã hẹn chỉ chạy nếu người dùng vẫn ở yên tab đó.
    snap_gen: u64,
    /// Tab dậy sẵn khi rê chuột: chưa được mở thì cho ngủ lại.
    prewoken: HashMap<TabId, std::time::Instant>,
    /// JSON cho trang tab mới, thanh bên gửi sang.
    nt_json: String,
    pop_focus_sidebar: Option<bool>,
    bar_editing: bool,
    quit_armed: bool,
    top_drag: Vec<(i32, i32)>,
    quit_now: bool,
    test_notes: HashMap<String, String>,
    /// Không gian vừa xoá ở màn quản lý, để Hoàn tác.
    removed_space: Option<(usize, crate::model::Space, Vec<crate::model::Tab>)>,
    /// Lần Dọn gần nhất (hoàn tác được) và trang trống tự mở khi không gian hết tab.
    cleared: Option<(crate::model::Cleared, Option<TabId>)>,
    /// Quyền đã cho "lần này", đang còn hiệu lực.
    once: Vec<OnceGrant>,
    next_prompt: u64,
    peek_view: Option<(BrowserView, OverlayController, String)>,
    peek_source: Option<PeekSource>,
    peek_pending: Option<(PeekSource, String)>,
    peek_generation: u64,
    peek_title: String,
    // Một lần vuốt chỉ lùi/tiến một trang, kể cả quán tính tới tài liệu mới.
    last_history_swipe: Option<std::time::Instant>,
    /// Lớp nền mờ và cột nút cạnh khung xem nhanh.
    peek_extra: Vec<OverlayController>,
    /// Đăng nhập vừa gửi, chờ người dùng chọn có lưu mật khẩu không (url, tên, mật khẩu, là cập nhật).
    pending_login: TabCards<(String, String, String, bool)>,
    /// Lời hỏi lưu mật khẩu mà người dùng vừa bấm "Không": giữ trong bộ nhớ (không ghi đĩa, không đưa ra giao diện)
    /// để nút chìa khoá trên thanh địa chỉ hỏi lại, như Chrome. Hết khi tab đóng hay ngủ, khi hỏi lưu lần khác
    /// trên trình duyệt đó, hoặc sau 10 phút.
    login_later: TabCards<((String, String, String, bool), std::time::Instant, LoginAfter)>,
    /// Trang có ô tạo mật khẩu mới: (trình duyệt, địa chỉ) chờ người dùng chọn dùng mật khẩu mạnh.
    pending_gen: TabCards<String>,
    /// Trang có ô đăng nhập và có mật khẩu đã lưu: chờ người dùng bấm Điền (trình duyệt, địa chỉ khung chính, tên).
    pending_fill: TabCards<(String, String)>,
    /// Mật khẩu mạnh Deskway vừa tạo cho một trang (tên miền, mật khẩu): chỉ đúng mật khẩu này mới được lưu không hỏi.
    gen_pass: Option<(i32, String, String)>,
    /// Trang đã lưu mật khẩu mạnh trong lần chạy này: không gợi ý lại.
    gen_done: std::collections::HashSet<String>,
    /// Tab đang hiện ở lần vẽ trước (để biết tab nào vừa bị rời đi).
    prev_visible: Vec<TabId>,
    /// Tab có video đang nổi (picture-in-picture): không đóng băng.
    pip: std::collections::HashSet<TabId>,
    /// Tab đang ở cửa sổ riêng: cửa sổ (khi đã tạo xong) và cờ cho phép đóng thật.
    detached: HashMap<TabId, (Option<Window>, std::sync::Arc<std::sync::atomic::AtomicBool>)>,
    /// Tab ở cửa sổ nhỏ (liên kết từ ứng dụng khác): đóng cửa sổ là đóng tab.
    little: HashSet<TabId>,
    /// Không gian khoá đã mở trong lần chạy này, và đang chờ Windows Hello.
    unlocked: HashSet<SpaceId>,
    /// Ảnh nhỏ (JPEG base64) của tab ghim, để xem trước khi rê chuột.
    thumbs: HashMap<TabId, String>,
    /// Chạy thử tự động: đã đọc tới đâu trong file lệnh cmds.jsonl.
    test_cmd_off: usize,
    /// Vị trí cuộn trang báo lúc bị ẩn: tab -> (địa chỉ, y). Chỉ trong bộ nhớ.
    scroll_mem: HashMap<TabId, (String, i32)>,
    /// Tab vừa dậy từ giấc ngủ, chưa dựng xong nội dung (chờ DOMContentLoaded).
    woke: HashSet<TabId>,
    hello_busy: bool,
    /// Tab có video đang phát ở khung chính: chỉ những tab này mới thử cho video nổi khi rời tab.
    video: std::collections::HashSet<TabId>,
    /// Ctrl+Tab theo lần dùng: thứ tự chụp lúc bấm lần đầu, vị trí hiện tại, lúc bấm gần nhất.
    mru_cycle: Option<(Vec<TabId>, usize, std::time::Instant)>,
    /// Ngữ cảnh cookie riêng theo hồ sơ của không gian (tạo khi cần).
    contexts: HashMap<String, RequestContext>,
    /// Hồ sơ đã sẵn sàng (CEF báo on_request_context_initialized). Hồ sơ mới trên đĩa được Chromium
    /// tạo chậm một nhịp; tạo trang trước lúc đó thì CEF trả về rỗng và tab quay mãi.
    ctx_ready: HashSet<String>,
    /// Tab đang chờ hồ sơ sẵn sàng: hồ sơ -> (tab, cửa sổ).
    ctx_wait: HashMap<String, Vec<(TabId, u32)>>,
    /// Màu nền vỏ do thanh bên báo (theo giao diện sáng/tối và màu không gian).
    chrome_rgb: u32,
    /// Mức phóng to của trang đang mở trước mặt đã báo cho thanh bên (phần trăm), để thấy khi nó đổi.
    last_zoom: Option<u32>,
    zoom_tab: Option<TabId>,
    /// Đang kéo một tab từ thanh bên: (tab, đã bấm Esc, vùng thả hiện tại: cạnh 0 trái 1 phải 2 trên 3 dưới).
    tab_drag: Option<(TabId, bool, Option<(u8, Rect)>)>,
    /// Tab có khung chính đã tải xong (không hiện vòng quay "đang tải" nữa) và số lần mở địa chỉ mới của tab.
    loaded_ui: HashSet<TabId>,
    /// Tab mà Chromium đang báo "đang tải" (chưa lọc theo loaded_ui): để biết lúc một lượt tải mới bắt đầu.
    cef_loading: HashSet<TabId>,
    nav_gen: HashMap<TabId, u32>,
    /// Khung xem trước vùng trang sẽ chiếm khi thả tab (lớp nổi ảnh PNG trong suốt) và cỡ ảnh đang dùng.
    drag_preview: Option<(OverlayController, i32, i32)>,
    /// Bảng web đã mở (giữ đăng nhập và thông báo), theo chỉ số trong settings.panels.
    panels: HashMap<usize, (BrowserView, OverlayController)>,
    /// Bảng AI, chỉ có khi đang mở (xem ai/glue.rs).
    ai: Option<ai::AiPanel>,
    panel_open: Option<usize>,
    /// Các cửa sổ khác (không đang dùng). Các trường cửa sổ ở trên luôn là của cửa sổ đang dùng (`cur_win`).
    wins: Vec<(u32, WinCtx)>,
    cur_win: u32,
    next_win: u32,
    /// View của tab đang thức nằm trong khung nội dung của cửa sổ nào.
    view_win: HashMap<TabId, u32>,
    /// Không gian cửa sổ đang dùng hiện ở lần vẽ trước.
    last_space: SpaceId,
    /// Đang tạm mượn cửa sổ khác (không phải đổi cửa sổ thật): bỏ qua các lớp nổi gắn với cửa sổ đang dùng.
    temp_ctx: bool,
    extra_push: bool,
}

/// Phần riêng của từng cửa sổ (Zen: mỗi cửa sổ một không gian, thanh bên riêng).
#[derive(Default)]
struct WinCtx {
    window: Option<Window>,
    sidebar: Option<BrowserView>,
    sidebar_ctrl: Option<OverlayController>,
    content: Option<Panel>,
    corners: Vec<Corner>,
    slot: Option<Panel>,
    drag_regions: Vec<DraggableRegion>,
    content_layout: Option<BoxLayout>,
    native_panes: Option<pane_layout::NativePanes>,
    root_layout: Option<BoxLayout>,
    split: Vec<TabId>,
    split_mode: u8,
    /// Tỉ lệ người dùng đã kéo cho một cặp trang: (phần của trang đầu, trang đầu, trang sau).
    split_ratio: (f32, TabId, TabId),
    /// Thanh bên đang tự thu còn cột biểu tượng vì hai trang quá hẹp; người dùng bảo giữ lại thì thôi tới hết lần chia.
    split_fold: bool,
    split_keep: bool,
    peek: bool,
    center_bar: bool,
    center_h: i32,
    chrome_rgb: u32,
    top_drag: Vec<(i32, i32)>,
    pop_focus_sidebar: Option<bool>,
    bar_editing: bool,
    prev_visible: Vec<TabId>,
    space: SpaceId,
    last_space: SpaceId,
    allow: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pops: Vec<Pop>,
}

/// Gỡ view khỏi khung đang chứa nó (khung của cửa sổ nào cũng được).
fn unparent(view: &BrowserView) {
    let v = View::from(view);
    if let Some(p) = v.parent_view().and_then(|p| p.as_panel()) {
        let mut v = v.clone();
        p.remove_child_view(Some(&mut v));
    }
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

// Báo cho vỏ khi một hồ sơ không gian (đăng nhập riêng, riêng tư) đã sẵn sàng để tạo trang.
wrap_request_context_handler! {
    struct CtxReady {
        profile: String,
    }

    impl RequestContextHandler {
        fn on_request_context_initialized(&self, _request_context: Option<&mut RequestContext>) {
            let p = self.profile.clone();
            defer(move |sh| sh.ctx_initialized(p));
        }
    }
}

// CookieManager báo hoàn tất bằng callback, không báo đã xoá chỉ vì đã gửi lệnh.
wrap_delete_cookies_callback! {
    struct SiteCookiesDeleted {
        win: u32,
    }

    impl DeleteCookiesCallback {
        fn on_complete(&self, num_deleted: i32) {
            let win = self.win;
            defer(move |sh| {
                let msg = if num_deleted < 0 {
                    tr("Không xoá được cookie của trang này").to_string()
                } else {
                    trf("Đã xoá {n} cookie của trang trong hồ sơ đang dùng. Tải lại trang nếu cần", &[("n", &num_deleted.to_string())])
                };
                sh.with_win_pub(win, &format!("window.__dw&&__dw.toast({})", serde_json::to_string(&msg).unwrap_or_default()));
            });
        }
    }
}

/// Lúc thoát: bỏ vỏ trình duyệt mà không dọn. Dọn nó khi tiến trình đang tắt (lúc đó CEF còn
/// trang mở) làm CEF gọi ngược vào Deskway và có thể treo hoặc tắt ngang.
pub fn leak_at_exit() {
    let _ = SHELL.try_with(|c| {
        if let Ok(mut g) = c.try_borrow_mut() {
            if let Some(sh) = g.take() {
                std::mem::forget(sh);
            }
        }
    });
}

/// Chạy `f` với vỏ trình duyệt. Nếu vỏ đang bận (gọi lồng từ một callback của CEF)
/// thì để sang lượt sau, tránh mượn RefCell hai lần.
pub fn defer(f: impl FnOnce(&mut Shell) + Send + 'static) {
    if !crate::tasks::on_ui() {
        post_ui(move || defer(f));
        return;
    }
    let mut f = Some(f);
    // Lúc thoát, bộ nhớ riêng của luồng có thể đã bị dọn: bỏ qua việc thay vì làm Deskway tắt ngang.
    let Ok(ran) = SHELL.try_with(|cell| match cell.try_borrow_mut() {
        Ok(mut g) => {
            if let Some(sh) = g.as_mut() {
                (f.take().unwrap())(sh);
            }
            true
        }
        Err(_) => false,
    }) else { return };
    if !ran {
        if let Some(f) = f {
            post_ui(move || defer(f));
        }
    }
}

/// Điểm nối cho việc chạy nền (ví dụ danh sách chặn quảng cáo tải hụt trong blocker.rs):
/// gọi từ luồng nào cũng được, thông báo được xếp hàng và hiện một lần bằng toast khi
/// thanh bên đã tải xong, giống mẫu safefile::take_notices() + push_now. Nơi gọi tự
/// quyết định chỉ báo một lần; hàm này không tự gộp hay lặp lại thông báo.
pub fn notify(msg: String) {
    defer(move |sh| sh.toast(&msg));
}

/// Gọi khi CEF sẵn sàng (on_context_initialized).
pub fn start() {
    let profile = profile();
    let settings = crate::settings_global().clone();
    crate::blocker::set_enabled(settings.adblock);
    apply_safety(&settings);
    crate::blocker::set_allowlist(settings.allow_sites.clone());
    crate::blocker::load_in_background(profile.clone(), settings.lists.clone());
    let start_w = if settings.compact { HOVER_STRIP } else if settings.sidebar_icons { ICON_STRIP } else { settings.sidebar_width };
    handlers::set_sidebar_width(start_w);
    handlers::set_slot_width(start_w);
    // Đã đăng ký với Windows thì cập nhật đường dẫn (thư mục Deskway có thể đã chuyển chỗ).
    std::thread::spawn(crate::default_browser::refresh);
    // Thư mục sống: xem nguồn tin sau khi mở được một lúc, rồi 30 phút một lần.
    post_ui_delayed(20_000, || defer(|sh| sh.refresh_feeds()));
    post_ui_delayed(60_000, || defer(|sh| sh.snap_tick()));
    // Ảnh tab riêng tư hay tab đã đóng còn sót từ lần trước (Deskway tắt ngang): dọn ngay khi mở.
    post_ui_delayed(1500, || defer(|sh| { sh.purge_thumbs(); sh.purge_print_previews(); }));
    // Mức phóng to đổi bằng Ctrl+lăn chuột hay chụm hai ngón (nhân tự làm, không qua Deskway): xem mỗi giây.
    post_ui_delayed(1000, || defer(|sh| sh.zoom_tick()));
    // Chạy thử tự động: bài thử ghi lệnh (như thanh bên gửi) vào cmds.jsonl, Deskway làm theo và ghi trạng thái ra state.json.
    if std::env::var_os("DESKWAY_SELFTEST").is_some() {
        post_ui_delayed(1000, || defer(|sh| sh.test_cmds()));
    }

    let mut session = if settings.restore_session {
        crate::safefile::load(&profile.join("session.json"), "Phiên tab (session.json)", |b| {
            serde_json::from_slice::<Session>(b).ok().filter(|s| !s.spaces.is_empty())
        })
        .value()
        .unwrap_or_default()
    } else {
        Session::new()
    };
    session.prepare_restore();
    // Không gian đang mở lần trước mà đã khoá: mở không gian chưa khoá, vào lại thì hỏi Windows Hello.
    if session.space(session.active_space).map(|s| s.locked).unwrap_or(false) {
        if let Some(free) = session.spaces.iter().find(|s| !s.locked).map(|s| s.id) {
            session.active_space = free;
        }
    }

    let shell = Shell {
        pane_buttons: pane_buttons::PaneButtons::default(),
        translation: translate::TranslationState::default(),
        session,
        settings,
        window: None,
        sidebar: None,
        content: None,
        corners: Vec::new(),
        corners_dead: Vec::new(),
        corner_build_pending: false,
        corner_build_now: false,
        bar_halo: std::cell::Cell::new(None),
        halo_tabs: std::cell::RefCell::new(Vec::new()),
        halo_done: std::cell::RefCell::new(HashMap::new()),
        glass_sent: std::cell::RefCell::new(HashMap::new()),
        glass_upload: Default::default(),
        glass_gen: 0,
        slot: None,
        drag_regions: vec![],
        content_layout: None,
        native_panes: None,
        root_layout: None,
        sidebar_ctrl: None,
        pops: Vec::new(),
        live: HashMap::new(),
        by_browser: HashMap::new(),
        closing: HashMap::new(),
        media: HashMap::new(),
        live_conn: Default::default(),
        library_section: String::new(),
        hidden_since: HashMap::new(),
        cold: Default::default(),
        resume_probe: None,
        update_state: serde_json::json!({ "version": crate::update::VERSION, "status": "idle" }),
        update_busy: false,
        vault: None,
        password_request: None,
        password_verified_request: None,
        split: vec![],
        split_mode: 0,
        split_ratio: (0.5, 0, 0),
        split_fold: false,
        split_keep: false,
        keys_capture: false,
        tab_client: handlers::tab_client(),
        ui_client: handlers::ui_client(),
        push_pending: false,
        save_pending: false,
        peek: false,
        center_bar: false,
        downloads: vec![],
        download_cbs: HashMap::new(),
        shot_pending: HashMap::new(),
        app_mb: 0,
        app_mb_at: None,
        next_shot_id: 0xF000_0000,
        pending_toasts: vec![],
        zap_picked: HashMap::new(),
        auto_pipped: HashSet::new(),
        pending_toast_retries: 0,
        prompts: HashMap::new(),
        mem: HashMap::new(),
        mem_flush: false,
        center_h: 0,
        desk: false,
        thumb_pending: HashMap::new(),
        thumb_meta: HashMap::new(),
        snap_gen: 0,
        prewoken: HashMap::new(),
        nt_json: String::new(),
        pop_focus_sidebar: None,
        bar_editing: false,
        quit_armed: false,
        top_drag: vec![],
        quit_now: false,
        test_notes: HashMap::new(),
        removed_space: None,
        cleared: None,
        once: vec![],
        next_prompt: 1 << 48,
        peek_view: None,
        peek_source: None,
        peek_pending: None,
        peek_generation: 0,
        peek_title: String::new(),
        last_history_swipe: None,
        peek_extra: Vec::new(),
        pending_login: TabCards::default(),
        login_later: TabCards::default(),
        pending_gen: TabCards::default(),
        pending_fill: TabCards::default(),
        gen_pass: None,
        gen_done: Default::default(),
        prev_visible: Vec::new(),
        pip: Default::default(),
        detached: HashMap::new(),
        little: HashSet::new(),
        unlocked: HashSet::new(),
        thumbs: HashMap::new(),
        test_cmd_off: 0,
        scroll_mem: HashMap::new(),
        woke: HashSet::new(),
        hello_busy: false,
        video: Default::default(),
        mru_cycle: None,
        contexts: HashMap::new(),
        ctx_ready: HashSet::new(),
        ctx_wait: HashMap::new(),
        chrome_rgb: 0xFF1E1E22,
        last_zoom: None,
        zoom_tab: None,
        tab_drag: None,
        loaded_ui: HashSet::new(),
        cef_loading: HashSet::new(),
        nav_gen: HashMap::new(),
        drag_preview: None,
        panels: HashMap::new(),
        ai: None,
        panel_open: None,
        wins: Vec::new(),
        cur_win: 0,
        next_win: 1,
        view_win: HashMap::new(),
        last_space: 0,
        temp_ctx: false,
        extra_push: false,
    };
    SHELL.with(|c| *c.borrow_mut() = Some(shell));

    let mut delegate = MainWindowDelegate::new(0, std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)));
    window_create_top_level(Some(&mut delegate));

    // Đồng hồ cho tab ngủ: kiểm tra mỗi phút. Tab lạnh: mỗi 5 giây. Bản mới: sau 20 giây, rồi mỗi 6 giờ.
    schedule_sleep_check();
    schedule_cool_check();
    schedule_mem_check();
    // Thử tự cập nhật trên máy CI: kiểm tra ngay, không đợi 20 giây.
    schedule_update_check(if std::env::var("DESKWAY_UPDATE_SELFTEST").is_ok() { 3_000 } else { 20_000 });
}

fn schedule_cool_check() {
    post_ui_delayed(5_000, || {
        defer(|sh| sh.cool_idle());
        schedule_cool_check();
    });
}

fn schedule_update_check(delay: i64) {
    post_ui_delayed(delay, || {
        defer(|sh| {
            if sh.settings.auto_update {
                sh.check_update(false);
            }
        });
        schedule_update_check(6 * 3600 * 1000);
    });
}

fn schedule_mem_check() {
    post_ui_delayed(5_000, || {
        defer(|sh| sh.poll_mem());
        schedule_mem_check();
    });
}

fn schedule_sleep_check() {
    post_ui_delayed(60_000, || {
        defer(|sh| sh.sleep_idle());
        schedule_sleep_check();
    });
}

fn cs(v: &str) -> CefString {
    CefString::from(v)
}

impl Shell {
    // ---------------- Dựng cửa sổ ----------------

    pub fn on_window_created(&mut self, window: Window) {
        self.drop_leftover_once("");
        self.build_window(window);

        // Chỉ tạo trình duyệt cho tab đang mở; các tab khác ngủ đến khi được bấm.
        // Liên kết bấm từ ứng dụng khác lúc Deskway chưa chạy: mở như khi Deskway đang chạy (relaunch), để
        // "không gian cho liên kết từ ứng dụng khác" và "cửa sổ nhỏ" vẫn đúng. Trước đây liên kết bị bỏ khi phiên cũ có tab.
        let arg = std::env::args().skip(1).find(|a| !a.starts_with('-')).filter(|a| !a.trim().is_empty());
        if self.session.active_tab().is_none() && (arg.is_none() || self.settings.little_window) {
            self.session.open_tab(&newtab_url(), None, true);
        }
        match arg {
            Some(a) => self.relaunch(a),
            None => self.show_active(),
        }
        self.last_space = self.session.active_space;
        if crate::trace_input::on() {
            crate::tasks::post_ui_delayed(3000, || defer(|sh| sh.trace_tree("mo")));
        }
        if std::env::var("DESKWAY_SELFTEST").is_ok() {
            self.selftest_start();
        }
    }

    /// Dựng thanh bên, khung nội dung, phím tắt cho một cửa sổ (cửa sổ chính hay cửa sổ thêm).
    fn build_window(&mut self, window: Window) {
        // Icon Deskway cho cửa sổ và thanh tác vụ (file chạy trên Windows cũng có icon riêng, xem build.rs).
        if let Some(mut img) = image_create() {
            img.add_png(1.0, Some(crate::ui::ICON_32));
            img.add_png(2.0, Some(crate::ui::ICON_64));
            window.set_window_icon(Some(&mut img));
        }
        if let Some(mut img) = image_create() {
            img.add_png(1.0, Some(crate::ui::ICON_256));
            window.set_window_app_icon(Some(&mut img));
        }
        let settings = BrowserSettings { background_color: 0x00000000, ..Default::default() };

        // Thanh bên: một BrowserView nhỏ chạy trang HTML cục bộ.
        let ui = ui_url();
        let mut ui_delegate = UiViewDelegate::new();
        let sidebar = browser_view_create(
            Some(&mut self.ui_client),
            Some(&cs(&ui)),
            Some(&settings),
            None,
            None,
            Some(&mut ui_delegate),
        );

        // Khung nội dung: các tab nằm cạnh nhau, chỉ tab đang xem (và tab chia đôi) hiện.
        let content = panel_create(Some(&mut handlers::ContentDelegate::new()));
        let root = window.set_to_box_layout(Some(&BoxLayoutSettings {
            horizontal: 1,
            cross_axis_alignment: AxisAlignment::STRETCH,
            ..Default::default()
        }));
        let slot = panel_create(Some(&mut handlers::SlotDelegate::new()));
        if let (Some(_), Some(ct), Some(sl)) = (sidebar.as_ref(), content.as_ref(), slot.as_ref()) {
            let mut v = View::from(sl);
            window.add_child_view(Some(&mut v));
            let mut cv = View::from(ct);
            window.add_child_view(Some(&mut cv));
            if let Some(l) = root.as_ref() {
                l.set_flex_for_view(Some(&mut cv), 1);
            }
            ct.set_background_color(0xFF1E1E22);
            sl.set_background_color(0xFF1E1E22);
            // Như Zen: trang web nằm trong một thẻ cách mép cửa sổ 8 px, nền xung quanh cùng màu thanh bên.
            ct.set_insets(Some(&content_insets(CARD_GAP, self.settings.sidebar_right, 0)));
            self.content_layout = ct.set_to_box_layout(Some(&content_box(true)));
            self.native_panes = self.content_layout.as_ref().and_then(|layout| pane_layout::NativePanes::new(ct, layout));
        }
        window.set_background_color(0xFF1E1E22);
        window.set_title(Some(&cs("Deskway")));
        self.root_layout = root;
        self.sidebar = sidebar;
        self.content = content;
        self.slot = slot;
        if self.settings.sidebar_right {
            self.apply_sidebar_side(&window);
        }
        self.register_accelerators(&window);
        window.show();
        // Thanh bên nằm trên một lớp nổi đặt đúng chỗ chừa sẵn (xem handlers::SLOT_WIDTH).
        if let Some(sb) = self.sidebar.as_ref() {
            let mut v = View::from(sb);
            self.sidebar_ctrl = window.add_overlay_view(Some(&mut v), DockingMode::CUSTOM, 1);
        }
        self.window = Some(window);
        self.apply_sidebar_width();
    }

    // ---------------- Nhiều cửa sổ ----------------

    /// Đổi các trường cửa sổ của vỏ sang cửa sổ `target` (không làm gì khác).
    fn swap_ctx(&mut self, target: u32) -> bool {
        if target == self.cur_win {
            return true;
        }
        let Some(i) = self.wins.iter().position(|(id, _)| *id == target) else { return false };
        let (_, mut c) = self.wins.remove(i);
        std::mem::swap(&mut self.window, &mut c.window);
        std::mem::swap(&mut self.sidebar, &mut c.sidebar);
        std::mem::swap(&mut self.sidebar_ctrl, &mut c.sidebar_ctrl);
        std::mem::swap(&mut self.content, &mut c.content);
        std::mem::swap(&mut self.corners, &mut c.corners);
        std::mem::swap(&mut self.slot, &mut c.slot);
        std::mem::swap(&mut self.drag_regions, &mut c.drag_regions);
        std::mem::swap(&mut self.content_layout, &mut c.content_layout);
        std::mem::swap(&mut self.native_panes, &mut c.native_panes);
        std::mem::swap(&mut self.root_layout, &mut c.root_layout);
        std::mem::swap(&mut self.split, &mut c.split);
        std::mem::swap(&mut self.split_mode, &mut c.split_mode);
        std::mem::swap(&mut self.split_ratio, &mut c.split_ratio);
        std::mem::swap(&mut self.split_fold, &mut c.split_fold);
        std::mem::swap(&mut self.split_keep, &mut c.split_keep);
        std::mem::swap(&mut self.peek, &mut c.peek);
        std::mem::swap(&mut self.center_bar, &mut c.center_bar);
        std::mem::swap(&mut self.center_h, &mut c.center_h);
        std::mem::swap(&mut self.chrome_rgb, &mut c.chrome_rgb);
        std::mem::swap(&mut self.top_drag, &mut c.top_drag);
        std::mem::swap(&mut self.pop_focus_sidebar, &mut c.pop_focus_sidebar);
        std::mem::swap(&mut self.bar_editing, &mut c.bar_editing);
        std::mem::swap(&mut self.pops, &mut c.pops);
        std::mem::swap(&mut self.prev_visible, &mut c.prev_visible);
        std::mem::swap(&mut self.last_space, &mut c.last_space);
        let mine = self.session.active_space;
        let mut theirs = c.space;
        if self.session.space(theirs).is_none() {
            // Không gian của cửa sổ kia đã bị xoá: lấy một không gian chưa cửa sổ nào hiện.
            let shown: Vec<SpaceId> = self.wins.iter().map(|(_, w)| w.space).chain(std::iter::once(mine)).collect();
            theirs = self.session.spaces.iter().map(|s| s.id).find(|id| !shown.contains(id)).unwrap_or(mine);
        }
        self.session.active_space = theirs;
        c.space = mine;
        self.wins.push((self.cur_win, c));
        self.cur_win = target;
        true
    }

    /// Chạy `f` trong ngữ cảnh cửa sổ `win` rồi trả lại cửa sổ đang dùng.
    fn with_win(&mut self, win: u32, f: impl FnOnce(&mut Shell)) {
        if win == self.cur_win {
            f(self);
            return;
        }
        let old = self.cur_win;
        let was = self.temp_ctx;
        // Các kích thước dùng chung chỉ được giữ cho cửa sổ thật đang dùng. Một báo cáo
        // bố cục từ thanh bên khác không được thay kích thước toàn cục sau khi trả ngữ cảnh.
        let widths = (handlers::sidebar_width(), handlers::slot_width(), top_inset());
        if self.swap_ctx(win) {
            self.temp_ctx = true;
            let (slot, over) = self.sidebar_sizes();
            handlers::set_sidebar_width(over);
            handlers::set_slot_width(slot);
            TOP_INSET.store(self.wanted_top_inset(), std::sync::atomic::Ordering::Relaxed);
            f(self);
            self.temp_ctx = was;
            self.swap_ctx(old);
            handlers::set_sidebar_width(widths.0);
            handlers::set_slot_width(widths.1);
            TOP_INSET.store(widths.2, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Người dùng chuyển sang cửa sổ `win` (bấm vào, phím tắt, lệnh từ thanh bên của cửa sổ đó).
    pub fn focus_window(&mut self, win: u32) {
        if win == self.cur_win || !self.wins.iter().any(|(id, _)| *id == win) {
            return;
        }
        // Lớp nổi (xem nhanh, bảng web) gắn với cửa sổ đang dùng: đóng trước khi đổi.
        if self.peek_view.is_some() || self.peek_pending.is_some() {
            self.close_peek();
        }
        if let Some(i) = self.panel_open.take() {
            if let Some((_, c)) = self.panels.get(&i) {
                c.set_visible(0);
            }
            if self.settings.look == "calm" {
                self.layout_panel();
                let v = self.visible_tabs();
                self.place_panes(&v);
            }
        }
        self.pane_controls_reset();
        self.mru_cycle = None;
        self.swap_ctx(win);
        self.apply_sidebar_width();
        self.apply_top_inset();
        self.ai_theme();
        let id = self.sidebar.as_ref().and_then(|v| v.browser()).map(|b| b.identifier()).unwrap_or(-1);
        self.set_drag_regions(id, self.drag_regions.clone());
        self.show_active();
    }

    /// Gọi hàm JS trên thanh bên của cửa sổ `win`.
    pub fn with_win_pub(&mut self, win: u32, js: &str) {
        // Phản hồi IPC chỉ cần trình duyệt của cửa sổ nguồn, không cần đổi ngữ cảnh.
        let sidebar = if win == self.cur_win { self.sidebar.as_ref() } else {
            self.wins.iter().find(|(id, _)| *id == win).and_then(|(_, c)| c.sidebar.as_ref())
        };
        if let Some(f) = sidebar.and_then(|v| v.browser()).and_then(|b| b.main_frame()) {
            f.execute_java_script(Some(&cs(js)), Some(&cs("deskway://shell")), 0);
        }
    }

    fn win_of_sidebar(&self, browser: i32) -> Option<u32> {
        let id_of = |v: &Option<BrowserView>| v.as_ref().and_then(|v| v.browser()).map(|b| b.identifier());
        if id_of(&self.sidebar) == Some(browser) {
            return Some(self.cur_win);
        }
        self.wins.iter().find(|(_, c)| id_of(&c.sidebar) == Some(browser)).map(|(id, _)| *id)
    }

    /// Tin thụ động có thể do bộ hẹn giờ/observer của thanh bên không hoạt động gửi.
    /// Chỉ xử lý trong cửa sổ nguồn, không gọi focus_window (hàm đó lấy bàn phím về trang).
    fn sidebar_background_command(cmd: &Command) -> bool {
        matches!(cmd,
            Command::Ready | Command::Refresh | Command::ExtensionList | Command::Suggest { .. }
            | Command::Overview | Command::TabSearch { .. } | Command::Thumb { .. }
            | Command::TestNote { .. } | Command::NewtabData { .. } | Command::FindStop
            | Command::BarHeight { .. } | Command::ChromeColor { .. } | Command::TopDrag { .. }
            | Command::PopFocusBack { .. } | Command::PopGesture | Command::Pop { .. }
            | Command::BarEditing { .. }
            | Command::PopClose { .. } | Command::Peek { .. } | Command::Prewake { .. })
    }

    /// Lệnh từ thanh bên (hoặc trang cài đặt): lệnh từ thanh bên của cửa sổ khác thì chuyển sang cửa sổ đó trước.
    pub fn handle_from(&mut self, browser: i32, cmd: Command) {
        // Mật khẩu quản lý chỉ từ đúng trang Cài đặt, không đổi cửa sổ hoặc phát bí mật qua ui_call.
        let cmd = match cmd {
            Command::PasswordManager { request, action } => return self.password_manager(browser, request, action),
            Command::PasswordsImport { csv } => return self.password_legacy_import(browser, csv),
            Command::PasswordsList => return self.password_legacy(browser, passwords::LegacyPasswordAction::List),
            Command::PasswordRemove { host, user } => return self.password_legacy(browser, passwords::LegacyPasswordAction::Remove { host, user }),
            Command::PasswordsClear => return self.password_legacy(browser, passwords::LegacyPasswordAction::Clear),
            Command::GlassPicture { seq, total, data } => return self.glass_picture(browser, seq, total, data),
            Command::GlassPictureRemove => return self.glass_picture_remove(browser),
            cmd => cmd,
        };

        // Gợi ý được vẽ tự động: không lấy focus hoặc áp lại toàn bộ cài đặt.
        if let Command::FeatureHintSeen { feature } = &cmd {
            if self.win_of_sidebar(browser) == Some(self.cur_win) && self.session.current().profile != "private" {
                let bit = match feature.as_str() { "split" => 1, "peek" => 2, "desk" => 4, _ => 0 };
                if bit != 0 && self.settings.feature_hints_seen & bit == 0 {
                    self.settings.feature_hints_seen |= bit;
                    crate::set_settings_global(self.settings.clone());
                    self.schedule_save();
                    self.schedule_push();
                }
            }
            return;
        }
        // Hộp chọn thư mục thuộc đúng trang Cài đặt gửi lệnh, kể cả ở cửa sổ khác/đang chia màn hình.
        if matches!(&cmd, Command::DownloadChooseDirectory) {
            // Ra khỏi callback cầu nối JS trước khi mở hộp native. Chỉ dùng đúng browser
            // gửi lệnh, không mượn browser nội dung/side bar của cửa sổ đang active.
            post_ui(move || defer(move |sh| {
                let is_settings = sh.tab_of(browser).and_then(|t| sh.session.tabs.get(&t))
                    .is_some_and(|t| t.url.starts_with(SETTINGS_URL));
                if is_settings {
                    if let Some(host) = sh.browser_by_id(browser).and_then(|b| b.host()) {
                        handlers::pick_download_directory(&host, &sh.settings);
                    }
                }
            }));
            return;
        }
        if let Command::Glance { url } = &cmd {
            // Thư viện cũng có cầu lệnh. Dùng đúng trang gửi lệnh, không mượn tab
            // của cửa sổ đang dùng; lệnh muộn từ cửa sổ đã rời đi thì bỏ.
            if self.win_of_sidebar(browser) == Some(self.cur_win) {
                if let Some(b) = self.active_browser() {
                    self.open_peek_from(b.identifier(), url.clone());
                }
            } else if self.win_of_sidebar(browser).is_none() {
                self.open_peek_from(browser, url.clone());
            }
            return;
        }
        // Thẻ tải thuộc đúng thanh bên. Kết quả worker đi qua client dịch riêng,
        // không bao giờ qua cầu lệnh chung (cũng không đổi cửa sổ vì tin nền).
        if let Command::TranslateConsent { token, allow } = &cmd {
            return self.translation_consent_from(browser, token.clone(), *allow);
        }
        if matches!(&cmd, Command::TranslateChunk { .. } | Command::TranslateWorkerReady { .. } |
            Command::TranslateResult { .. } | Command::TranslateError { .. }) { return; }
        // Cú bấm thẻ quyền đến muộn không được kích hoạt cửa sổ cũ.
        if let Command::Permission { id, allow, remember } = &cmd {
            if self.win_of_sidebar(browser) == Some(self.cur_win) {
                self.answer_prompt(*id, *allow, *remember);
            }
            return;
        }
        if matches!(&cmd, Command::LoginSave { .. } | Command::LoginReoffer { .. } | Command::LoginFill { .. } | Command::GenPassword { .. })
            && self.win_of_sidebar(browser).is_none() {
            return;
        }
        // Không đổi cửa sổ để thực hiện lệnh xoá cookie đến muộn của thanh bên cũ.
        if matches!(&cmd, Command::SiteClearCookies { .. })
            && self.win_of_sidebar(browser) != Some(self.cur_win) {
            return;
        }
        // Chỉ thanh bên của chính cửa sổ được khai báo trạng thái ô lệnh.
        if matches!(&cmd, Command::BarEditing { .. }) && self.win_of_sidebar(browser).is_none() {
            return;
        }
        if let Some(w) = self.win_of_sidebar(browser) {
            // Bỏ cú bấm đầu bảng đến muộn sau khi đổi cửa sổ; dọn view ở đúng cửa sổ cũ.
            if w != self.cur_win && matches!(&cmd, Command::PanelPin { .. } | Command::PanelToTab { .. } | Command::PanelClose { .. }) {
                return;
            }
            if w != self.cur_win && Self::sidebar_background_command(&cmd) {
                // Rê chuột đã rời cửa sổ thì không đánh thức tab vô ích.
                if matches!(&cmd, Command::Prewake { .. }) { return; }
                if std::env::var_os("DESKWAY_SELFTEST").is_some() && matches!(&cmd, Command::ExtensionList) {
                    eprintln!("[deskway-win] hỏi tiện ích nền cửa sổ {w}, giữ cửa sổ {}", self.cur_win);
                }
                self.with_win(w, |sh| sh.handle(cmd));
                return;
            }
            self.focus_window(w);
        }
        self.handle(cmd);
    }

    fn content_of(&self, win: u32) -> Option<(Panel, Option<BoxLayout>)> {
        if win == self.cur_win {
            return self.content.clone().map(|c| (c, self.content_layout.clone()));
        }
        self.wins.iter().find(|(id, _)| *id == win).and_then(|(_, c)| c.content.clone().map(|ct| (ct, c.content_layout.clone())))
    }

    /// Chỉ những tab thực sự thuộc cửa sổ đang dựng thanh bên mới nhận thẻ hỏi.
    fn card_front(&self) -> Vec<TabId> {
        let Some(active) = self.session.active_tab() else { return Vec::new() };
        let mut tabs = if self.split.contains(&active) { self.split.clone() } else { vec![active] };
        tabs.retain(|t| self.view_win.get(t).copied() == Some(self.cur_win));
        tabs
    }

    /// Thẻ tải xuống theo tab gốc; khi tab/cửa sổ đã đóng thì vẫn có thẻ ở cửa sổ giữ nó.
    fn download_card_visible(&self, tab: Option<TabId>, win: u32, front: &[TabId]) -> bool {
        if let Some(t) = tab.filter(|t| self.session.tabs.contains_key(t)) {
            return front.contains(&t);
        }
        let owner = if win == self.cur_win || self.wins.iter().any(|(id, _)| *id == win) { win } else { 0 };
        self.cur_win == owner
    }

    pub fn register_download_card(&mut self, id: u32, browser: Option<i32>) {
        let tab = browser.and_then(|b| self.tab_of(b));
        let win = tab.and_then(|t| self.view_win.get(&t).copied())
            .or_else(|| browser.and_then(|b| self.win_of_sidebar(b))).unwrap_or(self.cur_win);
        crate::guard::bind_card(id, tab, win);
        self.refresh_blocked();
    }

    /// Tab đang hiện ở các cửa sổ khác (không cho ngủ, không ẩn).
    fn others_visible(&self) -> Vec<TabId> {
        let mut v = Vec::new();
        for (_, c) in &self.wins {
            let Some(a) = self.session.space(c.space).and_then(|s| s.active) else { continue };
            if c.split.contains(&a) { v.extend(c.split.iter().copied()) } else { v.push(a) }
        }
        v
    }

    fn visible_all(&self) -> Vec<TabId> {
        let mut v = self.visible_tabs();
        v.extend(self.others_visible());
        v
    }

    /// Mở cửa sổ mới (Ctrl+N) với một không gian chưa cửa sổ nào hiện, như cửa sổ mới của Zen.
    fn open_window(&mut self, space: Option<SpaceId>) {
        let shown: Vec<SpaceId> = self.wins.iter().map(|(_, w)| w.space).chain(std::iter::once(self.session.active_space)).collect();
        if let Some(sp) = space {
            if let Some((id, _)) = self.wins.iter().find(|(_, w)| w.space == sp) {
                // Không gian đã có cửa sổ riêng: đưa cửa sổ đó lên.
                let id = *id;
                self.with_win(id, |sh| { if let Some(w) = &sh.window { w.activate(); } });
                return;
            }
            if sp == self.session.active_space {
                return;
            }
        }
        let sp = space.or_else(|| self.session.spaces.iter().map(|s| s.id).find(|id| !shown.contains(id) && self.session.space(*id).map(|s| s.profile != "private").unwrap_or(false)));
        let sp = match sp {
            Some(s) => s,
            None => {
                let n = self.session.spaces.len() + 1;
                self.session.add_space(&trf("Không gian {n}", &[("n", &n.to_string())]), "folder", "blue")
            }
        };
        let id = self.next_win;
        self.next_win += 1;
        let allow = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.wins.push((id, WinCtx { space: sp, last_space: sp, chrome_rgb: self.chrome_rgb, allow: Some(allow.clone()), ..Default::default() }));
        let mut d = MainWindowDelegate::new(id, allow);
        post_ui(move || { window_create_top_level(Some(&mut d)); });
    }

    pub fn on_extra_created(&mut self, win: u32, window: Window) {
        if !self.wins.iter().any(|(id, _)| *id == win) {
            window.close();
            return;
        }
        if self.peek_view.is_some() || self.peek_pending.is_some() {
            self.close_peek();
        }
        if self.settings.look == "calm" && self.cur_win == 0 {
            if let Some(i) = self.panel_open.take() {
                if let Some((_, c)) = self.panels.get(&i) { c.set_visible(0); }
                self.layout_panel();
                let v = self.visible_tabs();
                self.place_panes(&v);
            }
        }
        crate::handlers::EXTRA_WINDOWS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.pane_controls_reset();
        self.swap_ctx(win);
        self.build_window(window);
        if self.session.active_tab().is_none() {
            self.session.open_tab(&newtab_url(), None, true);
        }
        self.show_active();
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-win] mở cửa sổ {win}, không gian {}", self.session.active_space);
        }
    }

    /// Đóng cửa sổ thêm: tab đang thức trong đó chuyển về khung của cửa sổ chính (ẩn), không gian vẫn còn.
    pub fn close_window(&mut self, win: u32) {
        if win == 0 || !self.wins.iter().any(|(id, _)| *id == win) && self.cur_win != win {
            return;
        }
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-win] đóng cửa sổ {win} (đang dùng {})", self.cur_win);
        }
        if self.cur_win == win {
            let back = self.wins.iter().map(|(id, _)| *id).find(|id| *id == 0).or_else(|| self.wins.first().map(|(id, _)| *id));
            if let Some(b) = back {
                self.focus_window(b);
            }
        }
        self.ai_window_gone(win, false);
        let Some((main, layout)) = self.content_of(0) else { return };
        let moving: Vec<TabId> = self.view_win.iter().filter(|(_, w)| **w == win).map(|(t, _)| *t).collect();
        for t in moving {
            if let Some(view) = self.live.get(&t).cloned() {
                unparent(&view);
                view.set_visible(0);
                let mut v = View::from(&view);
                main.add_child_view(Some(&mut v));
                if let Some(l) = &layout {
                    l.set_flex_for_view(Some(&mut v), 1);
                }
                self.hidden_since.entry(t).or_insert_with(std::time::Instant::now);
            }
            self.view_win.insert(t, 0);
        }
        let (w, allow) = self.wins.iter().find(|(id, _)| *id == win).map(|(_, c)| (c.window.clone(), c.allow.clone())).unwrap_or((None, None));
        if let Some(a) = allow {
            a.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        if let Some(w) = w {
            w.close();
        }
        self.schedule_push();
    }

    /// Đóng cửa sổ chính khi còn cửa sổ thêm: đóng các cửa sổ thêm trước (tab về cửa sổ chính), rồi mới đóng hẳn.
    pub fn close_main_with_extras(&mut self) {
        let ids: Vec<u32> = self.wins.iter().map(|(id, _)| *id).filter(|id| *id != 0).collect();
        let ids: Vec<u32> = if self.cur_win != 0 { std::iter::once(self.cur_win).chain(ids).collect() } else { ids };
        for w in ids {
            self.close_window(w);
        }
        post_ui_delayed(400, || defer(|sh| {
            let main = if sh.cur_win == 0 { sh.window.clone() } else { sh.wins.iter().find(|(id, _)| *id == 0).and_then(|(_, c)| c.window.clone()) };
            if let Some(m) = main { m.close(); }
        }));
    }

    pub fn on_extra_destroyed(&mut self, win: u32) {
        self.pane_window_gone(win);
        crate::handlers::EXTRA_WINDOWS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-win] cửa sổ {win} đã đóng");
        }
        if self.cur_win == win {
            if let Some(b) = self.wins.first().map(|(id, _)| *id) {
                self.focus_window(b);
            }
        }
        self.wins.retain(|(id, _)| *id != win);
        self.view_win.retain(|_, w| *w != win);
        self.schedule_push();
    }

    /// Cửa sổ khác đổi cỡ: xếp lại thanh bên, vùng kéo và các trang của cửa sổ đó.
    pub fn on_bounds_of(&mut self, win: u32) {
        if win == self.cur_win {
            self.on_bounds();
            return;
        }
        self.with_win(win, |sh| {
            if !sh.drag_regions.is_empty() {
                let id = sh.sidebar.as_ref().and_then(|v| v.browser()).map(|b| b.identifier()).unwrap_or(-1);
                let r = sh.drag_regions.clone();
                sh.set_drag_regions(id, r);
            }
            sh.layout_sidebar();
        });
        post_ui_delayed(30, move || defer(move |sh| sh.with_win(win, |sh| sh.regrid())));
    }

    // ---------------- Tự kiểm tra (chạy trên máy ảo CI) ----------------
    // DESKWAY_SELFTEST=<thư mục kết quả>, DESKWAY_SELFTEST_URLS="url1 url2 ..."
    // Mở các trang, chờ tải, ghi kết quả, cho tab ngủ, ghi lại, thử đảo tab và chia đôi, rồi đóng.

    fn selftest_start(&mut self) {
        if let Ok(dir) = std::env::var("DESKWAY_SELFTEST") {
            let ms = crate::START.get().map(|s| s.elapsed().as_millis()).unwrap_or(0);
            let _ = std::fs::write(PathBuf::from(dir).join("startup.json"), format!("{{\"window_ms\": {ms}}}"));
        }
        if let Ok(p) = std::env::var("DESKWAY_SELFTEST_CSV") {
            let csv = std::fs::read_to_string(p).unwrap_or_default();
            let r = self.vault().import_csv(&csv);
            let _ = self.vault().save();
            eprintln!("[deskway-login] nhập CSV thử: {r:?}");
        }
        let urls: Vec<String> = std::env::var("DESKWAY_SELFTEST_URLS")
            .unwrap_or_default()
            .split_whitespace()
            .map(String::from)
            .collect();
        let first = self.session.active_tab();
        for u in &urls {
            let id = self.session.open_tab(u, None, false);
            self.wake(id);
        }
        if let Some(f) = first {
            self.session.activate(f);
        }
        // Mở bằng một liên kết (như bấm từ ứng dụng khác): giữ tab của liên kết, như khi người dùng mở.
        // Trước đây bài thử luôn chuyển sang tab thứ hai, nên tưởng liên kết không thành tab đang xem.
        let from_link = std::env::args().skip(1).any(|a| !a.starts_with('-') && !a.trim().is_empty());
        if !from_link {
            if let Some(t) = self.session.order(self.session.active_space).get(1).copied() {
                self.session.activate(t);
            }
        }
        self.show_active();
        let wait: i64 = std::env::var("DESKWAY_SELFTEST_WAIT").ok().and_then(|v| v.parse().ok()).unwrap_or(40) * 1000;
        post_ui_delayed(wait, || defer(|sh| sh.selftest_phase(1)));

    }

    fn selftest_report(&self, phase: u32) {
        let Ok(dir) = std::env::var("DESKWAY_SELFTEST") else { return };
        let tabs: Vec<serde_json::Value> = self
            .session
            .order(self.session.active_space)
            .iter()
            .filter_map(|t| self.session.tabs.get(t))
            .map(|t| serde_json::json!({"title": t.title, "url": t.url, "blocked": t.blocked, "sleeping": t.sleeping, "loading": t.loading}))
            .collect();
        let v = serde_json::json!({
            "phase": phase,
            "live": self.live.len(),
            "browsers_alive": crate::handlers::browser_count(),
            "cold": self.cold.len(),
            "closing": self.closing.len(),
            "total_blocked": crate::blocker::total_blocked(),
            "split": self.split,
            "split_mode": self.split_mode,
            "islands": self.session.current().items.iter().filter(|i| matches!(i, crate::model::Item::Island(_))).count(),
            "tabs": tabs,
        });
        let _ = std::fs::write(PathBuf::from(dir).join(format!("phase{phase}.json")), serde_json::to_string_pretty(&v).unwrap());
    }

    fn selftest_phase(&mut self, phase: u32) {
        self.refresh_blocked();
        self.selftest_report(phase);
        match phase {
            1 => {
                // Đợi 8 giây để đo RAM khi mọi tab cùng thức, rồi cho mọi tab không xem ngủ.
                post_ui_delayed(8_000, || {
                    defer(|sh| {
                        let visible = sh.visible_tabs();
                        let all: Vec<TabId> = sh.live.keys().copied().filter(|t| !visible.contains(t)).collect();
                        let cold = std::env::var("DESKWAY_SELFTEST_MODE").map(|m| m == "cold").unwrap_or(false);
                        for t in all {
                            if cold {
                                // Đánh dấu trạng thái trong trang để kiểm tra lúc rã đông có giữ nguyên không.
                                if let Some(f) = sh.browser(t).and_then(|b| b.main_frame()) {
                                    f.execute_java_script(Some(&cs("window.__dwMark='dw-mark-42';window.__dwTicks=0;setInterval(()=>window.__dwTicks++,100);console.log('[deskway-frozencheck] đánh dấu '+location.host)")), Some(&cs("deskway://selftest")), 0);
                                }
                                sh.make_cold(t);
                                // 5 giây sau gửi một dòng lệnh: trang đã đóng băng thì không chạy, chỉ chạy khi rã đông.
                                if let Some(id) = sh.browser(t).map(|b| b.identifier()) {
                                    post_ui_delayed(5_000, move || defer(move |sh| {
                                        if let Some(f) = sh.tab_of(id).and_then(|t| sh.browser(t)).and_then(|b| b.main_frame()) {
                                            f.execute_java_script(Some(&cs("console.log('[deskway-frozencheck] 5 giây sau, hẹn giờ đã chạy '+window.__dwTicks+' lần (0 là đã đóng băng), dấu='+window.__dwMark)")), Some(&cs("deskway://selftest")), 0);
                                        }
                                    }));
                                }
                            } else {
                                sh.put_to_sleep(t);
                            }
                        }
                        if cold {
                            // Sau khi đo: mở lại tab lạnh thứ hai (VnExpress) và đo thời gian nó chạy lại.
                            post_ui_delayed(12_000, || defer(|sh| {
                                // Chọn một tab đang lạnh (không phải tab đang xem).
                                let order = sh.session.order(sh.session.active_space);
                                let Some(&t) = order.iter().find(|t| sh.cold.contains(t)) else { return };
                                let Some(id) = sh.browser(t).map(|b| b.identifier()) else { return };
                                sh.resume_probe = Some((id, std::time::Instant::now()));
                                sh.handle(Command::Activate { tab: t });
                                if let Some(f) = sh.browser(t).and_then(|b| b.main_frame()) {
                                    f.execute_java_script(Some(&cs("console.log('[deskway-resume]'+(window.__dwMark||'none')+' '+location.href+' tuổi trang '+Math.round(performance.now()/1000)+' giây, hẹn giờ '+window.__dwTicks)")), Some(&cs("deskway://selftest")), 0);
                                }
                            }));
                        }
                        sh.schedule_push();
                        post_ui_delayed(8_000, || defer(|sh| sh.selftest_report(15)));
                        if std::env::var("DESKWAY_SELFTEST_QUICK").is_ok() {
                            post_ui_delayed(20_000, || defer(|sh| {
                                sh.save_now();
                                std::process::exit(0);
                            }));
                        }
                        post_ui_delayed(10_000, || defer(|sh| sh.selftest_phase(2)));
                    })
                });
            }
            2 => {
                // Gom 2 tab đầu thành đảo, chia đôi màn hình với tab kế tiếp.
                let order = self.session.order(self.session.active_space);
                if order.len() >= 3 {
                    self.handle(Command::Group { tabs: vec![order[1], order[2]], name: "Đảo thử".into() });
                    self.handle(Command::Split { tab: order[2] });
                }
                self.ui_call("__dw.focusBar('go')");
                post_ui_delayed(12_000, || defer(|sh| sh.selftest_phase(3)));
            }
            _ => {
                // Mở cửa sổ kiểu Chrome của Cửa hàng Chrome để thử phần tiện ích.
                handlers::open_chrome_window("https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh");
                // Thử cài tiện ích trên Windows cần cửa sổ cửa hàng còn mở: không tự thoát.
                if std::env::var("DESKWAY_SELFTEST_NOEXIT").is_ok() {
                    // Thử dài (chỉ ở bài săn lỗi): thêm trang tiện ích, rồi mở và đóng một cửa sổ thứ hai.
                    if std::env::var("DESKWAY_SELFTEST_LONG").is_err() {
                        return;
                    }
                    post_ui_delayed(15_000, || handlers::open_chrome_window("chrome://extensions"));
                    post_ui_delayed(25_000, || defer(|sh| sh.open_window(None)));
                    post_ui_delayed(35_000, || defer(|sh| {
                        let id = sh.session.open_tab("https://example.com/", None, true);
                        sh.wake(id);
                        sh.show_active();
                        let others: Vec<u32> = sh.wins.iter().map(|(id, _)| *id).collect();
                        if let Some(w) = others.first() { sh.focus_window(*w); }
                        eprintln!("[deskway-win] thử dài: {} cửa sổ, đang dùng {}", 1 + sh.wins.len(), sh.cur_win);
                    }));
                    post_ui_delayed(50_000, || defer(|sh| {
                        let w = sh.cur_win;
                        if w != 0 { sh.close_window(w); } else if let Some(o) = sh.wins.first().map(|(id, _)| *id) { sh.close_window(o); }
                        eprintln!("[deskway-win] thử dài: đóng cửa sổ thêm");
                    }));
                    return;
                }
                post_ui_delayed(12_000, || {
                    defer(|sh| {
                        sh.save_now();
                        // Tự kiểm tra xong: thoát hẳn (cửa sổ tiện ích vẫn đang mở).
                        std::process::exit(0);
                    })
                });
            }
        }
    }

    fn register_accelerators(&self, w: &Window) {
        use acc::*;
        // (lệnh, phím, shift, ctrl, alt)
        // Phím đổi được ở Cài đặt > Phím tắt (keys.rs); tổ hợp sai hoặc để trống là tắt lệnh đó.
        for (_, _, id, combo) in crate::keys::effective(&self.settings.keys) {
            if let Some((key, sh, ct, al)) = crate::keys::parse(&combo) {
                w.set_accelerator(id, key, sh, ct, al, 1);
            }
        }
        for n in 1..=9 {
            w.set_accelerator(GOTO_BASE + n, 0x30 + n, 0, 1, 0, 1);
            w.set_accelerator(SPACE_BASE + n, 0x30 + n, 0, 1, 1, 1);
            w.set_accelerator(SPACE_ALT_BASE + n, 0x30 + n, 0, 0, 1, 1);
        }
    }

    pub fn on_window_destroyed(&mut self) {
        self.pane_window_gone(0);
        self.translation_shutdown();
        // Cửa sổ chính đóng: các trường cửa sổ phải là của cửa sổ chính.
        self.swap_ctx(0);
        self.save_now();
        // CEF đã huỷ các view nổi cùng cửa sổ: chỉ bỏ tham chiếu.
        self.ai_window_gone(0, true);
        self.peek_view = None;
        self.panels.clear();
        self.panel_open = None;
        self.live.clear();
        self.sidebar = None;
        self.sidebar_ctrl = None;
        self.native_panes = None;
        self.content = None;
        self.window = None;
        handlers::window_destroyed();
        self.quit_watchdog();
    }

    /// Cửa sổ chính đã đóng mà Deskway chưa thoát (còn trình duyệt chưa đóng xong: tab đang dỡ, cửa sổ
    /// Cửa hàng Chrome, cửa sổ nhỏ...): sau 3 giây ghi cookie xuống đĩa rồi thoát vòng lặp. Lần mở sau nhờ vậy
    /// không gặp một Deskway cũ không có cửa sổ.
    fn quit_watchdog(&mut self) {
        if self.quit_armed {
            return;
        }
        self.quit_armed = true;
        let started = std::time::Instant::now();
        // Luồng riêng phòng khi luồng giao diện bị treo: quá 20 giây thì thoát hẳn.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(20));
            if crate::FINISHING.load(std::sync::atomic::Ordering::SeqCst) {
                return; // đang thay file cập nhật: để nó làm xong
            }
            eprintln!("[deskway-quit] treo khi tắt, thoát hẳn sau {} giây", started.elapsed().as_secs());
            std::process::exit(0);
        });
        let wait = if self.quit_now { 300 } else { 3000 };
        post_ui_delayed(wait, || defer(|sh| {
            eprintln!("[deskway-quit] cửa sổ đã đóng, còn {} trình duyệt: ghi cookie rồi thoát", handlers::browser_count());
            sh.save_now();
            sh.purge_thumbs();
            sh.flush_cookies();
            post_ui_delayed(700, || quit_message_loop());
        }));
    }

    fn flush_cookies(&mut self) {
        if let Some(m) = cookie_manager_get_global_manager(None) {
            m.flush_store(None);
        }
        for c in self.contexts.values() {
            if let Some(m) = c.cookie_manager(None) {
                m.flush_store(None);
            }
        }
    }

    pub fn on_media(&mut self, browser: i32, frame: String, on: bool) {
        let set = self.media.entry(browser).or_default();
        if on { set.insert(frame); } else { set.remove(&frame); }
        let audible = !set.is_empty();
        if let Some(tab) = self.tab_of(browser) {
            if let Some(t) = self.session.tabs.get_mut(&tab) {
                if t.audible != audible {
                    t.audible = audible;
                    self.schedule_push();
                }
            }
        }
    }

    /// Hiện thông báo ngắn trên thanh bên. Thanh bên chưa tải xong thì xếp hàng,
    /// push_now rút ra hiện một lần (mẫu safefile::take_notices), không để mất báo lỗi.
    pub fn toast(&mut self, msg: &str) {
        let ready = self.sidebar.as_ref().and_then(|v| v.browser()).map(|b| b.is_loading() == 0).unwrap_or(false);
        if ready {
            self.ui_call(&format!("window.__dw&&__dw.toast({})", serde_json::to_string(msg).unwrap_or_default()));
        } else {
            if self.pending_toasts.len() < 8 && self.pending_toasts.last().map(|m| m.as_str()) != Some(msg) {
                self.pending_toasts.push(msg.to_string());
            }
            self.schedule_push();
        }
    }

    /// Ảnh chụp trang đã ghi (hoặc lỗi): luôn báo; lưu được thì đưa vào danh sách
    /// Tải xuống (mở được, hiện trong thư mục bằng DownloadOpen/DownloadShow sẵn có).
    pub fn on_screenshot(&mut self, path: PathBuf, saved: bool) {
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-shot] {} {}", saved, path.display());
        }
        let pending = self.shot_pending.remove(&path);
        let was_pending = pending.is_some();
        let url = pending.unwrap_or_default();
        let size = std::fs::metadata(&path).map(|m| m.len() as i64).unwrap_or(0);
        if !saved || size <= 0 {
            // File ghi dở của chính lần chụp này: xoá để không để lại ảnh hỏng trong Tải xuống.
            if was_pending && path.exists() {
                let _ = std::fs::remove_file(&path);
            }
            self.toast(tr("Không chụp được trang này"));
            return;
        }
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        // Cùng một file báo hai lần (kết quả đến sau khi đã hết hạn chờ) thì không nhân đôi mục.
        if !self.downloads.iter().any(|d| d.path == path.to_string_lossy()) {
            let mut id = self.next_shot_id;
            while self.downloads.iter().any(|d| d.id == id) {
                id = id.wrapping_add(1).max(0xF000_0000);
            }
            self.next_shot_id = id.wrapping_add(1).max(0xF000_0000);
            self.downloads.insert(0, Download {
                id,
                name: name.clone(),
                path: path.to_string_lossy().to_string(),
                url,
                percent: 100,
                received: size,
                total: size,
                speed: 0,
                state: "done".into(),
            });
            self.downloads.truncate(30);
        }
        self.schedule_push();
        // Nói cả thư mục để người dùng biết tìm ở đâu (ảnh cũng có trong danh sách Tải xuống, nút Mở thư mục).
        let dir = path.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
        let msg = trf("Đã lưu ảnh {name} vào {dir}", &[("name", &name), ("dir", &dir)]);
        self.toast(&msg);
    }

    /// Hết hạn chờ kết quả chụp: DevTools không trả lời (bảng web phủ trang, trang treo)
    /// thì báo lỗi một lần. Kết quả đến muộn sau đó vẫn vào Tải xuống qua on_screenshot.
    fn screenshot_timed_out(&mut self, path: &std::path::Path) {
        if self.shot_pending.remove(path).is_some() {
            if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                eprintln!("[deskway-shot] timeout {}", path.display());
            }
            self.toast(tr("Không chụp được trang này"));
        }
    }

    /// Trình duyệt để chụp theo mã: tab thường, bảng web và khung xem nhanh đều chụp được.
    /// (browser_by_id chỉ biết tab, nên chụp từ bảng web trước đây trượt im lặng.)
    fn browser_for_screenshot(&self, id: i32) -> Option<Browser> {
        if let Some(b) = self.browser_by_id(id) {
            return Some(b);
        }
        for (view, _) in self.panels.values() {
            if let Some(b) = view.browser() {
                if b.identifier() == id {
                    return Some(b);
                }
            }
        }
        self.peek_view.as_ref().and_then(|(v, _, _)| v.browser()).filter(|b| b.identifier() == id)
    }

    /// Bắt đầu chụp một trang: đặt tên có ngày giờ và tên trang đã làm sạch, tránh trùng,
    /// hẹn hết hạn chờ. Không chụp được ở bất kỳ bước nào cũng báo lỗi bằng toast.
    fn start_screenshot(&mut self, browser: i32, page: &str) {
        let Some(b) = self.browser_for_screenshot(browser) else {
            return self.screenshot_failed("no-page");
        };
        if b.host().is_none() {
            return self.screenshot_failed("no-host");
        }
        let title = self
            .tab_of(browser)
            .and_then(|t| self.session.tabs.get(&t))
            .map(|t| t.title.clone())
            .or_else(|| {
                self.panels.iter().find_map(|(i, (view, _))| {
                    let is = view.browser().map(|x| x.identifier() == browser).unwrap_or(false);
                    is.then(|| self.settings.panels.get(*i).map(|p| p.name.clone()).unwrap_or_default())
                })
            })
            .unwrap_or_default();
        let mut name = clean_page_name(&title);
        if name.is_empty() {
            name = clean_page_name(&host_of(page));
        }
        if name.is_empty() {
            name = tr("trang").to_string();
        }
        let Some(dir) = handlers::download_directory(&self.settings) else {
            if std::env::var_os("DESKWAY_SELFTEST").is_some() { eprintln!("[deskway-shot] fail no-folder"); }
            return;
        };
        let file_name = trf("Ảnh chụp {name} {stamp}.png", &[("name", &name), ("stamp", &local_stamp())]);
        let pending = &self.shot_pending;
        let path = unique_screenshot_path(&dir, &file_name, |p| p.exists() || pending.contains_key(p));
        self.shot_pending.insert(path.clone(), page.to_string());
        let wait = path.clone();
        post_ui_delayed(15_000, move || defer(move |sh| sh.screenshot_timed_out(&wait)));
        if !crate::cold::screenshot(&b, path.clone()) {
            // CEF không nhận lệnh chụp (trang chưa sẵn sàng): báo ngay, không chờ 15 giây.
            self.shot_pending.remove(&path);
            self.screenshot_failed("cef-refused");
        }
    }

    fn screenshot_failed(&mut self, why: &str) {
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-shot] fail {why}");
        }
        self.toast(tr("Không chụp được trang này"));
    }

    /// Video trong tab bắt đầu hoặc thôi nổi (picture-in-picture).
    pub fn on_pip(&mut self, browser: i32, on: bool) {
        let Some(tab) = self.tab_of(browser) else { return };
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-pip] {} tab {tab}", if on { "nổi" } else { "thu về" });
        }
        if on { self.pip.insert(tab); } else { self.pip.remove(&tab); }
    }

    pub fn on_video(&mut self, browser: i32, on: bool) {
        let Some(tab) = self.tab_of(browser) else { return };
        if on { self.video.insert(tab); } else { self.video.remove(&tab); }
    }

    /// Trang mở hoặc đóng hết kết nối trực tiếp (WebSocket, WebRTC, WebTransport).
    pub fn on_live(&mut self, browser: i32, on: bool) {
        if on { self.live_conn.insert(browser); } else { self.live_conn.remove(&browser); }
    }

    pub fn on_media_reset(&mut self, browser: i32) {
        if self.media.remove(&browser).map(|s| !s.is_empty()).unwrap_or(false) {
            self.on_media(browser, String::new(), false);
        }
    }

    fn vault(&mut self) -> &mut crate::vault::Vault {
        self.vault.get_or_insert_with(|| crate::vault::Vault::open(&profile()))
    }

    /// Trang có ô đăng nhập: điền mật khẩu đã lưu cho đúng tên miền của khung chính.
    /// `url` là địa chỉ khung chính do Chromium báo, không phải do trang tự nói.
    pub fn on_login_form(&mut self, browser: i32, url: String) {
        if !self.settings.autofill_passwords {
            return;
        }
        let Some(tab) = self.by_browser.get(&browser).copied() else { return };
        // Không gian riêng tư: không điền, không gợi ý.
        if self.session.profile_of(tab) == "private" {
            return;
        }
        let found = self.vault().find(&url).first().map(|l| l.username.clone());
        let Some(user) = found else { return };
        // Không điền ngay: hỏi trên thẻ của Deskway, người dùng bấm Điền mới điền.
        let id = self.pending_fill.offer(browser, tab, (url, user));
        self.schedule_push();
        // Bài thử tự động (không có người bấm): giả lập bấm Điền.
        if std::env::var_os("DESKWAY_SELFTEST_PRESS_FILL").is_some() {
            if let Some(card) = self.pending_fill.take(id, &[tab]) { self.do_login_fill(card); }
        }
    }

    /// Điền mật khẩu đã lưu sau khi người dùng bấm Điền trên thẻ của Deskway. Mã điền chạy một lần, không để
    /// lại hàm nào trên trang; chỉ điền vào khung chính khi nó vẫn đúng là trang đã hỏi.
    fn do_login_fill(&mut self, card: TabCard<(String, String)>) {
        let browser = card.browser;
        let (url, user) = card.payload;
        let pass = self.vault().find(&url).iter().find(|l| l.username == user).map(|l| l.password.clone());
        let Some(pass) = pass else { return };
        let Some(f) = self.browser_by_id(browser).and_then(|b| b.main_frame()) else { return };
        if crate::vault::norm_host(&crate::tasks::s(&f.url())) != crate::vault::norm_host(&url) {
            return;
        }
        let js = fill_js(&user, &pass, false);
        f.execute_java_script(Some(&cs(&js)), Some(&cs("deskway://passwords")), 0);
        if std::env::var("DESKWAY_SELFTEST").is_ok() {
            eprintln!("[deskway-login] đã điền cho {} sau khi bấm Điền", crate::vault::norm_host(&url));
        }
    }

    /// Trang https vừa gửi ô đăng nhập. Địa chỉ là của khung chính do Chromium báo.
    pub fn on_new_password_field(&mut self, browser: i32, url: String) {
        let Some(tab) = self.tab_of(browser) else { return };
        if self.session.profile_of(tab) == "private" { return; }
        let host = crate::vault::norm_host(&url);
        if !self.settings.offer_save_passwords || self.settings.never_save_passwords.contains(&host) || self.gen_done.contains(&host) {
            return;
        }
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-newpw] gợi ý mật khẩu mạnh cho {}", crate::vault::norm_host(&url));
        }
        self.pending_gen.offer(browser, tab, url);
        self.schedule_push();
    }

    pub fn on_login_submit(&mut self, browser: i32, url: String, user: String, pass: String) {
        if !self.settings.offer_save_passwords {
            return;
        }
        // Không gian riêng tư: không hỏi lưu mật khẩu.
        let Some(tab) = self.tab_of(browser) else { return };
        if self.session.profile_of(tab) == "private" { return; }
        // Đã gửi biểu mẫu: những thẻ hỏi điền/tạo trên biểu mẫu cũ không cần nữa.
        self.pending_fill.remove_browser(browser);
        self.pending_gen.remove_browser(browser);
        self.schedule_push();
        let host = crate::vault::norm_host(&url);
        // Lưu không hỏi chỉ khi đúng là mật khẩu Deskway vừa tạo cho đúng trang này (trang không tự nhận được).
        let generated = self.gen_pass.as_ref().map(|(b, h, p)| *b == browser && *h == host && *p == pass).unwrap_or(false);
        if generated && !host.is_empty() {
            if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                eprintln!("[deskway-loginsave] lưu mật khẩu mạnh Deskway đã tạo cho {host}");
            }
            self.pending_login.remove_browser(browser);
            self.gen_pass = None;
            self.gen_done.insert(host.clone());
            // Giữ hành vi tự lưu mật khẩu mạnh do chính Deskway tạo; không mượn thẻ của tab khác.
            self.save_login_answer((url, user, pass, false), true, false);
            return;
        }
        if host.is_empty() || self.settings.never_save_passwords.contains(&host) {
            return;
        }
        let same = self.vault().find(&url).iter().find(|l| l.username == user).map(|l| l.password == pass);
        if same == Some(true) {
            return;
        }
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-loginsave] hỏi lưu cho {host}");
        }
        self.login_later.remove_browser(browser);
        self.pending_login.offer(browser, tab, (url, user, pass, same.is_some()));
        self.schedule_push();
    }

    /// Phần lưu như trước; thẻ hỏi đã được xác thực đúng mã và đúng tab trước khi gọi.
    fn save_login_answer(&mut self, (url, user, pass, _): (String, String, String, bool), save: bool, never: bool) {
        let host = crate::vault::norm_host(&url);
        if save {
            let origin = match url.split_once("://") {
                Some((sch, rest)) => format!("{sch}://{}/", rest.split(['/', '?', '#']).next().unwrap_or("")),
                None => url.clone(),
            };
            let v = self.vault();
            v.remove(&host, &user);
            v.logins.push(crate::vault::Login { url: origin, username: user, password: pass, note: String::new() });
            let r = v.save();
            self.ui_call(&format!("__dw.toast({})", serde_json::to_string(&match r {
                Ok(()) => trf("Đã lưu mật khẩu cho {host}", &[("host", &host)]),
                Err(e) => trf("Không lưu được mật khẩu: {e}", &[("e", &e.to_string())]),
            }).unwrap_or_default()));
            // Đổi ý sau khi chọn không bao giờ: bỏ trang khỏi danh sách đó.
            if self.settings.never_save_passwords.contains(&host) {
                self.settings.never_save_passwords.retain(|h| h != &host);
                self.settings.save(&profile());
            }
        } else if never && !self.settings.never_save_passwords.contains(&host) {
            self.settings.never_save_passwords.push(host);
            self.settings.save(&profile());
        }
        self.schedule_push();
    }

    pub fn on_zap(&mut self, browser: i32, host: String, sel: String, done: bool) {
        if done {
            crate::handlers::zapping().lock().unwrap().remove(&browser);
            let picked = self.zap_picked.remove(&browser).unwrap_or(0);
            self.ui_call(&format!("__dw.toast({})", serde_json::to_string(zap_done_text(picked)).unwrap_or_default()));
            return;
        }
        let h = host.trim_start_matches("www.").to_string();
        if h.is_empty() || sel.is_empty() || sel.len() > 300 {
            return;
        }
        let list = self.settings.zapped.entry(h).or_default();
        if !list.contains(&sel) && list.len() < 100 {
            list.push(sel);
            *self.zap_picked.entry(browser).or_insert(0) += 1;
        }
        crate::set_settings_global(self.settings.clone());
        self.settings.save(&profile());
        self.schedule_push();
    }

    /// Chỉ lệnh UI (hoặc một lượt post_ui riêng), không gọi trong callback xếp bố cục.
    /// Dùng các nhóm Panel có BoxLayout cố định: luôn chỉ CEF đặt bounds của BrowserView.
    fn layout_split(&mut self, visible: &[TabId]) {
        let Some(ct) = self.content.clone() else { return };
        self.sync_content_insets(&ct);
        self.sync_native_panes(visible);
        ct.layout();
        self.place_panes(visible);
    }

    /// Đặt thanh bên bên trái hay bên phải: đổi chỗ khoảng chừa trong bố cục gốc và lề của khung trang.
    fn apply_sidebar_side(&mut self, w: &Window) {
        let right = self.settings.sidebar_right;
        if let Some(sl) = &self.slot {
            let mut v = View::from(sl);
            w.reorder_child_view(Some(&mut v), if right { -1 } else { 0 });
        }
        w.invalidate_layout();
        w.layout();
        self.layout_sidebar();
        self.layout_peek();
        self.layout_panel();
        let v = self.visible_tabs();
        self.layout_split(&v);
    }

    /// Tách một tab ra cửa sổ riêng (như kéo tab ra khỏi cửa sổ ở Zen, Chrome).
    fn detach(&mut self, tab: TabId) {
        self.detach_as(tab, false);
    }

    fn detach_as(&mut self, tab: TabId, small: bool) {
        if self.detached.contains_key(&tab) || !self.session.tabs.contains_key(&tab) {
            return;
        }
        if self.split.contains(&tab) {
            self.split.retain(|t| *t != tab);
            if self.split.len() < 2 {
                self.split.clear();
            }
        }
        self.wake(tab);
        let Some(view) = self.live.get(&tab).cloned() else { return };
        unparent(&view);
        self.view_win.remove(&tab);
        self.hidden_since.remove(&tab);
        if self.cold.remove(&tab) {
            if let Some(b) = self.browser(tab) {
                crate::cold::thaw(&b);
            }
        }
        let released = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.detached.insert(tab, (None, released.clone()));
        let title = self.session.tabs.get(&tab).map(|t| t.title.clone()).unwrap_or_default();
        // Cửa sổ chính chuyển sang tab khác.
        if self.session.active_tab() == Some(tab) {
            let space = self.session.active_space;
            let next = self
                .session
                .order(space)
                .into_iter()
                .filter(|t| *t != tab && !self.detached.contains_key(t))
                .max_by_key(|t| self.session.tabs.get(t).map(|x| x.last_active).unwrap_or(0));
            match next {
                Some(n) => self.session.activate(n),
                None => {
                    self.session.open_tab(&newtab_url(), None, true);
                }
            }
        }
        if small {
            self.little.insert(tab);
        }
        handlers::open_detached(tab, view, title, released, small);
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-detach] tách tab {tab} ra cửa sổ riêng");
        }
        self.show_active();
    }

    pub fn on_detached_created(&mut self, tab: TabId, w: Window) {
        if let Some(e) = self.detached.get_mut(&tab) {
            e.0 = Some(w);
        }
        self.schedule_push();
    }

    // ---------------- Khoá không gian (Windows Hello) ----------------

    /// Hỏi Windows Hello; được thì mở khoá (và bỏ khoá hẳn nếu `set` là Some(false)) rồi chuyển sang không gian đó.
    fn hello_then(&mut self, space: SpaceId, set: Option<bool>) {
        if self.hello_busy {
            return;
        }
        self.hello_busy = true;
        let name = self.session.space(space).map(|s| s.name.clone()).unwrap_or_default();
        let hwnd = self.window.as_ref().map(|w| raw_hwnd(w)).unwrap_or(0);
        std::thread::spawn(move || {
            // Máy không còn Windows Hello (tắt mã PIN, đổi máy, lỗi dịch vụ): vẫn cho vào để không mất tab.
            let r = if crate::hello::available() {
                crate::hello::verify(hwnd, &trf("Mở không gian {name} trong Deskway", &[("name", &name)]))
            } else {
                Err(String::from("no-hello"))
            };
            defer(move |sh| {
                sh.hello_busy = false;
                match r {
                    Ok(true) => {
                        sh.unlocked.insert(space);
                        if let Some(false) = set {
                            if let Some(s) = sh.session.spaces.iter_mut().find(|s| s.id == space) {
                                s.locked = false;
                            }
                            sh.after_change();
                        }
                        sh.handle(Command::SpaceSwitch { space });
                    }
                    Ok(false) => sh.ui_call(&format!("__dw.toast({})", serde_json::to_string(tr("Chưa xác nhận Windows Hello, không gian vẫn khoá")).unwrap_or_default())),
                    Err(e) => {
                        // Không hỏi được Windows Hello thì mở luôn, báo rõ là lần này không kiểm tra được.
                        let msg = if e == "no-hello" {
                            tr("Máy không còn Windows Hello nên Deskway mở không gian này không cần xác nhận. Bỏ khoá trong menu biểu tượng không gian nếu không cần nữa").to_string()
                        } else {
                            trf("Không hỏi được Windows Hello ({e}), Deskway mở không gian này không cần xác nhận", &[("e", &e.to_string())])
                        };
                        sh.ui_call(&format!("__dw.toast({})", serde_json::to_string(&msg).unwrap_or_default()));
                        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                            eprintln!("[deskway-hello] không có Windows Hello, mở không gian {space}");
                        }
                        sh.unlocked.insert(space);
                        if let Some(false) = set {
                            if let Some(s) = sh.session.spaces.iter_mut().find(|s| s.id == space) {
                                s.locked = false;
                            }
                            sh.after_change();
                        }
                        sh.handle(Command::SpaceSwitch { space });
                    }
                }
            });
        });
    }

    // ---------------- Thư mục sống (RSS) ----------------

    /// Tải nguồn tin ở luồng phụ; xong thì thêm bài vào đảo (hoặc tạo đảo mới khi `island` trống).
    fn feed_fetch(&mut self, island: Option<crate::model::IslandId>, url: String) {
        if url.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            let r = crate::feed::fetch(&url);
            defer(move |sh| sh.on_feed(island, url, r));
        });
    }

    fn on_feed(&mut self, island: Option<crate::model::IslandId>, url: String, r: Result<(String, Vec<crate::feed::Entry>), String>) {
        let (title, entries) = match r {
            Ok(x) => x,
            Err(e) => {
                if island.is_none() {
                    let msg = trf("Không đọc được nguồn tin: {e}", &[("e", &e.to_string())]);
                    self.ui_call(&format!("__dw.toast({})", serde_json::to_string(&msg).unwrap_or_default()));
                }
                if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                    eprintln!("[deskway-feed] lỗi {url}: {e}");
                }
                return;
            }
        };
        let pairs: Vec<(String, String)> = entries.into_iter().map(|e| (e.title, e.link)).collect();
        let live = self.live.keys().copied().collect::<HashSet<_>>();
        let island = match island {
            Some(i) => i,
            None => {
                // Đảo mới: lấy bài đầu làm tab gốc rồi gom lại.
                let Some((t0, l0)) = pairs.first().cloned() else { return };
                let id = self.session.open_tab(&l0, None, false);
                if let Some(t) = self.session.tabs.get_mut(&id) {
                    t.title = t0;
                    t.last_active = 0;
                }
                let name = if title.is_empty() { tr("Thư mục sống").to_string() } else { title.chars().take(40).collect() };
                let Some(isl) = self.session.group(&[id], &name) else { return };
                if let Some(i) = self.session.island_mut(isl) {
                    i.feed = url.clone();
                    i.feed_seen.push(l0);
                }
                isl
            }
        };
        let n = self.session.feed_add(island, &pairs, FEED_CAP, &|t| live.contains(&t));
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-feed] {url}: {n} bài mới");
        }
        self.after_change();
    }

    fn test_cmds(&mut self) {
        let Ok(dir) = std::env::var("DESKWAY_SELFTEST") else { return };
        let dir = PathBuf::from(dir);
        if let Ok(text) = std::fs::read_to_string(dir.join("cmds.jsonl")) {
            if text.len() > self.test_cmd_off {
                let new = text[self.test_cmd_off..].to_string();
                // Chỉ đọc tới hết dòng cuối đã ghi xong.
                if let Some(end) = new.rfind('\n') {
                    self.test_cmd_off += end + 1;
                    for line in new[..end].lines().map(str::trim).filter(|l| !l.is_empty()) {
                        if line == "probe" {
                            self.test_probe(&dir);
                        } else if line == "relayout" {
                            // Chỉ SELFTEST: yêu cầu CEF xếp lại khi kích thước cửa sổ không đổi.
                            if let Some(w) = &self.window {
                                w.invalidate_layout();
                                w.layout();
                            }
                            self.regrid();
                        } else if let Some(rest) = line.strip_prefix("uiw:") {
                            // Chỉ ở SELFTEST: quan sát/gửi IPC nền từ đúng thanh bên, không đổi cửa sổ.
                            if let Some((win, js)) = rest.split_once(':') {
                                if let Ok(win) = win.parse::<u32>() {
                                    self.with_win_pub(win, js);
                                }
                            }
                        } else if let Some(js) = line.strip_prefix("ui:") {
                            // Chỉ trong bài thử: chạy JS trên thanh bên (mở bảng RAM để chụp ảnh...).
                            let sid = self.sidebar.as_ref().and_then(|v| v.browser()).map(|b| b.identifier()).unwrap_or(-1);
                            eprintln!("[deskway-ui-cmd] cửa sổ {} thanh bên {sid}", self.cur_win);
                            self.ui_call(js);
                        } else if let Some(js) = line.strip_prefix("ai:") {
                            self.ai_test(js);
                        } else if let Some(js) = line.strip_prefix("page:") {
                            // Chỉ trong bài thử: chạy JS trên trang đang mở (đọc trạng thái video, ghi vào tiêu đề).
                            if let Some(b) = self.active_browser() {
                                crate::cold::eval_gesture(&b, js);
                            }
                        } else if let Some(rest) = line.strip_prefix("wheel-burst:") {
                            // SELFTEST: nhiều nhịp wheel nhỏ qua đúng API nhập liệu của CEF,
                            // khác với dispatchEvent giả (isTrusted=false). Không mô phỏng phần cứng.
                            let values: Vec<i32> = rest.split(',').filter_map(|v| v.parse().ok()).collect();
                            if let ([x, y, dx, dy, n], Some(b)) = (values.as_slice(), self.active_browser()) {
                                let (x, y, dx, dy, n) = (*x, *y, *dx, *dy, (*n).clamp(1, 16));
                                let id = b.identifier();
                                for i in 0..n {
                                    post_ui_delayed(30 * i as i64, move || defer(move |sh| {
                                        if let Some(host) = sh.active_browser().filter(|b| b.identifier() == id).and_then(|b| b.host()) {
                                            // Blink đảo dấu wheel nội bộ khi tạo DOM WheelEvent.
                                            // Dùng đơn vị pixel chính xác, không phụ thuộc số dòng cuộn của Windows.
                                            host.send_wheel_event(Some(&WheelInputEvent {
                                                x: x as f32, y: y as f32,
                                                delta_x: -dx as f32, delta_y: -dy as f32,
                                                delta_units: GestureScrollUnits::PRECISE_PIXEL,
                                                phase: WheelEventPhase::NONE,
                                                momentum_phase: WheelEventPhase::NONE,
                                                acceleration_ratio_x: 1.0, acceleration_ratio_y: 1.0,
                                                ..Default::default()
                                            }));
                                        }
                                    }));
                                }
                            }
                        } else if line == "translate" {
                            // Chỉ trong bài thử: như chọn "Dịch trang sang tiếng Việt" trong menu chuột phải.
                            if let Some(b) = self.active_browser() {
                                self.translate_start(b.identifier(), None, 300, 200);
                            }
                        } else if let Some(rest) = line.strip_prefix("age ") {
                            // Chỉ trong bài thử: coi như tab đã để yên N phút, để thấy chấm nhiệt độ nguội dần.
                            let mut it = rest.split_whitespace();
                            if let (Some(Ok(t)), Some(Ok(m))) = (it.next().map(str::parse::<TabId>), it.next().map(str::parse::<u64>)) {
                                if let Some(tab) = self.session.tabs.get_mut(&t) {
                                    tab.last_active = now().saturating_sub(m * 60);
                                }
                                self.schedule_push();
                            }
                        } else if let Some(cmd) = protocol::parse(line) {
                            if cmd.password_vault_requires_main_frame() {
                                eprintln!("[deskway-cmd] password command (redacted)");
                            } else { eprintln!("[deskway-cmd] {line}"); }
                            self.handle(cmd);
                        } else {
                            eprintln!("[deskway-cmd] không hiểu: {line}");
                        }
                    }
                }
            }
        }
        post_ui_delayed(400, || defer(|sh| sh.test_cmds()));
    }

    /// Ghi trạng thái hiện tại ra state.json cho bài thử đọc.
    fn test_probe(&mut self, dir: &std::path::Path) {
        let x = protocol::Extra {
            downloads: serde_json::Value::Null,
            prompts: serde_json::Value::Null,
            peek: self.peek_view.as_ref().map(|(_, _, u)| u.clone()),
            panel: if self.settings.look == "calm" && self.cur_win != 0 { None } else { self.panel_open },
            split: (!self.split.is_empty()).then(|| self.split.clone()),
            split_mode: self.split_mode,
            split_fold: self.split_fold,
            split_div: self.visible_tabs().len() == 2,
            detached: self.detached.keys().copied().collect(),
            settings: &self.settings,
            maximized: self.window.as_ref().map(|w| w.is_maximized() != 0).unwrap_or(false),
            adblock_total: 0,
            site_allowed: true,
            site_host: String::new(),
            live_count: self.live.len(),
            cold_count: self.cold.len(),
            update: serde_json::Value::Null,
            default_browser: serde_json::Value::Null,
            zoom: self.zoom_now(),
        };
        let mut v = protocol::snapshot(&self.session, &x);
        v["mem_entries"] = serde_json::json!(self.mem.len());
        v["desk"] = serde_json::json!(self.desk);
        // Chỗ cột nút xem nhanh (toạ độ trong cửa sổ), để bài thử bấm chuột thật vào từng nút.
        v["file_cards"] = serde_json::json!(crate::guard::cards());
        v["dl"] = serde_json::to_value(&self.downloads).unwrap_or_default();
        v["peek_open"] = serde_json::json!(self.peek_view.is_some());
        if self.peek_view.is_some() {
            v["peek_title"] = serde_json::json!(self.peek_title);
        }
        if let Some(c) = self.peek_extra.first() {
            let b = c.bounds();
            v["peek_bar"] = serde_json::json!([b.x, b.y, b.width, b.height]);
        }
        v["thumb_pending"] = serde_json::json!(self.thumb_pending.len());
        v["test_notes"] = serde_json::json!(self.test_notes);
        // Tab nào đã có trình duyệt thật (-1: view có nhưng CEF chưa tạo trình duyệt).
        v["pip"] = serde_json::json!(self.pip.iter().collect::<Vec<_>>());
        v["video"] = serde_json::json!(self.video.iter().collect::<Vec<_>>());
        v["live_browser"] = serde_json::json!(self.live.iter().map(|(t, w)| (*t, w.browser().map(|b| b.identifier()).unwrap_or(-1))).collect::<Vec<_>>());
        v["pops"] = serde_json::json!(self.pops.iter().map(|p| {
            let b = p.ctrl.bounds();
            let screen = View::from(&p.view).bounds_in_screen();
            serde_json::json!({"name": p.name, "shown": p.shown, "visible": p.ctrl.is_visible() != 0,
                "rect": [b.x, b.y, b.width, b.height], "screen": [screen.x, screen.y, screen.width, screen.height]})
        }).collect::<Vec<_>>());
        if let Some(sidebar) = &self.sidebar {
            let b = View::from(sidebar).bounds_in_screen();
            v["sidebar_screen"] = serde_json::json!([b.x, b.y, b.width, b.height]);
        }
        v["top_inset"] = serde_json::json!(top_inset());
        if let Some(view) = self.session.active_tab().and_then(|t| self.live.get(&t)) {
            let b = View::from(view).bounds_in_screen();
            v["active_view"] = serde_json::json!([b.x, b.y, b.width, b.height]);
            let local = View::from(view).bounds();
            v["active_view_local"] = serde_json::json!([local.x, local.y, local.width, local.height]);
        }
        if let Some(ct) = &self.content {
            let b = ct.bounds();
            v["content_size"] = serde_json::json!([b.width, b.height]);
        }
        v["thumb_files"] = serde_json::json!(std::fs::read_dir(profile().join("thumbs")).map(|r| r.count()).unwrap_or(0));
        v["mem_total"] = serde_json::json!(self.mem.values().map(|(p, m)| (*p, *m)).collect::<HashMap<i32, u32>>().values().sum::<u32>());
        v["test"] = serde_json::json!({
            "live": self.live.keys().collect::<Vec<_>>(),
            "unlocked": self.unlocked.iter().collect::<Vec<_>>(),
            "thumbs": self.thumbs.keys().collect::<Vec<_>>(),
            "active_space": self.session.active_space,
            "space_profiles": self.session.spaces.iter().map(|s| (s.id, s.profile.clone(), s.locked)).collect::<Vec<_>>(),
            "windows": 1 + self.wins.len(),
            "bar_open": self.center_bar,
            "bar_rect": self.bar_halo.get().map(|(x, y, w, h)| vec![x, y, w, h]),
            "halo_stale": self.halo_stale(),
            "cur_win": self.cur_win,
            "win_spaces": self.wins.iter().map(|(id, c)| (*id, c.space)).collect::<Vec<_>>(),
            "view_win": self.view_win.iter().map(|(t, w)| (*t, *w)).collect::<Vec<_>>(),
            "pane": self.pane_probe(),
            "translation": self.translation_probe(),
            "app_mb": self.app_mb,
            "panel_open": self.panel_open,
            "panels_live": self.panels.keys().collect::<Vec<_>>(),
        });
        let _ = std::fs::write(dir.join("state.json"), serde_json::to_string_pretty(&v).unwrap_or_default());
        eprintln!("[deskway-cmd] probe");
    }

    fn snap_tick(&mut self) {
        self.snap_when_idle();
        self.purge_thumbs();
        self.thumbs.retain(|t, _| self.session.tabs.contains_key(t));
        post_ui_delayed(60_000, || defer(|sh| sh.snap_tick()));
    }

    /// Dọn ảnh trên đĩa của tab đã đóng và của mọi tab trong không gian riêng tư (riêng tư không để lại gì trên đĩa).
    fn purge_thumbs(&self) {
        if let Ok(rd) = std::fs::read_dir(profile().join("thumbs")) {
            for e in rd.flatten() {
                let drop = e.file_name().to_str().and_then(|n| n.strip_suffix(".b64")).and_then(|n| n.parse::<TabId>().ok())
                    .map(|t| !self.session.tabs.contains_key(&t) || self.session.profile_of(t) == "private").unwrap_or(false);
                if drop {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }

    /// Xem lại mọi thư mục sống (30 phút một lần).
    pub fn refresh_feeds(&mut self) {
        for (island, url) in self.session.feeds() {
            self.feed_fetch(Some(island), url);
        }
        post_ui_delayed(30 * 60 * 1000, || defer(|sh| sh.refresh_feeds()));
    }

    /// Người dùng đóng cửa sổ riêng: tab về cửa sổ chính; cửa sổ nhỏ thì đóng luôn tab.
    pub fn detached_closed(&mut self, tab: TabId) {
        let little = self.little.contains(&tab);
        self.reattach(tab);
        if little {
            self.close(tab);
        }
    }

    /// Đưa tab ở cửa sổ riêng về lại cửa sổ chính (khi đóng cửa sổ riêng, hoặc chọn trong menu).
    pub fn reattach(&mut self, tab: TabId) {
        self.little.remove(&tab);
        let Some((w, released)) = self.detached.remove(&tab) else { return };
        released.store(true, std::sync::atomic::Ordering::SeqCst);
        if let (Some(w), Some(view)) = (w, self.live.get(&tab).cloned()) {
            let mut v = View::from(&view);
            w.remove_child_view(Some(&mut v));
            if let Some(ct) = &self.content {
                v.set_visible(0);
                ct.add_child_view(Some(&mut v));
                crate::trace_input::note("gan trang vao khung");
                if let Some(l) = &self.content_layout {
                    l.set_flex_for_view(Some(&mut v), 1);
                }
            }
            self.view_win.insert(tab, self.cur_win);
            self.invalidate_native_panes(tab);
            w.close();
        }
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-detach] đưa tab {tab} về cửa sổ chính");
        }
        if self.session.tabs.contains_key(&tab) {
            self.session.activate(tab);
        }
        self.show_active();
    }

    /// Gọi sau mỗi lượt xếp của khung nội dung.
    pub fn regrid(&mut self) {
        let v = self.visible_tabs();
        self.place_panes(&v);
        if !self.temp_ctx {
            let others: Vec<u32> = self.wins.iter().map(|(id, _)| *id).collect();
            for w in others {
                self.with_win(w, |sh| {
                    let v = sh.visible_tabs();
                    sh.place_panes(&v);
                });
            }
        }
    }

    /// Đồng bộ lề của CEF với hình học của Deskway. Đừng đổi border nếu không đổi lề.
    fn sync_content_insets(&self, ct: &Panel) {
        let want = self.glass_insets().unwrap_or_else(|| content_insets(top_inset(), self.settings.sidebar_right, self.panel_reserve()));
        let old = ct.insets();
        if (old.top, old.left, old.bottom, old.right) != (want.top, want.left, want.bottom, want.right) {
            ct.set_insets(Some(&want));
        }
    }

    /// Cập nhật các lớp nổi theo bounds thật của các trang. Callback xếp bố cục không được
    /// đổi cây View hay tự đặt lại bounds của BrowserView: DirectManipulation dừng khi HWND đổi cỡ.
    fn place_panes(&mut self, visible: &[TabId]) {
        let Some(ct) = self.content.clone() else { return };
        let b = ct.bounds();
        if self.settings.look == "calm" { self.layout_panel(); }
        self.sync_content_insets(&ct);
        // Đổi kích cỡ cửa sổ/bảng ghim có thể làm tỉ lệ hai trang cần chặn lại ở MIN_PANE.
        // Chỉ lập lịch khi bộ tham số native thật sự đổi, không sửa layout ngay trong callback.
        self.schedule_native_panes(visible);
        if b.width <= 0 || b.height <= 0 || visible.is_empty() {
            self.pane_buttons_layout(&[]);
            return;
        }
        self.place_corners(visible);
        self.place_div(visible);
        self.pane_buttons_layout(visible);
        // Trang vừa chuyển chỗ (thanh địa chỉ trên trang, chia màn hình, đổi cỡ cửa sổ): khung dưới thanh lệnh theo.
        self.apply_halo();
        self.schedule_glass();
    }

    /// Tỉ lệ của cặp trang đang hiện (đổi chỗ hai trang thì tỉ lệ đi theo trang). Cặp khác: bằng nhau.
    fn ratio_of(&self, visible: &[TabId]) -> f32 {
        let (r, a, b) = self.split_ratio;
        match visible {
            [x, y] if (*x, *y) == (a, b) => r,
            [x, y] if (*x, *y) == (b, a) => 1.0 - r,
            _ => 0.5,
        }
    }

    /// Vách giữa hai trang: một cửa sổ con mảnh của thanh bên nằm đúng khe giữa, kéo để đổi tỉ lệ.
    fn place_div(&self, visible: &[TabId]) {
        let (Some(p), Some(w)) = (self.pops.iter().find(|p| p.name == "dw-div"), &self.window) else { return };
        let hide = !p.shown || visible.len() != 2 || self.desk || self.peek || self.center_bar || self.peek_view.is_some() || (self.panel_open.is_some() && self.panel_reserve() == 0) || w.is_fullscreen() != 0;
        if hide {
            if p.ctrl.is_visible() != 0 { p.ctrl.set_visible(0); }
            return;
        }
        let (Some(first), Some(second)) = (self.live.get(&visible[0]), self.live.get(&visible[1])) else {
            if p.ctrl.is_visible() != 0 { p.ctrl.set_visible(0); }
            return;
        };
        let (first, second) = (View::from(first), View::from(second));
        let (a, b) = (first.bounds_in_screen(), second.bounds_in_screen());
        let o = w.client_area_bounds_in_screen();
        let at = if self.split_mode == 1 {
            Rect { x: a.x - o.x, y: a.y + a.height - o.y, width: a.width, height: b.y - a.y - a.height }
        } else {
            Rect { x: a.x + a.width - o.x, y: a.y - o.y, width: b.x - a.x - a.width, height: a.height }
        };
        // CEF chưa xếp xong (hoặc view đang dời sang ô khác): không để vách đè lên trang.
        if at.width <= 0 || at.height <= 0 {
            if p.ctrl.is_visible() != 0 { p.ctrl.set_visible(0); }
            return;
        }
        let cur = p.ctrl.bounds();
        if (cur.x, cur.y, cur.width, cur.height) != (at.x, at.y, at.width, at.height) {
            p.ctrl.set_bounds(Some(&at));
        }
        if p.ctrl.is_visible() == 0 {
            p.ctrl.set_visible(1);
        }
    }

    /// Chia cột trên cửa sổ hẹp: thanh bên tạm còn cột biểu tượng để hai trang đủ rộng; rời màn hình chia thì trở lại.
    fn update_split_fold(&mut self, visible: &[TabId]) {
        if self.split.is_empty() {
            self.split_keep = false;
        }
        let Some(w) = &self.window else { return };
        let st = &self.settings;
        let want = st.split_fold
            && !self.split_keep
            && !st.compact
            && !st.sidebar_icons
            && pane_width(visible.len(), self.split_mode, w.size().width, st.sidebar_width.clamp(200, 420)).map(|p| p < NARROW_PANE).unwrap_or(false);
        if want != self.split_fold {
            self.split_fold = want;
            if !want && !st.compact && !st.sidebar_icons {
                // Hết thu trong lúc thanh bên đang bung ra đè lên trang: nó trở về chỗ thường, không còn là lớp nổi.
                self.peek = false;
            }
            self.apply_sidebar_width();
        }
    }

    /// Thanh bên chỉ còn cột biểu tượng: do người dùng chọn, hay tạm thời vì đang chia màn hình hẹp.
    fn icons_only(&self) -> bool {
        self.settings.sidebar_icons || self.split_fold
    }

    /// Góc trên trái của một view, tính theo toạ độ cửa sổ (như vị trí lớp nổi).
/// Không dùng convert_point_to_window: bản bọc Rust của CEF chép điểm ra bản sao và không ghi kết quả lại.
fn view_origin_in_window(w: &Window, v: &View) -> Point {
    let b = v.bounds_in_screen();
    let c = w.client_area_bounds_in_screen();
    Point { x: b.x - c.x, y: b.y - c.y }
}

/// Bo góc khung trang (Khánh: "để vuông góc trông hơi thô"). Mỗi trang đang hiện có bốn lớp nổi
    /// CORNER_R px ở bốn góc, vẽ phần ngoài cung tròn bằng đúng màu nền quanh trang (khử răng cưa, ảnh 1x và 2x).
    /// Ẩn khi toàn màn hình, khi mặt bàn mở và khi thanh bên nổi đè lên trang.
    /// Thêm hay gỡ lớp nổi góc bo chỉ ở một lượt riêng của vòng sự kiện, không bao giờ giữa lúc Chromium đang
    /// xếp bố cục (on_layout_changed): cả AddChildView lẫn RemoveChildView lúc đó đều làm Chromium dừng hẳn.
    fn schedule_corner_build(&mut self) {
        if self.corner_build_pending {
            return;
        }
        self.corner_build_pending = true;
        post_ui(|| {
            defer(|sh| {
                sh.corner_build_pending = false;
                for oc in sh.corners_dead.drain(..) {
                    oc.destroy();
                }
                sh.corner_build_now = true;
                let v = sh.visible_tabs();
                sh.place_corners(&v);
                sh.corner_build_now = false;
            })
        });
    }

    fn place_corners(&mut self, visible: &[TabId]) {
        let Some(w) = self.window.clone() else { return };
        let hide_all = self.temp_ctx || w.is_fullscreen() != 0 || self.desk || self.peek || self.center_bar || self.glass_flush();
        let calm = self.settings.look == "calm";
        let radius = if calm { CORNER_R_CALM } else { CORNER_R };
        let rgb = self.chrome_rgb;
        // Calm Workspace, đang chia màn hình: trang đang tập trung có viền nhấn 1 px. Đang mở xem nhanh hay bảng web
        // thì thôi; thẻ hay menu chạm vào đường viền cũng vậy (xem dưới), để viền không vẽ đè lên khung đó.
        let focused = if calm
            && visible.len() > 1
            && self.peek_view.is_none()
            && self.panel_open.is_none()
        {
            self.session.active_tab()
        } else {
            None
        };
        let ring_color = if is_dark(rgb) { 0xFF86A6F0u32 } else { 0xFF3A63C9u32 };
        let cards: Vec<Rect> = match focused {
            Some(_) => self.pops.iter().filter(|p| p.shown && p.name != "dw-top" && p.name != "dw-div").map(|p| p.ctrl.bounds()).collect(),
            None => vec![],
        };
        let mut want: Vec<(u8, u32, Rect)> = vec![];
        if !hide_all {
            for t in visible {
                let Some(view) = self.live.get(t) else { continue };
                let v = View::from(view);
                let b = v.bounds();
                if b.width < 4 * radius || b.height < 4 * radius {
                    continue;
                }
                let o = Self::view_origin_in_window(&w, &v);
                let (x0, y0, x1, y1) = (o.x, o.y, o.x + b.width - radius, o.y + b.height - radius);
                let ring = if focused == Some(*t) && !cards.iter().any(|c| crosses_frame(c, (o.x, o.y, b.width, b.height), radius)) { ring_color } else { 0 };
                for (k, x, y) in [(0u8, x0, y0), (1, x1, y0), (2, x0, y1), (3, x1, y1)] {
                    want.push((k, ring, Rect { x, y, width: radius, height: radius }));
                }
                if ring != 0 {
                    let (len_x, len_y) = (b.width - 2 * radius, b.height - 2 * radius);
                    want.push((4, ring, Rect { x: x0 + radius, y: y0, width: len_x, height: 1 }));
                    want.push((5, ring, Rect { x: x0 + radius, y: o.y + b.height - 1, width: len_x, height: 1 }));
                    want.push((6, ring, Rect { x: x0, y: y0 + radius, width: 1, height: len_y }));
                    want.push((7, ring, Rect { x: o.x + b.width - 1, y: y0 + radius, width: 1, height: len_y }));
                }
            }
        }
        if let Some((mut panel, _)) = self.calm_panel_geometry() {
            if let Some(ct) = &self.content {
                let o = Self::view_origin_in_window(&w, &View::from(ct));
                panel.x += o.x;
                panel.y += o.y;
                want.retain(|(_, _, r)| !overlaps(r, &panel));
            }
        }
        // Bỏ lớp nổi khác màu nền hay khác bán kính (đổi sáng tối, đổi theme) để tạo lại với ảnh đúng.
        // Hàm này có thể chạy giữa lúc Chromium đang xếp bố cục (on_layout_changed); gỡ lớp nổi lúc đó
        // làm Chromium dừng hẳn (CHECK trong View::DoRemoveChildView). Nên chỉ ẩn, gỡ ở lượt sau.
        if self.corners.iter().any(|c| c.rgb != rgb || c.radius != radius) {
            for Corner { oc, .. } in self.corners.drain(..) {
                if oc.is_visible() != 0 {
                    oc.set_visible(0);
                }
                self.corners_dead.push(oc);
            }
            self.schedule_corner_build();
        }
        let mut used = vec![false; self.corners.len()];
        for (k, ring, r) in want {
            let idx = match (0..self.corners.len()).find(|i| !used[*i] && self.corners[*i].kind == k && self.corners[*i].ring == ring) {
                Some(i) => i,
                None => {
                    if !self.corner_build_now {
                        self.schedule_corner_build();
                        continue;
                    }
                    let Some(btn) = label_button_create(Some(&mut handlers::CornerButton::new(k)), Some(&cs(""))) else { continue };
                    // Cạnh của viền (k từ 4): một nét màu dài sẵn, nút cắt bớt theo cỡ của nó, nên kéo vách chia hay đổi cỡ
                    // cửa sổ chỉ là đặt lại cỡ. Không dùng tấm màu trơn: nền đặt cho tấm nổi trên Windows không được vẽ ra.
                    let (png1, png2) = if k >= 4 {
                        (edge_png(ring, k < 6, 1), edge_png(ring, k < 6, 2))
                    } else {
                        (corner_png(rgb, k, radius as u32, ring, 1), corner_png(rgb, k, 2 * radius as u32, ring, 2))
                    };
                    if let Some(img) = image_create() {
                        img.add_png(1.0, Some(&png1));
                        img.add_png(2.0, Some(&png2));
                        let mut img = Some(img);
                        for st in [ButtonState::NORMAL, ButtonState::HOVERED, ButtonState::PRESSED, ButtonState::DISABLED] {
                            btn.set_image(st, img.as_mut());
                        }
                    }
                    btn.set_insets(Some(&Insets { top: 0, left: 0, bottom: 0, right: 0 }));
                    if k < 4 {
                        btn.set_minimum_size(Some(&Size { width: radius, height: radius }));
                        btn.set_maximum_size(Some(&Size { width: radius, height: radius }));
                    }
                    btn.set_ink_drop_enabled(0);
                    btn.set_focusable(0);
                    btn.set_background_color(0x00000000);
                    let mut bv = View::from(&btn);
                    let Some(oc) = w.add_overlay_view(Some(&mut bv), DockingMode::CUSTOM, 0) else { continue };
                    self.corners.push(Corner { kind: k, rgb, radius, ring, oc });
                    used.push(false);
                    self.corners.len() - 1
                }
            };
            used[idx] = true;
            let oc = &self.corners[idx].oc;
            let cur = oc.bounds();
            if (cur.x, cur.y, cur.width, cur.height) != (r.x, r.y, r.width, r.height) {
                oc.set_bounds(Some(&r));
            }
            if oc.is_visible() == 0 {
                oc.set_visible(1);
            }
        }
        for (i, Corner { oc, .. }) in self.corners.iter().enumerate() {
            if !used[i] && oc.is_visible() != 0 {
                oc.set_visible(0);
            }
        }
        if let Ok(dir) = std::env::var("DESKWAY_SELFTEST") {
            let list: Vec<String> = self
                .corners
                .iter()
                .map(|c| {
                    let (k, b) = (c.kind, c.oc.bounds());
                    format!("{k}:{},{} {}x{} hien={}{}", b.x, b.y, b.width, b.height, c.oc.is_visible(), if c.ring != 0 { " vien" } else { "" })
                })
                .collect();
            let _ = std::fs::write(
                std::path::Path::new(&dir).join("corners.txt"),
                format!("an_het={hide_all} tab_hien={} lop={} mau={:06x} | {}", visible.len(), self.corners.len(), rgb, list.join(" ; ")),
            );
        }
    }

    pub fn on_bounds(&mut self) {
        if !self.drag_regions.is_empty() {
            let id = self.sidebar.as_ref().and_then(|v| v.browser()).map(|b| b.identifier()).unwrap_or(-1);
            let r = self.drag_regions.clone();
            self.set_drag_regions(id, r);
        }
        // Khung nội dung vừa đổi cỡ: đặt lại các trang sau khi bố cục hộp xếp xong.
        post_ui_delayed(30, || defer(|sh| sh.regrid()));
        let v = self.visible_tabs();
        self.update_split_fold(&v);
        self.layout_sidebar();
        self.layout_peek();
        self.layout_panel();
        if let Some(w) = self.window.as_ref().filter(|_| self.cur_win == 0) {
            let max = w.is_maximized() != 0;
            self.settings.window_maximized = max;
            if !max && w.is_minimized() == 0 && w.is_fullscreen() == 0 {
                let b = w.bounds();
                self.settings.window = Some((b.x, b.y, b.width, b.height));
            }
        }
        self.schedule_push();
    }

    pub fn set_drag_regions(&mut self, browser: i32, regions: Vec<DraggableRegion>) {
        let sidebar = self.sidebar.as_ref().and_then(|v| v.browser()).map(|b| b.identifier()).unwrap_or(-1);
        if browser != sidebar {
            // Thanh địa chỉ trên trang của cửa sổ này: nhớ vùng kéo của nó rồi dựng lại vùng kéo cả cửa sổ.
            if let Some(p) = self.pops.iter_mut().find(|p| p.view.browser().map(|b| b.identifier()) == Some(browser)) {
                p.regions = regions;
                let r = self.drag_regions.clone();
                self.set_drag_regions(sidebar, r);
                return;
            }
            // Thanh bên (hay cửa sổ con của nó) của cửa sổ khác.
            let other = self.win_of_sidebar(browser).or_else(|| {
                self.wins.iter().find(|(_, c)| c.pops.iter().any(|p| p.view.browser().map(|b| b.identifier()) == Some(browser))).map(|(id, _)| *id)
            });
            if let Some(w) = other {
                if w != self.cur_win {
                    self.with_win(w, move |sh| sh.set_drag_regions(browser, regions));
                }
            }
            return;
        }
        self.drag_regions = regions.clone();
        if let Some(w) = &self.window {
            // Vùng kéo tính theo toạ độ thanh bên; thanh bên ở bên phải thì dời sang.
            let dx = if self.settings.sidebar_right { w.size().width - handlers::sidebar_width() } else { 0 };
            let mut regions: Vec<DraggableRegion> = regions
                .into_iter()
                .map(|mut r| { r.bounds.x += dx; r })
                .collect();
            // Như Zen: kéo cửa sổ được từ dải hở phía trên trang; có thanh địa chỉ trên trang thì dùng
            // các chỗ trống của thanh đó.
            let slot = handlers::slot_width();
            let ww = w.size().width;
            if let Some(top) = self.pops.iter().find(|p| p.name == "dw-top" && p.shown && !self.desk) {
                let b = top.ctrl.bounds();
                // Chỉ các chỗ trống của thanh trên (thanh bên đo và gửi qua top_drag) là vùng kéo cửa sổ. Không
                // dùng vùng kéo Chromium báo cho cửa sổ con: nút và ô địa chỉ bị tính là vùng kéo, bấm không ăn.
                regions.extend(self.top_drag.iter().map(|r| DraggableRegion {
                    bounds: Rect { x: r.0 + b.x, y: b.y, width: r.1, height: b.height },
                    draggable: 1,
                }));
            } else if ww > slot {
                let x = if self.settings.sidebar_right { 0 } else { slot };
                regions.push(DraggableRegion { bounds: Rect { x, y: 0, width: ww - slot, height: CARD_GAP }, draggable: 1 });
            }
            w.set_draggable_regions(Some(&regions));
        }
    }

    pub fn relaunch(&mut self, url: String) {
        if !url.is_empty() {
            let u = to_url(&url, &self.settings);
            // Không gian chọn sẵn cho liên kết từ ứng dụng khác (như Zen).
            let sp = self.settings.external_space;
            if sp != 0 && sp != self.session.active_space && self.session.space(sp).is_some() && !self.settings.little_window {
                self.handle(Command::SpaceSwitch { space: sp });
            }
            if self.settings.little_window {
                // Little Zen: mở trong cửa sổ nhỏ, cửa sổ chính để yên.
                let id = self.session.open_tab(&u, None, false);
                if sp != 0 && self.session.space(sp).is_some() {
                    self.session.move_tab(id, sp, crate::model::Target::List { index: 0 });
                }
                self.detach_as(id, true);
                self.schedule_push();
                return;
            }
            self.session.open_tab(&u, None, true);
            self.show_active();
        }
        if let Some(w) = &self.window {
            if w.is_minimized() != 0 {
                w.restore();
            }
            w.show();
            // Cửa sổ nằm ngoài mọi màn hình (đổi màn hình, đổi độ phân giải): đưa về giữa màn hình chính.
            let b = w.bounds();
            let on_screen = display_get_matching_bounds(Some(&b), 0)
                .map(|d| { let a = d.work_area(); b.x < a.x + a.width - 40 && b.x + b.width > a.x + 40 && b.y < a.y + a.height - 40 && b.y + 10 > a.y - 10 })
                .unwrap_or(false);
            if !on_screen {
                w.center_window(Some(&Size { width: b.width.min(1400), height: b.height.min(900) }));
            }
            w.activate();
            w.bring_to_top();
        } else {
            // Mở lại khi cửa sổ đã đóng mà tiến trình chưa thoát: thoát ngay rồi tự mở lại, có cửa sổ mới.
            eprintln!("[deskway-quit] mở lại khi không còn cửa sổ: thoát rồi mở lại");
            crate::RESTART_AFTER_EXIT.store(true, std::sync::atomic::Ordering::SeqCst);
            self.quit_now = true;
            self.quit_armed = false;
            self.quit_watchdog();
        }
    }

    // ---------------- Tab sống / ngủ ----------------

    fn browser_settings(&self) -> BrowserSettings {
        BrowserSettings { background_color: 0xFFFFFFFF, ..Default::default() }
    }

    fn wake(&mut self, tab: TabId) {
        if self.live.contains_key(&tab) {
            return;
        }
        let Some(t) = self.session.tabs.get_mut(&tab) else { return };
        let was_asleep = t.sleeping && !t.url.is_empty();
        t.sleeping = false;
        t.loading = true;
        let internal = internal_page(&t.url);
        if was_asleep && internal.is_none() {
            self.woke.insert(tab);
        }
        let is_settings = internal.is_some();
        if let Some((_, title)) = &internal {
            t.loading = false;
            t.title = (*title).into();
        }
        let url = if let Some((u, _)) = internal { u } else if t.url.is_empty() { newtab_url() } else { t.url.clone() };
        let settings = self.browser_settings();
        let mut delegate = TabViewDelegate::new(tab);
        let prof = if is_settings { String::new() } else { self.session.profile_of(tab) };
        let mut ctx = if is_settings { None } else { self.context_for(&prof) };
        if ctx.is_some() && !self.ctx_ready.contains(&prof) {
            // Hồ sơ chưa sẵn sàng: chờ, tạo trang khi CEF báo xong (ctx_initialized).
            let w = self.cur_win;
            let list = self.ctx_wait.entry(prof).or_default();
            if !list.iter().any(|(t, _)| *t == tab) {
                list.push((tab, w));
            }
            return;
        }
        let client = if is_settings { &mut self.ui_client } else { &mut self.tab_client };
        let Some(view) = browser_view_create(
            Some(client),
            Some(&cs(&url)),
            Some(&settings),
            None,
            ctx.as_mut(),
            Some(&mut delegate),
        ) else {
            // CEF không tạo được trang: đừng để tab quay mãi; cho ngủ để bấm lại là thử lại.
            if let Some(t) = self.session.tabs.get_mut(&tab) {
                t.loading = false;
                t.sleeping = true;
            }
            if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                eprintln!("[deskway-space] không tạo được trang cho tab {tab}");
            }
            self.schedule_push();
            return;
        };
        view.set_prefer_accelerators(1);
        if self.session.tabs.get(&tab).map(|t| t.muted).unwrap_or(false) {
            // Áp lại tắt tiếng khi trình duyệt sẵn sàng.
            let id = tab;
            post_ui_delayed(500, move || defer(move |sh| {
                if let Some(h) = sh.browser(id).and_then(|b| b.host()) { h.set_audio_muted(1); }
            }));
        }
        if let Some(ct) = &self.content {
            let mut v = View::from(&view);
            v.set_visible(0);
            ct.add_child_view(Some(&mut v));
            crate::trace_input::note("gan trang vao khung");
            if let Some(l) = &self.content_layout {
                l.set_flex_for_view(Some(&mut v), 1);
            }
        }
        self.view_win.insert(tab, self.cur_win);
        self.live.insert(tab, view);
        self.invalidate_native_panes(tab);
    }

    /// Ngữ cảnh cookie cho một hồ sơ không gian. "" là hồ sơ chính (None: dùng mặc định).
    fn context_for(&mut self, profile: &str) -> Option<RequestContext> {
        if profile.is_empty() {
            return None;
        }
        if let Some(c) = self.contexts.get(profile) {
            return Some(c.clone());
        }
        self.ctx_ready.remove(profile);
        let cache = if profile == "private" {
            String::new()
        } else {
            let safe: String = profile.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
            crate::settings::profile_dir().join("User Data").join(format!("Space-{safe}")).to_string_lossy().to_string()
        };
        let settings = RequestContextSettings {
            cache_path: cs(&cache),
            persist_session_cookies: (profile != "private") as i32,
            accept_language_list: cs(if crate::i18n::english() { "en-US,en" } else { "vi-VN,vi,en-US,en" }),
            ..Default::default()
        };
        let mut ready = CtxReady::new(profile.to_string());
        let c = request_context_create_context(Some(&settings), Some(&mut ready))?;
        self.contexts.insert(profile.to_string(), c.clone());
        self.drop_leftover_once(profile);
        Some(c)
    }

    /// CEF báo hồ sơ đã sẵn sàng: tạo trang cho các tab đang chờ hồ sơ này.
    fn ctx_initialized(&mut self, profile: String) {
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-space] hồ sơ '{profile}' sẵn sàng, {} tab chờ", self.ctx_wait.get(&profile).map(|l| l.len()).unwrap_or(0));
        }
        self.ctx_ready.insert(profile.clone());
        if self.peek_pending.as_ref().is_some_and(|(source, _)| source.profile == profile) {
            if let Some((source, url)) = self.peek_pending.take() {
                if self.peek_source_visible(&source) {
                    self.open_peek_from(source.browser, url);
                }
            }
        }
        let waiting = self.ctx_wait.remove(&profile).unwrap_or_default();
        for (tab, win) in waiting {
            if !self.session.tabs.contains_key(&tab) || self.live.contains_key(&tab) {
                continue;
            }
            let win = if win == self.cur_win || self.wins.iter().any(|(id, _)| *id == win) { win } else { self.cur_win };
            self.with_win(win, |sh| {
                sh.wake(tab);
                sh.show_active();
            });
        }
        self.schedule_push();
    }

    /// Cho tab ngủ: đóng tiến trình, giữ lại địa chỉ và tiêu đề.
    /// Thứ tự an toàn của CEF: ẩn view, đóng trình duyệt, đợi on_before_close rồi mới gỡ view.
    fn put_to_sleep(&mut self, tab: TabId) {
        self.woke.remove(&tab);
        if self.detached.contains_key(&tab) {
            self.reattach(tab);
        }
        self.video.remove(&tab);
        let Some(view) = self.live.remove(&tab) else { return };
        let owner = self.view_win.get(&tab).copied().unwrap_or(self.cur_win);
        view.set_visible(0);
        let browser = view.browser();
        // Nhớ số RAM tab đang giữ (chia đều nếu chung tiến trình), để dải RAM nói được đã đỡ bao nhiêu.
        let held = browser.as_ref().and_then(|b| self.mem.get(&b.identifier())).map(|(pid, mb)| mb / self.mem.values().filter(|(p, _)| p == pid).count().max(1) as u32);
        if let (Some(mb), Some(t)) = (held, self.session.tabs.get_mut(&tab)) {
            t.slept_mb = mb;
        }
        match browser.as_ref().and_then(|b| b.host()) {
            Some(_) => {
                let id = browser.as_ref().map(|b| b.identifier()).unwrap_or(-1);
                self.clear_browser_cards(id);
                self.clear_permission_prompts(id, true);
                self.by_browser.remove(&id);
                self.cef_loading.remove(&tab);
                self.media.remove(&id);
                self.cold.remove(&tab);
                self.hidden_since.remove(&tab);
                unparent(&view);
                drop(browser);
                // Dỡ view trong một cửa sổ ẩn: CEF huỷ trình duyệt và tiến trình của nó.
                crate::handlers::bury(view);
            }
            None => {
                // Trình duyệt chưa kịp tạo: gỡ view luôn.
                unparent(&view);
            }
        }
        if let Some(t) = self.session.tabs.get_mut(&tab) {
            t.sleeping = true;
            t.loading = false;
        }
        self.with_win(owner, |sh| {
            if sh.split.contains(&tab) {
                sh.split.retain(|t| *t != tab);
                if sh.split.len() < 2 { sh.split.clear(); }
                let visible = sh.visible_tabs();
                sh.schedule_native_panes(&visible);
            }
        });
    }

    fn visible_tabs(&self) -> Vec<TabId> {
        let Some(active) = self.session.active_tab() else { return vec![] };
        if self.detached.contains_key(&active) {
            return vec![];
        }
        if self.split.contains(&active) {
            self.split.clone()
        } else {
            vec![active]
        }
    }

    // Chỉ cập nhật các trang đã có renderer, không tạo thêm tab hay view.
    fn refresh_page_config(&self) {
        for v in self.live.values() {
            if let Some(f) = v.browser().and_then(|b| b.main_frame()) {
                crate::handlers::send_page_config(&f);
            }
        }
    }

    // Cử chỉ từ đúng browser của ô đang hiện; không điều hướng cửa sổ/tab khác.
    // Không gọi lệnh Back của vỏ (lệnh đó có thể đóng tab nếu không có lịch sử).
    pub fn on_history_swipe(&mut self, id: i32, url: String, back: bool) {
        // Chẩn đoán chỉ ghi mã lý do, không ghi mã tab/địa chỉ/nội dung.
        let note = |reason: &str| crate::trace_input::note(&format!("swipe native {reason}"));
        if !self.settings.history_swipe { note("disabled"); return; }
        if self.temp_ctx || self.desk || self.center_bar || self.peek_view.is_some() { note("ui-blocked"); return; }
        if !(url.starts_with("http://") || url.starts_with("https://")) { note("scheme"); return; }
        let Some(tab) = self.tab_of(id) else { note("not-tab"); return; };
        if !self.card_front().contains(&tab) || self.detached.contains_key(&tab)
            || !self.live.get(&tab).is_some_and(|v| v.is_visible() != 0) { note("not-visible"); return; }
        let Some(b) = self.browser(tab).filter(|b| b.identifier() == id && b.is_valid() != 0) else { note("browser"); return; };
        if !b.main_frame().is_some_and(|f| crate::tasks::s(&f.url()) == url) { note("stale"); return; }
        let now = std::time::Instant::now();
        // Khóa ngắn để quán tính ở cuối một vuốt không điều hướng lần nữa.
        if self.last_history_swipe.is_some_and(|t| now.duration_since(t).as_millis() < 650) { note("cooldown"); return; }
        if back && b.can_go_back() != 0 {
            self.last_history_swipe = Some(now);
            note("back");
            b.go_back();
        } else if !back && b.can_go_forward() != 0 {
            self.last_history_swipe = Some(now);
            note("forward");
            b.go_forward();
        } else { note("no-history"); }
    }

    /// Hiện đúng tab đang mở, đánh thức nếu nó đang ngủ.
    pub fn on_scroll(&mut self, browser_id: i32, url: String, y: i32) {
        let Some(tab) = self.tab_of(browser_id) else { return };
        if y > 0 {
            self.scroll_mem.insert(tab, (url, y));
        } else {
            self.scroll_mem.remove(&tab);
        }
    }

    /// Tab ngủ vừa dậy, trang dựng xong: cuộn lại chỗ cũ nếu vẫn đúng địa chỉ đó. Thử vài nhịp vì trang còn dài thêm
    /// khi ảnh tải; người dùng đã tự cuộn, bấm chuột hay bấm phím thì thôi.
    fn restore_scroll(&mut self, tab: TabId) {
        let Some((url, y)) = self.scroll_mem.get(&tab).cloned() else { return };
        let now_url = self.session.tabs.get(&tab).map(|t| t.url.clone()).unwrap_or_default();
        if url != now_url || y <= 0 {
            return;
        }
        let Some(b) = self.browser(tab) else { return };
        let js = format!(
            "(()=>{{if(window.__dwSy)return;window.__dwSy=1;let u=false;const st=()=>{{u=true}};for(const k of ['wheel','keydown','pointerdown','touchstart'])addEventListener(k,st,{{once:true,passive:true,capture:true}});const go=()=>{{if(!u&&Math.abs(scrollY-{y})>2)scrollTo(0,{y})}};go();for(const t of [200,600,1200,2500])setTimeout(go,t);addEventListener('load',go,{{once:true}});}})();"
        );
        if let Some(f) = b.main_frame() {
            f.execute_java_script(Some(&cs(&js)), Some(&cs("deskway://scroll")), 0);
        }
    }

    /// Trang lỗi khi tab ngủ vừa dậy: không cuộn lại theo ảnh/trạng thái của trang cũ.
    pub fn wake_failed(&mut self, browser_id: i32) {
        if let Some(tab) = self.tab_of(browser_id) {
            self.woke.remove(&tab);
        }
    }

    fn show_active(&mut self) {
        if crate::trace_input::on() {
            crate::trace_input::note(&format!("hien tab {:?}", self.session.active_tab()));
            // Chẩn đoán cuộn: ghi cây cửa sổ con sau khi đổi tab (đợi bố cục xong).
            crate::tasks::post_ui_delayed(400, || defer(|sh| sh.trace_tree("doi tab")));
        }
        if !self.temp_ctx {
            let changed = self.peek_source.as_ref().is_some_and(|source| {
                !self.peek_source_visible(source) || self.prev_visible != self.visible_tabs()
            }) || self.peek_pending.as_ref().is_some_and(|(source, _)| !self.peek_source_visible(source));
            if changed { self.close_peek(); }
        }
        // Không gian vừa chọn đang hiện ở cửa sổ khác: hai cửa sổ đổi không gian cho nhau.
        let now_space = self.session.active_space;
        let prev_space = self.last_space;
        self.last_space = now_space;
        if now_space != prev_space && prev_space != 0 && self.session.space(prev_space).is_some() {
            if let Some(other) = self.wins.iter().find(|(_, c)| c.space == now_space).map(|(id, _)| *id) {
                if let Some((_, c)) = self.wins.iter_mut().find(|(id, _)| *id == other) {
                    c.space = prev_space;
                    c.split.clear();
                }
                self.with_win(other, |sh| sh.show_active());
            }
        }
        let visible = self.visible_tabs();
        if self.keys_capture {
            // Rời trang cài đặt khi đang bắt phím: trả phím tắt lại.
            let on_settings = self.session.active_tab().and_then(|t| self.session.tabs.get(&t)).map(|t| t.url.starts_with("deskway://settings")).unwrap_or(false);
            if !on_settings {
                self.handle(Command::KeysCapture { on: false });
            }
        }
        // Video nổi tự động: rời tab đang phát video thì video nổi lên; quay lại thì thu về.
        const LEAVE: &str = "(()=>{if(document.pictureInPictureElement)document.exitPictureInPicture().catch(()=>{});})()";
        if self.settings.auto_pip {
            const ENTER: &str = "(()=>{if(document.pictureInPictureElement)return;const v=[...document.querySelectorAll('video')].find(v=>!v.paused&&!v.ended&&v.readyState>2&&v.videoWidth>0&&!v.disablePictureInPicture);if(v)v.requestPictureInPicture().catch(()=>{});})()";
            let left: Vec<TabId> = self.prev_visible.iter().copied().filter(|t| !visible.contains(t) && self.video.contains(t) && !self.session.tabs.get(t).map(|x| x.loading).unwrap_or(true)).collect();
            for t in left {
                if let Some(b) = self.live.contains_key(&t).then(|| self.browser(t)).flatten() {
                    crate::cold::eval_gesture(&b, ENTER);
                    self.auto_pipped.insert(t);
                }
            }
            for t in &visible {
                if self.pip.contains(t) {
                    if let Some(b) = self.browser(*t) {
                        crate::cold::eval_gesture(&b, LEAVE);
                    }
                }
            }
        } else {
            // Tắt "video nổi" khi video đang nổi do Deskway mở: về tab thì vẫn thu về như lúc bật. Video người dùng tự
            // cho nổi thì để yên.
            for t in &visible {
                if self.auto_pipped.contains(t) && self.pip.contains(t) {
                    if let Some(b) = self.browser(*t) {
                        crate::cold::eval_gesture(&b, LEAVE);
                    }
                }
            }
        }
        for t in &visible {
            self.auto_pipped.remove(t);
        }
        self.auto_pipped.retain(|t| self.session.tabs.contains_key(t));
        self.prev_visible = visible.clone();
        // Tab hiện ở cửa sổ này mà view đang nằm ở cửa sổ khác (chuyển không gian, chuyển tab): dời view sang.
        for t in &visible {
            let w = self.view_win.get(t).copied();
            if let (Some(w), Some(view)) = (w, self.live.get(t).cloned()) {
                if w != self.cur_win && !self.detached.contains_key(t) {
                    if let Some(ct) = &self.content {
                        unparent(&view);
                        let mut v = View::from(&view);
                        ct.add_child_view(Some(&mut v));
                        crate::trace_input::note("gan trang vao khung");
                        if let Some(l) = &self.content_layout {
                            l.set_flex_for_view(Some(&mut v), 1);
                        }
                    }
                    self.view_win.insert(*t, self.cur_win);
                    self.invalidate_native_panes(*t);
                }
            }
        }
        for t in &visible {
            self.wake(*t);
            self.hidden_since.remove(t);
            if self.cold.remove(t) {
                if let Some(b) = self.browser(*t) {
                    crate::cold::thaw(&b);
                }
            }
        }
        // Hiện BrowserView thật ngay; ảnh thu nhỏ chỉ dùng cho mặt bàn/xem trước tab ghim.
        // Không phủ ảnh cũ lên trang đang tải: ảnh 480 px bị mờ và nút phủ nuốt cú bấm đầu tiên.
        let now = std::time::Instant::now();
        let others = self.others_visible();
        for id in self.live.keys() {
            if !visible.contains(id) && !others.contains(id) && !self.detached.contains_key(id) {
                self.hidden_since.entry(*id).or_insert(now);
            }
        }
        for (id, view) in &self.live {
            if self.detached.contains_key(id) || self.view_win.get(id).copied().unwrap_or(self.cur_win) != self.cur_win {
                continue;
            }
            let on = visible.contains(id) as i32;
            if view.is_visible() != on {
                view.set_visible(on);
            }
        }
        self.update_split_fold(&visible);
        self.layout_split(&visible);
        if let Some(active) = self.session.active_tab() {
            if let Some(v) = self.live.get(&active) {
                v.request_focus();
            }
            if let Some(w) = &self.window {
                let title = self.session.tabs.get(&active).map(|t| t.title.clone()).unwrap_or_default();
                w.set_title(Some(&cs(&format!("{title} – Deskway"))));
            }
        }
        self.enforce_cap();
        self.schedule_push();
        self.schedule_save();
    }

    /// Tab lạnh: tab ẩn đủ lâu thì xả bộ nhớ đệm, đóng băng rồi đẩy bộ nhớ vào vùng nén.
    pub fn cool_idle(&mut self) {
        let secs = self.settings.cold_seconds;
        // Tự kiểm tra tự điều khiển lúc nào tab lạnh, để số đo "6 tab mở" không bị lẫn.
        if secs == 0 || std::env::var("DESKWAY_SELFTEST").is_ok() {
            return;
        }
        let visible = self.visible_all();
        let due: Vec<TabId> = self
            .hidden_since
            .iter()
            .filter(|(t, since)| since.elapsed().as_secs() >= secs as u64 && !visible.contains(t) && !self.cold.contains(t))
            .map(|(t, _)| *t)
            .collect();
        for t in due {
            let audible = self.session.tabs.get(&t).map(|x| x.audible || x.keep_awake).unwrap_or(true) || self.pip.contains(&t);
            if !audible && self.live.contains_key(&t) {
                self.make_cold(t);
            }
        }
    }

    fn make_cold(&mut self, tab: TabId) {
        let Some(b) = self.browser(tab) else { return };
        let live = self.live_conn.contains(&b.identifier());
        crate::cold::freeze(&b, live);
        self.cold.insert(tab);
        // Đợi Chromium dọn xong rồi mới đẩy bộ nhớ ra, kẻo đẩy cả phần sắp bị xoá.
        let id = b.identifier();
        if std::env::var("DESKWAY_COLD_NOTRIM").map(|v| !v.is_empty()).unwrap_or(false) {
            return;
        }
        post_ui_delayed(1500, move || defer(move |sh| {
            let Some(t) = sh.tab_of(id) else { return };
            if sh.cold.contains(&t) {
                if let Some(b) = sh.browser(t) {
                    crate::cold::trim(&b);
                }
            }
        }));
    }

    /// Thử tự cập nhật thật (CI): ghi kết quả lần kiểm tra của phiên bản này, rồi
    /// có bản mới thì khởi động lại để cài như người dùng bấm nút, không có thì thoát.
    fn update_selftest_step(&mut self) {
        let Ok(dir) = std::env::var("DESKWAY_UPDATE_SELFTEST") else { return };
        let file = PathBuf::from(dir).join(format!("check-{}.json", crate::update::VERSION));
        let _ = std::fs::write(&file, self.update_state.to_string());
        eprintln!("[deskway-update] {}", self.update_state);
        if self.update_state["status"] == "ready" {
            self.handle(Command::UpdateRestart);
        } else {
            self.save_now();
            if let Some(w) = self.window.clone() {
                w.close();
            }
        }
    }

    /// Kiểm tra và tải bản mới ở luồng nền.
    /// `manual`: người dùng tự bấm Kiểm tra, cho thử lại cả bản đã lỗi trên máy này.
    pub fn check_update(&mut self, manual: bool) {
        if self.update_busy {
            return;
        }
        let install = crate::update::install_dir();
        let feed = crate::update::feed_for(&self.settings.update_url, &self.settings.update_channel);
        if let Some(r) = crate::update::pending_for(&install, &feed) {
            self.update_state = serde_json::json!({ "version": crate::update::VERSION, "status": "ready", "new": r.version, "notes": r.notes });
            self.schedule_push();
            self.update_selftest_step();
            return;
        }
        self.update_busy = true;
        self.update_state["status"] = "checking".into();
        self.schedule_push();
        std::thread::spawn(move || {
            // Lỗi bất ngờ trong luồng tải không được làm kẹt trạng thái "đang kiểm tra" mãi mãi.
            let r = std::panic::catch_unwind(|| crate::update::check_and_download(&feed, manual))
                .unwrap_or_else(|_| Err(tr("lỗi bất ngờ khi tải bản mới").into()));
            post_ui(move || defer(move |sh| {
                sh.update_busy = false;
                let v = crate::update::VERSION;
                sh.update_state = match r {
                    Ok(crate::update::Check::Disabled(why)) => serde_json::json!({ "version": v, "status": "off", "message": why }),
                    Ok(crate::update::Check::Ahead(s)) => serde_json::json!({ "version": v, "status": "ahead", "new": s }),
                    Ok(crate::update::Check::Held(s)) => serde_json::json!({ "version": v, "status": "held", "new": s }),
                    Ok(crate::update::Check::UpToDate) => serde_json::json!({ "version": v, "status": "latest" }),
                    Ok(crate::update::Check::Ready(r)) => serde_json::json!({ "version": v, "status": "ready", "new": r.version, "notes": r.notes, "mb": r.bytes / 1_048_576 }),
                    Err(e) => serde_json::json!({ "version": v, "status": "error", "message": e }),
                };
                sh.schedule_push();
                sh.update_selftest_step();
            }));
        });
    }

    /// Tự kiểm tra: trang lạnh chạy lại sau bao lâu, và có giữ nguyên trạng thái không.
    pub fn on_resume_probe(&mut self, browser: i32, text: String) {
        let Some((id, at)) = self.resume_probe else { return };
        if id != browser {
            return;
        }
        self.resume_probe = None;
        if let Ok(dir) = std::env::var("DESKWAY_SELFTEST") {
            let v = serde_json::json!({ "resume_ms": at.elapsed().as_millis() as u64, "state_kept": text.contains("dw-mark-42"), "probe": text });
            let _ = std::fs::write(PathBuf::from(dir).join("resume.json"), v.to_string());
        }
    }

    /// Giữ số tab thức trong giới hạn: cho tab lâu không dùng nhất ngủ ngay.
    fn enforce_cap(&mut self) {
        let mut visible = self.visible_all();
        visible.extend(self.detached.keys().copied());
        let over = self.session.over_cap(self.settings.max_awake as usize, &visible);
        let mut changed = false;
        for t in over {
            if self.live.contains_key(&t) {
                self.put_to_sleep(t);
                changed = true;
            }
        }
        if changed {
            self.schedule_push();
        }
    }

    /// Hỏi RAM của mọi tab đang chạy; trả lời về qua on_mem.
    pub fn poll_mem(&mut self) {
        if !self.settings.tab_temps {
            return;
        }
        let live: Vec<(TabId, Browser)> = self.live.keys().filter_map(|t| self.browser(*t).map(|b| (*t, b))).collect();
        let ids: std::collections::HashSet<i32> = live.iter().map(|(_, b)| b.identifier()).collect();
        let before = self.mem.len();
        self.mem.retain(|bid, _| ids.contains(bid));
        if self.mem.len() != before {
            self.mem_flush_soon();
        }
        for (_, b) in &live {
            crate::cold::ask_mem(b);
        }
    }

    pub fn on_mem(&mut self, browser: i32, pid: i32, mb: u32) {
        if self.mem.get(&browser) != Some(&(pid, mb)) {
            self.mem.insert(browser, (pid, mb));
            self.mem_flush_soon();
        }
    }

    fn mem_flush_soon(&mut self) {
        if self.mem_flush {
            return;
        }
        self.mem_flush = true;
        post_ui_delayed(400, || defer(|sh| sh.push_mem()));
    }

    /// Gửi số RAM sang thanh bên: từng tab (chia đều nếu nhiều tab chung một tiến trình) và tổng theo tiến trình.
    pub fn push_mem(&mut self) {
        self.mem_flush = false;
        let mut per_pid: HashMap<i32, (u32, u32)> = HashMap::new();
        for (pid, mb) in self.mem.values() {
            let e = per_pid.entry(*pid).or_insert((*mb, 0));
            e.0 = *mb;
            e.1 += 1;
        }
        let mut tabs = serde_json::Map::new();
        for (bid, (pid, _)) in &self.mem {
            let Some(t) = self.tab_of(*bid) else { continue };
            let (mb, n) = per_pid[pid];
            tabs.insert(t.to_string(), serde_json::json!({"mb": mb / n.max(1), "shared": n > 1}));
        }
        let total: u32 = per_pid.values().map(|(mb, _)| *mb).sum();
        // "total" chỉ cộng tiến trình của các trang; "app" là cả Deskway (giao diện, GPU, mạng...),
        // gần với số Task Manager hiện. Đọc ít nhất 30 giây một lần cho nhẹ.
        if self.app_mb_at.map(|t| t.elapsed().as_secs() >= 30).unwrap_or(true) {
            self.app_mb = crate::instance::app_private_mb();
            self.app_mb_at = Some(std::time::Instant::now());
        }
        let app = self.app_mb;
        let js = format!("window.__dw&&__dw.mem&&__dw.mem({})", serde_json::json!({"tabs": tabs, "total": total, "app": app}));
        self.ui_call(&js);
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-mem] tổng {total} MB, {} tab, cả Deskway {app} MB", tabs.len());
        }
    }

    pub fn sleep_idle(&mut self) {
        if self.settings.archive_hours > 0 {
            let mut visible = self.visible_all();
            visible.extend(self.detached.keys().copied());
            let gone = self.session.archive_idle(self.settings.archive_hours as u64 * 3600, &visible, now());
            for t in &gone {
                if self.live.contains_key(t) {
                    self.put_to_sleep(*t);
                }
            }
            if !gone.is_empty() {
                self.after_change();
            }
        }
        self.enforce_cap();
        if self.settings.sleep_minutes == 0 {
            return;
        }
        let mut visible = self.visible_all();
        visible.extend(self.detached.keys().copied());
        let idle = self.settings.sleep_minutes as u64 * 60;
        let cands = self.session.sleep_candidates(idle, &visible, now());
        let mut changed = false;
        for t in cands {
            // Tab đang phát nhạc, video thì để thức, như Chrome. Tab PDF chỉ cho lạnh (đóng băng, giữ trang đang
            // đọc và chữ đang điền trong biểu mẫu), không cho ngủ hẳn: ngủ là tải lại từ trang 1.
            if self.session.tabs.get(&t).map(|x| x.audible || is_pdf_url(&x.url)).unwrap_or(false) {
                continue;
            }
            if self.live.contains_key(&t) {
                self.put_to_sleep(t);
                changed = true;
            }
        }
        if changed {
            self.schedule_push();
        }
    }

    fn tab_of(&self, browser_id: i32) -> Option<TabId> {
        self.by_browser.get(&browser_id).copied()
    }

    fn browser(&self, tab: TabId) -> Option<Browser> {
        self.live.get(&tab).and_then(|v| v.browser())
    }

    fn active_browser(&self) -> Option<Browser> {
        self.session.active_tab().and_then(|t| self.browser(t))
    }

    /// Đang kéo tab từ thanh bên: theo con trỏ, hiện khung xem trước vùng trang sẽ chiếm.
    pub fn drag_tick(&mut self) {
        let Some(esc) = self.tab_drag.as_ref().map(|(_, e, _)| *e) else { return };
        post_ui_delayed(30, || defer(|sh| sh.drag_tick()));
        let esc = esc || esc_down();
        let zone = if esc { None } else { self.drag_zone() };
        if let Some(d) = self.tab_drag.as_mut() {
            if crate::trace_input::on() && d.2.as_ref().map(|z| z.0) != zone.as_ref().map(|z| z.0) {
                // Chỉ toạ độ và cỡ khung, không địa chỉ hay nội dung trang.
                let p = cursor_dip().map(|p| (p.x, p.y));
                let cb = self.content.as_ref().map(|c| { let b = View::from(c).bounds_in_screen(); (b.x, b.y, b.width, b.height) });
                let sb = self.sidebar.as_ref().map(|s| { let v = View::from(s); let b = v.bounds_in_screen(); (b.x, b.y, b.width, b.height, v.is_drawn()) });
                crate::trace_input::note(&format!("keo tab vung={:?} esc={esc} tro={p:?} trang={cb:?} thanh_ben={sb:?} desk={} peek={} temp={}",
                    zone.as_ref().map(|z| z.0), self.desk, self.peek, self.temp_ctx));
            }
            d.1 = esc;
            d.2 = zone.clone();
        }
        self.show_drop_preview(zone.map(|(_, r)| r));
    }

    /// Vùng thả: cạnh gần con trỏ nhất của khung trang (trái, phải: cột; trên, dưới: hàng) và nửa khung trang đó,
    /// toạ độ cửa sổ. None khi con trỏ không ở trên trang, hoặc đang xem mặt bàn hay xem nhanh.
    fn drag_zone(&self) -> Option<(u8, Rect)> {
        if self.desk || self.peek || self.temp_ctx {
            return None;
        }
        let p = cursor_dip()?;
        let w = self.window.clone()?;
        let ct = self.content.clone()?;
        let mut cb = View::from(&ct).bounds_in_screen();
        if let Some((panel, reserve)) = self.calm_panel_geometry() {
            if p.x >= cb.x + panel.x && p.x < cb.x + panel.x + panel.width
                && p.y >= cb.y + panel.y && p.y < cb.y + panel.y + panel.height { return None; }
            if self.settings.sidebar_right { cb.x += reserve; }
            cb.width -= reserve;
        }
        if p.x < cb.x || p.y < cb.y || p.x >= cb.x + cb.width || p.y >= cb.y + cb.height || cb.width < 80 || cb.height < 80 {
            return None;
        }
        // Thanh bên nổi (thu gọn) đè lên trang: con trỏ trên thanh bên thì không phải thả vào trang.
        if let Some(sb) = self.sidebar.as_ref() {
            let sr = View::from(sb).bounds_in_screen();
            if View::from(sb).is_drawn() != 0 && p.x >= sr.x && p.x < sr.x + sr.width && p.y >= sr.y && p.y < sr.y + sr.height {
                return None;
            }
        }
        let c = w.client_area_bounds_in_screen();
        let (x, y) = (p.x - cb.x, p.y - cb.y);
        let d = [x, cb.width - x, y, cb.height - y];
        let edge = (0..4u8).min_by_key(|i| d[*i as usize]).unwrap_or(1);
        let (ox, oy, ww, hh) = (cb.x - c.x, cb.y - c.y, cb.width, cb.height);
        const M: i32 = 8;
        // Thanh địa chỉ nằm trên trang: khung xem trước bắt đầu từ mép trên của trang, không phủ lên thanh đó (cả hai theme).
        let top = top_inset().max(M);
        let r = match edge {
            0 => Rect { x: ox + M, y: oy + top, width: ww / 2 - M, height: hh - top - M },
            1 => Rect { x: ox + ww / 2, y: oy + top, width: ww - ww / 2 - M, height: hh - top - M },
            2 => Rect { x: ox + M, y: oy + top, width: ww - 2 * M, height: hh / 2 - top },
            _ => Rect { x: ox + M, y: oy + hh / 2, width: ww - 2 * M, height: hh - hh / 2 - M },
        };
        Some((edge, r))
    }

    fn show_drop_preview(&mut self, r: Option<Rect>) {
        let Some(r) = r else {
            if let Some((oc, _, _)) = &self.drag_preview {
                if oc.is_visible() != 0 {
                    oc.set_visible(0);
                }
            }
            return;
        };
        let Some(w) = self.window.clone() else { return };
        let fresh = !matches!(&self.drag_preview, Some((_, pw, ph)) if *pw == r.width && *ph == r.height);
        if fresh {
            if let Some((oc, _, _)) = self.drag_preview.take() {
                oc.destroy();
            }
            let Some(btn) = label_button_create(Some(&mut handlers::CornerButton::new(9)), Some(&cs(""))) else { return };
            // Nhãn chỉ đúng khi thả ra hai trang; đang chia sẵn thì thả là thêm một ô.
            let png = drop_preview_png(r.width.max(1) as u32, r.height.max(1) as u32, self.settings.look == "calm", self.split.is_empty());
            if let Some(img) = image_create() {
                img.add_png(1.0, Some(&png));
                let mut img = Some(img);
                for st in [ButtonState::NORMAL, ButtonState::HOVERED, ButtonState::PRESSED, ButtonState::DISABLED] {
                    btn.set_image(st, img.as_mut());
                }
            }
            btn.set_insets(Some(&Insets { top: 0, left: 0, bottom: 0, right: 0 }));
            btn.set_minimum_size(Some(&Size { width: r.width, height: r.height }));
            btn.set_maximum_size(Some(&Size { width: r.width, height: r.height }));
            btn.set_ink_drop_enabled(0);
            btn.set_focusable(0);
            btn.set_background_color(0x00000000);
            let mut bv = View::from(&btn);
            let Some(oc) = w.add_overlay_view(Some(&mut bv), DockingMode::CUSTOM, 0) else { return };
            self.drag_preview = Some((oc, r.width, r.height));
        }
        if let Some((oc, _, _)) = &self.drag_preview {
            oc.set_bounds(Some(&r));
            if oc.is_visible() == 0 {
                oc.set_visible(1);
            }
        }
    }

    /// Thả tab vào cạnh của trang: chia màn hình (cột hay hàng), hoặc thêm một ô nếu đang chia (tối đa 4).
    fn drop_tab_split(&mut self, tab: TabId, edge: u8) {
        if !self.session.tabs.contains_key(&tab) {
            return;
        }
        let Some(active) = self.session.active_tab() else { return };
        let front = edge == 0 || edge == 2;
        if !self.split.is_empty() && self.split.contains(&active) {
            self.split.retain(|t| *t != tab);
            if self.split.len() >= 4 {
                self.ui_call(&format!("__dw.toast&&__dw.toast({})", serde_json::to_string(tr("Chia màn hình tối đa 4 trang")).unwrap_or_default()));
                return;
            }
            if front { self.split.insert(0, tab) } else { self.split.push(tab) }
            self.split_mode = if self.split.len() >= 3 { 2 } else if edge < 2 { 0 } else { 1 };
        } else {
            if active == tab {
                return;
            }
            self.split = if front { vec![tab, active] } else { vec![active, tab] };
            self.split_mode = if edge < 2 { 0 } else { 1 };
        }
        self.session.activate(tab);
        self.show_active();
        self.schedule_push();
        self.schedule_save();
    }

    /// Trang nhận phóng to: khung xem nhanh nếu đang mở, không thì tab đang chọn (ô đang chọn khi chia màn hình).
    fn zoom_target(&self) -> Option<Browser> {
        self.peek_view.as_ref().and_then(|(v, _, _)| v.browser()).or_else(|| self.active_browser())
    }

    /// Phần trăm phóng to của trang nhận phóng to; None với trang nội bộ của Deskway (deskway://, trang lỗi).
    fn zoom_now(&self) -> Option<u32> {
        let b = self.zoom_target()?;
        let url = b.main_frame().map(|f| crate::tasks::s(&f.url())).unwrap_or_default();
        // Trang PDF: trình xem PDF có ô phóng to riêng, không hiện thêm chip để khỏi có hai con số.
        if !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file:")) || is_ui_page(&url, &ui_url()) || is_pdf_url(&url) {
            return None;
        }
        Some(zoom_pct(b.host()?.zoom_level()))
    }

    /// Thấy mức phóng to đổi mà không qua Deskway (Ctrl+lăn chuột, chụm ngón, đổi tab): báo thanh bên.
    pub fn zoom_tick(&mut self) {
        post_ui_delayed(1000, || defer(|sh| sh.zoom_tick()));
        let z = self.zoom_now();
        if z != self.last_zoom {
            let flash = matches!((self.last_zoom, z), (Some(a), Some(b)) if a != b) && self.zoom_tab == self.session.active_tab();
            self.last_zoom = z;
            self.schedule_push();
            if let (true, Some(z)) = (flash, z) {
                self.ui_call(&format!("__dw.zoomFlash&&__dw.zoomFlash({z})"));
            }
        }
        self.zoom_tab = self.session.active_tab();
    }

    // ---------------- Sự kiện từ trình duyệt ----------------

    pub fn on_browser_created(&mut self, tab: TabId, browser_id: i32) {
        self.by_browser.insert(browser_id, tab);
    }

    fn clear_browser_cards(&mut self, browser: i32) {
        self.pending_login.remove_browser(browser);
        self.login_later.remove_browser(browser);
        self.pending_gen.remove_browser(browser);
        self.pending_fill.remove_browser(browser);
        if self.gen_pass.as_ref().is_some_and(|(b, _, _)| *b == browser) { self.gen_pass = None; }
    }

    pub fn on_browser_closed(&mut self, browser_id: i32) {
        self.clear_browser_cards(browser_id);
        self.clear_permission_prompts(browser_id, false);
        self.translation_browser_gone(browser_id);
        if let Some(tab) = self.by_browser.remove(&browser_id) {
            self.cef_loading.remove(&tab);
        }
        if let Some(view) = self.closing.remove(&browser_id) {
            unparent(&view);
        }
        if self.peek_source.as_ref().is_some_and(|source| source.browser == browser_id)
            || self.peek_pending.as_ref().is_some_and(|(source, _)| source.browser == browser_id) {
            self.close_peek();
        }
    }

    pub fn on_url(&mut self, browser_id: i32, url: String) {
        let Some(tab) = self.tab_of(browser_id) else { return };
        // Trang cảnh báo: thanh địa chỉ, phiên lưu giữ địa chỉ trang bị chặn, không phải file của Deskway.
        let blocked = crate::safety::original_of(&url);
        let before = self.session.tabs.get(&tab).is_some_and(|t| glass::paints_wall(&t.url));
        if let Some(t) = self.session.tabs.get_mut(&tab) {
            if blocked.is_some() {
                t.favicon.clear();
            }
            let url = blocked.unwrap_or(url);
            // Không lưu địa chỉ file của trang tab mới.
            t.url = if url == newtab_url() { String::new() } else { url };
            t.pending_url.clear();
        }
        let after = self.session.tabs.get(&tab).is_some_and(|t| glass::paints_wall(&t.url));
        self.glass_on_url(tab, before, after);
        self.schedule_push();
        self.schedule_save();
    }

    pub fn on_title(&mut self, browser_id: i32, title: String) {
        if std::env::var_os("DESKWAY_SELFTEST").is_some()
            && self.peek_view.as_ref().and_then(|(v, _, _)| v.browser()).is_some_and(|b| b.identifier() == browser_id) {
            self.peek_title = title;
            return;
        }
        let Some(tab) = self.tab_of(browser_id) else { return };
        let mut visit = None;
        if let Some(t) = self.session.tabs.get_mut(&tab) {
            t.title = title.clone();
            visit = Some(t.url.clone());
        }
        if let Some(url) = visit {
            if self.session.profile_of(tab) != "private" && crate::safety::block(&url).is_none() {
                self.session.record_visit(&url, &title);
            }
        }
        if self.session.active_tab() == Some(tab) {
            if let Some(w) = &self.window {
                w.set_title(Some(&cs(&format!("{title} – Deskway"))));
            }
        }
        self.schedule_push();
    }

    pub fn on_favicon(&mut self, browser_id: i32, icon: String) {
        let Some(tab) = self.tab_of(browser_id) else { return };
        if let Some(t) = self.session.tabs.get_mut(&tab) {
            t.favicon = icon;
        }
        self.schedule_push();
    }

    /// Chụp ảnh nhỏ cho tab ghim đang hiện (sau khi tải xong, rồi mỗi phút một lần).
    pub fn snap_pinned(&mut self) {
        let Some(tab) = self.session.active_tab() else { return };
        if !self.session.is_pinned(tab) {
            return;
        }
        self.snap_active();
    }

    /// Chụp ảnh nhỏ của tab đang xem (mọi tab, không chỉ tab ghim): dùng cho mặt bàn và xem trước tab ghim.
    /// Ảnh JPEG nhỏ, lưu cả xuống đĩa để tab đang ngủ vẫn có ảnh trên mặt bàn sau khi mở lại Deskway.
    pub fn snap_active(&mut self) {
        let Some(tab) = self.session.active_tab() else { return };
        if self.cold.contains(&tab) || self.detached.contains_key(&tab) {
            return;
        }
        if self.session.tabs.get(&tab).map(|t| t.url.is_empty() || t.url.starts_with("deskway://")).unwrap_or(true) {
            return;
        }
        let Some(view) = self.live.get(&tab).cloned() else { return };
        let b = view.bounds();
        if b.width < 50 || b.height < 50 {
            return;
        }
        if let Some(t0) = self.thumb_pending.get(&tab) {
            if t0.elapsed().as_secs() < 10 {
                return;
            }
            // Lần chụp trước không bao giờ xong: bảo đảm trang không kẹt ở cỡ lạ rồi chụp lại.
            self.heal_scale(tab);
        }
        self.thumb_pending.insert(tab, std::time::Instant::now());
        if let Some(br) = self.browser(tab) {
            // Chỉ lấy phần đầu trang, tỉ lệ khoảng 16:10, cho khung xem trước gọn.
            let h = (b.width as f64 * 0.62).min(b.height as f64);
            crate::cold::thumb(&br, tab, b.width as f64, h);
        }
    }

    /// Trang tab mới xin chuyển sang một tab đang có: chuyển, rồi đóng tab mới (nếu nó vẫn trống).
    pub fn newtab_go(&mut self, browser: i32, tab: TabId) {
        if !self.session.tabs.contains_key(&tab) {
            return;
        }
        let from = self.tab_of(browser);
        self.handle(Command::Activate { tab });
        if let Some(f) = from.filter(|f| *f != tab) {
            if self.session.tabs.get(&f).map(|t| t.url.is_empty()).unwrap_or(false) {
                self.close(f);
            }
        }
    }

    /// Hẹn chụp ảnh tab đang xem sau 3 giây nếu người dùng vẫn ở tab đó, trang đã tải xong và không phát
    /// âm thanh, video. Không chụp đúng lúc đổi tab hay lúc trang đang tải (đó là lúc dễ giật nhất).
    fn snap_when_idle(&mut self) {
        self.snap_gen += 1;
        let gen = self.snap_gen;
        let tab = self.session.active_tab();
        post_ui_delayed(3000, move || {
            defer(move |sh| {
                if sh.snap_gen != gen || sh.session.active_tab() != tab || sh.desk {
                    return;
                }
                let Some(t) = tab.and_then(|t| sh.session.tabs.get(&t)) else { return };
                if t.loading || t.audible {
                    return;
                }
                // Trang không đổi địa chỉ và ảnh còn mới (dưới 10 phút): không chụp lại.
                if let Some((u, at)) = sh.thumb_meta.get(&t.id) {
                    if *u == t.url && at.elapsed().as_secs() < 600 {
                        return;
                    }
                }
                sh.snap_active();
            })
        });
    }

    /// Gửi dữ liệu ô ghim, tab gần đây cho trang tab mới vừa tải xong (không dựa vào localStorage:
    /// không gian có hồ sơ riêng thì trang tab mới không đọc được localStorage của thanh bên).
    fn push_newtab(&self, browser_id: i32) {
        if self.nt_json.is_empty() {
            return;
        }
        let Some(tab) = self.tab_of(browser_id) else { return };
        let Some(t) = self.session.tabs.get(&tab) else { return };
        if !(t.url.is_empty() || t.url.contains("newtab.html")) {
            return;
        }
        if let Some(f) = self.browser(tab).and_then(|b| b.main_frame()) {
            if crate::tasks::s(&f.url()).contains("newtab.html") {
                f.execute_java_script(Some(&cs(&format!("window.__dwNt&&__dwNt({})", self.nt_json))), Some(&cs("deskway://newtab")), 0);
            }
        }
    }

    /// Chữ gõ ở ô tìm của trang tab mới: mở như gõ ở thanh lệnh, ngay trong tab đó.
    pub fn newtab_query(&mut self, browser: i32, text: String) {
        let Some(tab) = self.tab_of(browser) else { return };
        if text.trim().is_empty() {
            return;
        }
        if self.session.active_tab() != Some(tab) {
            self.session.activate(tab);
            self.show_active();
        }
        self.handle(Command::Go { text, new_tab: false });
    }

    /// Dữ liệu màn quản lý không gian cho thanh bên.
    fn push_overview(&mut self) {
        let mut mb: HashMap<TabId, u32> = HashMap::new();
        for (bid, (_, m)) in &self.mem {
            if let Some(t) = self.tab_of(*bid) {
                mb.insert(t, *m);
            }
        }
        let others: Vec<SpaceId> = self.wins.iter().map(|(_, c)| c.space).collect();
        let v = protocol::overview(&self.session, &mb, &others);
        self.ui_call(&format!("__dw.overview && __dw.overview({v})"));
    }

    /// Đưa trang về đúng cỡ khung (xem cold::heal_scale).
    fn heal_scale(&mut self, tab: TabId) {
        let (Some(br), Some(v)) = (self.browser(tab), self.live.get(&tab)) else { return };
        let b = v.bounds();
        crate::cold::heal_scale(&br, b.width, b.height);
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-thumb] chữa cỡ trang tab {tab}");
        }
    }

    pub fn thumb_failed(&mut self, tab: TabId) {
        self.thumb_pending.remove(&tab);
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-thumb] chụp tab {tab} không được");
        }
    }

    pub fn on_thumb(&mut self, tab: TabId, data: String) {
        self.thumb_pending.remove(&tab);
        if let Some(u) = self.session.tabs.get(&tab).map(|t| t.url.clone()) {
            self.thumb_meta.insert(tab, (u, std::time::Instant::now()));
        }
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-thumb] chụp tab {tab}: {} byte", data.len());
        }
        if self.session.tabs.contains_key(&tab) && data.len() < 400_000 {
            // Tab riêng tư: ảnh chỉ nằm trong bộ nhớ, không bao giờ ghi xuống đĩa (xét lại lúc ảnh về, vì tab có thể
            // vừa chuyển sang không gian riêng tư khi đang chụp).
            let private = self.session.profile_of(tab) == "private";
            let file = profile().join("thumbs").join(format!("{tab}.b64"));
            if private {
                let _ = std::fs::remove_file(&file);
                if self.desk {
                    self.ui_call(&format!("window.__dw&&__dw.deskThumb&&__dw.deskThumb({tab},{})", serde_json::to_string(&data).unwrap_or_default()));
                }
                self.thumbs.insert(tab, data);
                return;
            }
            let _ = std::fs::create_dir_all(profile().join("thumbs"));
            let _ = std::fs::write(&file, &data);
            if self.desk {
                self.ui_call(&format!("window.__dw&&__dw.deskThumb&&__dw.deskThumb({tab},{})", serde_json::to_string(&data).unwrap_or_default()));
            }
            // Trong bộ nhớ chỉ giữ ảnh của tab ghim (xem trước khi rê chuột); ảnh khác đọc từ đĩa khi cần.
            if self.session.is_pinned(tab) {
                self.thumbs.insert(tab, data);
            } else {
                self.thumbs.remove(&tab);
            }
        }
    }

    /// Trang bắt đầu mở một địa chỉ mới ở khung chính: hiện "đang tải" lại.
    pub fn on_main_load_start(&mut self, browser_id: i32) {
        self.clear_permission_prompts(browser_id, true);
        self.pending_gen.remove_browser(browser_id);
        self.pending_fill.remove_browser(browser_id);
        self.translation_browser_gone(browser_id);
        let Some(tab) = self.tab_of(browser_id) else { return };
        self.halo_done.borrow_mut().remove(&tab);
        self.loaded_ui.remove(&tab);
        *self.nav_gen.entry(tab).or_insert(0) += 1;
        if let Some(t) = self.session.tabs.get_mut(&tab) {
            t.loading = true;
        }
        self.schedule_push();
    }

    /// Khung chính đã tải xong (sự kiện load): dừng vòng quay dù trang còn tải phụ.
    pub fn on_main_loaded(&mut self, browser_id: i32) {
        if let Some(tab) = self.tab_of(browser_id) {
            if self.woke.remove(&tab) {
                self.restore_scroll(tab);
            }
            self.mark_loaded(tab);
        }
    }

    /// Nội dung chính đã dựng (DOMContentLoaded): chờ thêm 5 giây cho ảnh chính, rồi coi như đã tải xong,
    /// trừ khi trang đã sang địa chỉ khác trong lúc đó.
    pub fn on_main_dcl(&mut self, browser_id: i32) {
        let Some(tab) = self.tab_of(browser_id) else { return };
        if self.woke.remove(&tab) {
            self.restore_scroll(tab);
        }
        // Trang mới dựng xong: khung dưới thanh lệnh (nếu đang mở) đã mất theo trang cũ, vẽ lại.
        self.halo_done.borrow_mut().remove(&tab);
        self.apply_halo();
        let g = self.nav_gen.get(&tab).copied().unwrap_or(0);
        post_ui_delayed(5000, move || defer(move |sh| {
            if sh.nav_gen.get(&tab).copied().unwrap_or(0) == g {
                sh.mark_loaded(tab);
            }
        }));
    }

    fn mark_loaded(&mut self, tab: TabId) {
        if !self.loaded_ui.insert(tab) {
            return;
        }
        if let Some(t) = self.session.tabs.get_mut(&tab) {
            if t.loading {
                t.loading = false;
                self.schedule_push();
            }
        }
    }

    pub fn on_loading(&mut self, browser_id: i32, loading: bool, back: bool, fwd: bool) {
        let Some(tab) = self.tab_of(browser_id) else { return };
        // Chromium chuyển từ "xong" sang "đang tải": một lượt tải mới bắt đầu, kể cả khi máy chủ chưa trả lời
        // (trang cũ còn hiện). Hiện vòng quay ngay, không chờ tới lúc trang mới bắt đầu dựng.
        if loading {
            if self.cef_loading.insert(tab) {
                self.loaded_ui.remove(&tab);
            }
        } else {
            self.cef_loading.remove(&tab);
        }
        // Khung chính đã xong: Chromium còn báo "đang tải" vì tài nguyên phụ thì không hiện vòng quay nữa.
        let loading = loading && !self.loaded_ui.contains(&tab);
        if !loading && self.session.active_tab() == Some(tab) {
            self.snap_when_idle();
        }
        if !loading {
            self.push_newtab(browser_id);
            self.glass_forget(browser_id);
        }
        if let Some(t) = self.session.tabs.get_mut(&tab) {
            t.loading = loading;
            if !loading {
                // Tải xong, bị dừng hay thành tệp tải về: không còn địa chỉ đang chờ.
                t.pending_url.clear();
            }
            t.can_back = back;
            t.can_forward = fwd;
        }
        self.schedule_push();
    }

    pub fn on_crashed(&mut self, browser_id: i32) {
        self.translation_browser_gone(browser_id);
        // Tiến trình của tab bị sập: cho tab ngủ, bấm vào sẽ tải lại.
        if let Some(tab) = self.tab_of(browser_id) {
            self.put_to_sleep(tab);
            self.show_active();
        }
    }

    pub fn refresh_blocked(&mut self) {
        let ids: Vec<(i32, TabId)> = self.by_browser.iter().map(|(b, t)| (*b, *t)).collect();
        for (b, t) in ids {
            if let Some(tab) = self.session.tabs.get_mut(&t) {
                tab.blocked = handlers::blocked_for(b);
            }
        }
        self.schedule_push();
    }

    /// Mở liên kết từ một trang (Ctrl+bấm, target=_blank...). Tab mới vào đảo của tab mở nó.
    /// Lệnh trong menu chuột phải trên trang.
    pub fn on_page_menu(&mut self, browser: i32, cmd: i32, t: crate::handlers::MenuTarget) {
        use crate::handlers::menu_id::*;
        let tab = self.tab_of(browser);
        let copy = |sh: &Self, text: &str| sh.ui_call(&format!("__dw.copy({})", serde_json::to_string(text).unwrap_or_default()));
        match cmd {
            OPEN_TAB => self.open_from(browser, t.link, false),
            OPEN_BG => self.open_from(browser, t.link, true),
            OPEN_SPLIT => {
                if self.peek_view.as_ref().and_then(|(v, _, _)| v.browser())
                    .is_some_and(|b| b.identifier() == browser) && !self.peek_promotion_allowed() { return; }
                let id = self.session.open_tab(&t.link, None, false);
                self.wake(id);
                self.handle(Command::Split { tab: id });
            }
            PEEK => self.open_peek_from(browser, t.link),
            COPY_LINK => copy(self, &t.link),
            SAVE_LINK | SAVE_IMAGE => {
                let url = if cmd == SAVE_LINK { t.link } else { t.src };
                if let Some(h) = self.browser_by_id(browser).and_then(|b| b.host()) {
                    h.start_download(Some(&cs(&url)));
                }
            }
            OPEN_IMAGE => self.open_from(browser, t.src, false),
            COPY_IMAGE_URL => copy(self, &t.src),
            PIP => {
                let js = format!(
                    "(()=>{{let e=document.elementFromPoint({},{});while(e&&e.tagName!=='VIDEO')e=e.parentElement;e=e||document.querySelector('video');if(e)e.requestPictureInPicture().catch(()=>{{}});}})()",
                    t.x, t.y
                );
                if let Some(f) = self.browser_by_id(browser).and_then(|b| b.main_frame()) {
                    f.execute_java_script(Some(&cs(&js)), Some(&cs("deskway://menu")), 0);
                }
            }
            SEARCH => {
                let u = self.settings.search_url(t.selection.trim());
                self.open_from(browser, u, false);
            }
            SEARCH_GLANCE => {
                let u = self.settings.search_url(t.selection.trim());
                self.open_peek_from(browser, u);
            }
            TRANSLATE_TEXT => self.translate_start(browser, Some(t.selection), t.x, t.y),
            OPEN_TEXT_URL => {
                let u = to_url(t.selection.trim(), &self.settings);
                self.open_from(browser, u, false);
            }
            COPY_PAGE_URL => copy(self, &t.page),
            READER => {
                if let Some(f) = self.browser_by_id(browser).and_then(|b| b.main_frame()) {
                    f.execute_java_script(Some(&cs(include_str!("../assets/reader.js"))), Some(&cs("deskway://reader")), 0);
                }
            }
            SCREENSHOT => self.start_screenshot(browser, &t.page),
            TRANSLATE_PAGE => self.translate_start(browser, None, t.x, t.y),
            ZAP => {
                if let Some(tab) = tab {
                    self.handle(Command::Zap { tab });
                }
            }
            ADBLOCK => {
                let on = crate::blocker::is_allowed_site(&host_of(&t.page));
                self.handle(Command::SiteAdblock { on });
            }
            VIEW_SOURCE => self.open_from(browser, format!("view-source:{}", t.page), false),
            PIN => {
                if let Some(tab) = tab {
                    let on = !self.session.is_pinned(tab);
                    self.handle(Command::Pin { tab, on });
                }
            }
            SPLIT_PAGE => {
                if let Some(tab) = tab {
                    self.handle(Command::Split { tab });
                }
            }
            BOOKMARK => {
                if let Some(tab) = tab {
                    self.handle(Command::BookmarkToggle { tab: Some(tab) });
                }
            }
            INSPECT => {
                if let Some(h) = self.browser_by_id(browser).and_then(|b| b.host()) {
                    let info = WindowInfo::default();
                    let settings = BrowserSettings::default();
                    let at = Point { x: t.x, y: t.y };
                    h.show_dev_tools(Some(&info), None, Some(&settings), Some(&at));
                }
            }
            _ => {}
        }
    }

    fn browser_by_id(&self, id: i32) -> Option<Browser> {
        self.tab_of(id).and_then(|t| self.browser(t))
    }

    /// Cho handler điều hướng biết trình duyệt nào là tab ghim và đang ở trang nào (xem handlers::set_pinned_sites).
    fn update_pinned_sites(&self) {
        let mut m = HashMap::new();
        if self.settings.pinned_glance {
            for (id, t) in &self.session.tabs {
                if !self.session.is_pinned(*id) || !t.url.starts_with("http") { continue; }
                if let Some(b) = self.browser(*id) {
                    m.insert(b.identifier(), site_of(&crate::model::host_of(&t.url)));
                }
            }
        }
        handlers::set_pinned_sites(m);
    }

    pub fn open_from(&mut self, opener_browser: i32, url: String, background: bool) {
        if url.is_empty() {
            return;
        }
        if self.peek_view.as_ref().and_then(|(v, _, _)| v.browser())
            .is_some_and(|b| b.identifier() == opener_browser) && !self.peek_promotion_allowed() { return; }
        if handlers::is_web_store(&url) {
            handlers::open_chrome_window(&url);
            return;
        }
        let opener = self.tab_of(opener_browser);
        // Như Zen: liên kết từ tab ghim ra trang khác mở bằng Glance, tab ghim giữ nguyên chỗ.
        if !background && self.settings.pinned_glance && url.starts_with("http") {
            if let Some(o) = opener.filter(|o| self.session.is_pinned(*o)) {
                let from = self.session.tabs.get(&o).map(|t| crate::model::host_of(&t.url)).unwrap_or_default();
                if site_of(&from) != site_of(&crate::model::host_of(&url)) {
                    self.open_peek_from(opener_browser, url);
                    return;
                }
            }
        }
        let id = self.session.open_tab(&url, opener, !background);
        if background {
            // Tab nền vẫn tải ngay để khi bấm vào là xem được, như Chrome.
            self.wake(id);
        }
        self.show_active();
    }

    // ---------------- Tải xuống ----------------

    /// Đóng khung xem nhanh nếu trình duyệt này là khung đó.
    pub fn close_peek_of(&mut self, browser: i32) -> bool {
        let is = self.peek_view.as_ref().and_then(|(v, _, _)| v.browser()).is_some_and(|b| b.identifier() == browser);
        if is {
            self.close_peek();
        }
        is
    }

    /// "Không cảnh báo trang này nữa" trên trang cảnh báo.
    pub fn safe_site(&mut self, site: String) {
        if !self.settings.safe_sites.contains(&site) {
            self.settings.safe_sites.push(site);
            crate::set_settings_global(self.settings.clone());
            apply_safety(&self.settings);
            self.schedule_save();
        }
    }

    /// Chỉ gọi sau khi người dùng chọn thư mục native hoặc nhấn về mặc định.
    pub fn set_download_directory(&mut self, path: Option<PathBuf>) {
        handlers::remember_download_directory(path.as_deref());
        self.settings.download_dir = path;
        crate::set_settings_global(self.settings.clone());
        self.settings.save(&profile());
        self.schedule_push();
    }

    pub fn on_download(&mut self, mut d: Download, cb: Option<DownloadItemCallback>) {
        crate::guard::mark(&mut d);
        if let Some(cb) = cb {
            self.download_cbs.insert(d.id, cb);
        }
        let done = d.state != "running" && d.state != "paused" && d.state != "held";
        if done {
            self.download_cbs.remove(&d.id);
        }
        // Huỷ hộp Save As hoặc chọn "Bỏ" khi chưa có đường dẫn thật: không để lại dòng treo.
        if d.state == "canceled" && d.path.is_empty() {
            self.downloads.retain(|x| x.id != d.id);
            return self.schedule_push();
        }
        match self.downloads.iter_mut().find(|x| x.id == d.id) {
            Some(x) => *x = d,
            None => self.downloads.insert(0, d),
        }
        self.downloads.truncate(30);
        self.schedule_push();
    }

    fn reveal(path: &str, select: bool) {
        #[cfg(windows)]
        {
            let _ = if select {
                // Không dùng arg(): Rust bọc cả "/select,đường dẫn có dấu cách" trong ngoặc kép, Explorer không hiểu
                // và mở thư mục Tài liệu. Chỉ bọc phần đường dẫn, như Explorer cần.
                use std::os::windows::process::CommandExt;
                let Some(a) = explorer_select_arg(path) else { return };
                std::process::Command::new("explorer").raw_arg(a).spawn()
            } else {
                std::process::Command::new("explorer").arg(path).spawn()
            };
        }
        #[cfg(not(windows))]
        {
            let target = if select {
                std::path::Path::new(path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
            } else {
                path.to_string()
            };
            let _ = std::process::Command::new("xdg-open").arg(target).spawn();
        }
    }

    // ---------------- Hỏi quyền ----------------

    fn remembered(&self, origin: &str, bits: u32) -> Option<bool> {
        let (allow, deny) = self.settings.site_permissions.get(origin).copied()?;
        if allow & bits == bits {
            Some(true)
        } else if deny & bits != 0 {
            Some(false)
        } else {
            None
        }
    }

    // Đối chiếu RequestContext thật, kể cả tab ghim chung, Glance và bảng web.
    fn permission_profile(&self, browser: &Browser) -> Option<String> {
        let mut context = browser.host()?.request_context()?;
        if request_context_get_global_context()?.is_same(Some(&mut context)) != 0 {
            return Some(String::new());
        }
        self.contexts.iter().find(|(_, c)| c.is_same(Some(&mut context)) != 0).map(|(p, _)| p.clone())
    }

    fn permission_source(&self, id: i32) -> Option<(PromptSource, String)> {
        let browser = self.browser_for_screenshot(id).filter(|b| b.identifier() == id && b.is_valid() != 0)?;
        let profile = self.permission_profile(&browser)?;
        let top = browser.main_frame().map(|f| origin_of(&crate::tasks::s(&f.url())))?;
        if let Some(tab) = self.tab_of(id).filter(|t| self.session.tabs.contains_key(t)) {
            // Cửa sổ tách riêng không có thanh bên để xác thực cú bấm thẻ.
            if self.detached.contains_key(&tab) || self.session.profile_of(tab) != profile { return None; }
            let window = *self.view_win.get(&tab)?;
            return Some((PromptSource { browser: id, window, tab: Some(tab), profile, peek: false }, top));
        }
        if !self.temp_ctx && self.peek_view.as_ref().is_some_and(|(v, c, _)| {
            c.is_visible() != 0 && v.browser().is_some_and(|b| b.identifier() == id)
        }) {
            return Some((PromptSource { browser: id, window: self.cur_win, tab: None, profile, peek: true }, top));
        }
        // Bảng web hiện dùng hồ sơ chung, không mượn quyền của nó trong không gian riêng tư.
        if self.cur_win == 0 && self.session.current().profile != "private"
            && self.panel_open.and_then(|i| self.panels.get(&i)).is_some_and(|(v, c)| {
                c.is_visible() != 0 && v.browser().is_some_and(|b| b.identifier() == id)
            }) {
            return Some((PromptSource { browser: id, window: 0, tab: None, profile, peek: false }, top));
        }
        None
    }

    fn permission_visible(&self, prompt: &Prompt, front: &[TabId]) -> bool {
        if prompt.source.window != self.cur_win || self.desk || self.center_bar { return false; }
        if !self.temp_ctx && self.peek_view.is_some() && !prompt.source.peek { return false; }
        if prompt.source.tab.is_some_and(|t| !front.contains(&t)) { return false; }
        self.permission_source(prompt.source.browser)
            .is_some_and(|(source, top)| source == prompt.source && top == prompt.top)
            && prompt.frame.as_ref().is_none_or(|(id, url)| self.permission_frame_current(prompt.source.browser, id, url))
    }

    fn permission_frame_current(&self, browser: i32, frame: &str, url: &str) -> bool {
        self.browser_for_screenshot(browser).filter(|b| b.identifier() == browser)
            .and_then(|b| b.frame_by_identifier(Some(&cs(frame))))
            .is_some_and(|f| f.is_valid() != 0 && crate::tasks::s(&f.url()) == url)
    }

    // Iframe đổi trang trong lúc còn thẻ camera/micro, kể cả khi không tải lại trang chính.
    pub fn on_permission_frame_load(&mut self, browser: i32, frame: String) {
        let ids: Vec<_> = self.prompts.iter().filter(|(_, p)| p.source.browser == browser &&
            p.frame.as_ref().is_some_and(|(id, _)| *id == frame)).map(|(id, _)| *id).collect();
        if ids.is_empty() { return; }
        for id in ids {
            if let Some(p) = self.prompts.remove(&id) { Self::cancel_prompt(p); }
        }
        self.schedule_push();
    }

    fn media_general(bits: u32) -> u32 {
        (if bits & 1 != 0 { 4096 } else { 0 }) | (if bits & 2 != 0 { 4 } else { 0 }) | (if bits & 12 != 0 { 1 << 31 } else { 0 })
    }

    fn offer_prompt(&mut self, prompt: Prompt) {
        // Mã thẻ do Deskway cấp, không dùng lại mã CEF (có thể bị dùng lại ở browser khác).
        // Không để trang nền giữ vô hạn các callback trong RAM.
        if self.prompts.len() >= 32 {
            Self::cancel_prompt(prompt);
            return;
        }
        let id = self.next_prompt;
        self.next_prompt += 1;
        self.prompts.insert(id, prompt);
        self.schedule_push();
    }

    pub fn ask_media(&mut self, browser: i32, frame: String, frame_url: String, origin: String, bits: u32, cb: MediaAccessCallback) {
        let Some((source, top)) = self.permission_source(browser) else { cb.cancel(); return };
        if !self.permission_frame_current(browser, &frame, &frame_url) { cb.cancel(); return; }
        // Không lấy quyền vĩnh viễn từ hồ sơ thường sang hồ sơ riêng tư.
        let remembered = if source.profile == "private" { None } else { self.remembered(&origin, Self::media_general(bits)) };
        match remembered {
            Some(true) => cb.cont(bits),
            Some(false) => cb.cancel(),
            None => self.offer_prompt(Prompt { source, top, frame: Some((frame, frame_url)), origin, perms: bits, media: true, cb: PromptCb::Media(cb) }),
        }
    }

    pub fn ask_permission(&mut self, browser: i32, cef_id: u64, origin: String, bits: u32, cb: PermissionPromptCallback) {
        let Some((source, top)) = self.permission_source(browser) else {
            cb.cont(PermissionRequestResult::DISMISS);
            return;
        };
        let remembered = if source.profile == "private" { None } else { self.remembered(&origin, bits) };
        match remembered {
            Some(true) => cb.cont(PermissionRequestResult::ACCEPT),
            Some(false) => cb.cont(PermissionRequestResult::DENY),
            None => self.offer_prompt(Prompt { source, top, frame: None, origin, perms: bits, media: false, cb: PromptCb::Prompt { cef_id, cb } }),
        }
    }

    pub fn dismiss_prompt(&mut self, browser: i32, cef_id: u64) {
        let old_len = self.prompts.len();
        self.prompts.retain(|_, p| p.source.browser != browser ||
            !matches!(&p.cb, PromptCb::Prompt { cef_id: id, .. } if *id == cef_id));
        if self.prompts.len() != old_len { self.schedule_push(); }
    }

    fn cancel_prompt(p: Prompt) {
        match p.cb {
            PromptCb::Media(cb) => cb.cancel(),
            PromptCb::Prompt { cb, .. } => cb.cont(PermissionRequestResult::DISMISS),
        }
    }

    fn clear_permission_prompts(&mut self, browser: i32, cancel: bool) {
        let ids: Vec<_> = self.prompts.iter().filter(|(_, p)| p.source.browser == browser).map(|(id, _)| *id).collect();
        if ids.is_empty() { return; }
        for id in ids {
            if let Some(p) = self.prompts.remove(&id) {
                if cancel { Self::cancel_prompt(p); }
            }
        }
        self.schedule_push();
    }

    fn answer_prompt(&mut self, id: u64, allow: bool, remember: bool) {
        // Cùng phép kiểm tra với lúc vẽ: đúng mã yêu cầu, browser, hồ sơ, cửa sổ và trang trước mặt.
        if !self.prompts.get(&id).is_some_and(|p| self.permission_visible(p, &self.card_front())) { return; }
        let Some(p) = self.prompts.remove(&id) else { return };
        match &p.cb {
            PromptCb::Media(cb) => {
                if allow { cb.cont(p.perms) } else { cb.cancel() }
            }
            // "Để sau" (nút ×): chỉ đóng thẻ. DENY thì Chromium ghi nhớ là chặn và trang không bao giờ hỏi lại.
            PromptCb::Prompt { cb, .. } => cb.cont(match (allow, remember) {
                (true, _) => PermissionRequestResult::ACCEPT,
                (false, true) => PermissionRequestResult::DENY,
                (false, false) => PermissionRequestResult::DISMISS,
            }),
        }
        let prof = p.source.profile;
        if allow && !remember && !p.media {
            // Chromium ghi nhớ mọi lần ACCEPT; "lần này" thì Deskway thu lại khi không còn tab nào mở trang đó.
            if prof != "private" {
                self.settings.once_permissions.push((prof.clone(), p.origin.clone(), p.perms));
                self.settings.save(&profile());
            }
            self.once.push(OnceGrant { profile: prof.clone(), top: p.top, origin: p.origin.clone(), bits: p.perms,
                auxiliary: p.source.tab.is_none().then_some(p.source.browser) });
        }
        // Không gian riêng tư: không ghi trang nào xuống đĩa (Chromium vẫn nhớ trong phiên đó).
        if remember && prof != "private" {
            let general = if p.media { Self::media_general(p.perms) } else { p.perms };
            let e = self.settings.site_permissions.entry(p.origin.clone()).or_insert((0, 0));
            if allow {
                e.0 |= general;
                e.1 &= !general;
            } else {
                e.1 |= general;
                e.0 &= !general;
            }
            self.settings.save(&profile());
        }
        self.schedule_push();
    }

    /// Trả quyền của một trang về "hỏi lại" trong Chromium.
    fn reset_permission(&mut self, prof: &str, origin: &str, bits: u32) {
        let ctx = if prof.is_empty() { request_context_get_global_context() } else { self.contexts.get(prof).cloned() };
        let Some(ctx) = ctx else { return };
        let o = cs(origin);
        for t in content_types(bits) {
            ctx.set_content_setting(Some(&o), Some(&o), t, ContentSettingValues::DEFAULT);
        }
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-perm] hỏi lại {origin} bit {bits}");
        }
    }

    /// Thu lại quyền "lần này" khi không còn tab đang chạy nào mở trang đó.
    fn expire_once(&mut self) {
        if self.once.is_empty() {
            return;
        }
        let open: HashSet<(String, String)> = self
            .live
            .keys()
            .filter_map(|t| self.session.tabs.get(t))
            .map(|t| (self.session.profile_of(t.id), origin_of(&t.url)))
            .collect();
        let (keep, gone): (Vec<OnceGrant>, Vec<OnceGrant>) =
            std::mem::take(&mut self.once).into_iter().partition(|g| {
                if let Some(id) = g.auxiliary {
                    // Không lấy ngữ cảnh cửa sổ tạm của push_now để thu quyền của Glance.
                    self.browser_for_screenshot(id).filter(|b| b.identifier() == id).is_some_and(|b| {
                        self.permission_profile(&b).as_ref() == Some(&g.profile) &&
                            b.main_frame().is_some_and(|f| origin_of(&crate::tasks::s(&f.url())) == g.top)
                    })
                } else { open.contains(&(g.profile.clone(), g.top.clone())) }
            });
        self.once = keep;
        if gone.is_empty() {
            return;
        }
        for g in gone {
            self.reset_permission(&g.profile, &g.origin, g.bits);
            if let Some(i) = self.settings.once_permissions.iter().position(|(p, o, b)| *p == g.profile && *o == g.origin && *b == g.bits) {
                self.settings.once_permissions.remove(i);
            }
        }
        self.settings.save(&profile());
    }

    /// Lần mở trước tắt khi còn quyền "lần này": thu lại trước khi trang nào kịp dùng.
    fn drop_leftover_once(&mut self, prof: &str) {
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.settings.once_permissions).into_iter().partition(|(p, _, _)| p == prof);
        self.settings.once_permissions = rest;
        for (p, o, b) in mine {
            self.reset_permission(&p, &o, b);
        }
    }

    // ---------------- Xem nhanh (Peek / Glance) ----------------

    fn peek_source_visible(&self, source: &PeekSource) -> bool {
        if self.temp_ctx || self.desk || source.win != self.cur_win || source.space != self.session.active_space {
            return false;
        }
        if let Some(tab) = source.tab {
            self.view_win.get(&tab) == Some(&source.win)
                && self.visible_tabs().contains(&tab)
                && self.session.profile_of(tab) == source.profile
                && self.live.get(&tab).is_some_and(|v| v.is_visible() != 0)
                && self.browser(tab).is_some_and(|b| b.identifier() == source.browser)
        } else {
            self.cur_win == 0 && self.panel_open.and_then(|i| self.panels.get(&i))
                .filter(|(_, ctrl)| ctrl.is_visible() != 0)
                .and_then(|(v, _)| v.browser()).is_some_and(|b| b.identifier() == source.browser)
        }
    }

    /// Mở từ nguồn đang thực sự hiện. Không đổi cửa sổ theo lệnh đến muộn từ renderer.
    pub fn open_peek_from(&mut self, browser: i32, url: String) {
        if !(url.starts_with("https://") || url.starts_with("http://")) || self.temp_ctx { return; }
        let source = if self.peek_view.as_ref().and_then(|(v, _, _)| v.browser())
            .is_some_and(|b| b.identifier() == browser) {
            // Shift+bấm ngay trong Glance: giữ nguồn và hồ sơ cũ.
            let Some(source) = self.peek_source.clone() else { return };
            source
        } else {
            let tab = self.tab_of(browser).filter(|t| self.session.tabs.contains_key(t));
            PeekSource {
                browser, tab, win: self.cur_win, space: self.session.active_space,
                profile: tab.map(|t| self.session.profile_of(t)).unwrap_or_default(),
            }
        };
        if !self.peek_source_visible(&source) { return; }
        let Some(w) = self.window.clone() else { return };
        let internal = source.tab.and_then(|t| self.session.tabs.get(&t))
            .is_some_and(|t| internal_page(&t.url).is_some());
        let mut ctx = if internal {
            // Trang Thư viện/Cài đặt có client riêng với hồ sơ mặc định; liên kết web
            // từ đó thuộc hồ sơ logic của không gian chứa tab, không phải client nội bộ.
            let ctx = self.context_for(&source.profile);
            if !source.profile.is_empty() {
                if ctx.is_none() { return; }
                if !self.ctx_ready.contains(&source.profile) {
                    self.close_peek();
                    self.peek_pending = Some((source, url));
                    return;
                }
            }
            ctx
        } else {
            // Dùng chính RequestContext của browser nguồn đã sẵn sàng, cả tab ghim dùng
            // chung, tab trong khung chia và bảng web. Thiếu context thì không mở.
            let Some(ctx) = self.browser_for_screenshot(source.browser).and_then(|b| b.host()).and_then(|h| h.request_context()) else { return };
            let expected = if source.profile.is_empty() {
                request_context_get_global_context()
            } else {
                self.contexts.get(&source.profile).cloned()
            };
            let Some(mut expected) = expected else { return; };
            // Nếu hồ sơ của tab vừa đổi nhưng callback của browser cũ đến muộn,
            // không dùng context cũ hay mở nhầm tab theo hồ sơ mới.
            if ctx.is_sharing_with(Some(&mut expected)) == 0 && ctx.is_same(Some(&mut expected)) == 0 { return; }
            Some(ctx)
        };
        self.close_peek();
        let settings = self.browser_settings();
        let mut delegate = TabViewDelegate::new(0);
        let Some(view) = browser_view_create(Some(&mut self.tab_client), Some(&cs(&url)), Some(&settings), None, ctx.as_mut(), Some(&mut delegate)) else {
            return;
        };
        let mut v = View::from(&view);
        let Some(ctrl) = w.add_overlay_view(Some(&mut v), DockingMode::CUSTOM, 1) else {
            if let Some(h) = view.browser().and_then(|b| b.host()) { h.close_browser(1); }
            return;
        };
        // Chỉ làm tối khi khung thực sự tạo được, tránh để lớp phủ nuốt cú bấm khi tạo lỗi.
        self.glance_dim(true);
        self.peek_view = Some((view, ctrl, url));
        self.peek_source = Some(source);
        let generation = self.peek_generation;
        // Cột nút bên phải khung: đóng, mở thành tab, chia đôi.
        if let Some(bar) = panel_create(None) {
            bar.set_to_box_layout(Some(&BoxLayoutSettings { horizontal: 0, between_child_spacing: 0, cross_axis_alignment: AxisAlignment::STRETCH, ..Default::default() }));
            let dark = {
                let c = self.chrome_rgb;
                let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
                r * 299 + g * 587 + b * 114 < 128_000
            };
            // Kiểu A: nút nổi trên nền màu thanh bên đậm, chữ rõ ở cả sáng lẫn tối (trước là nét mảnh đen
            // nằm thẳng trên trang đang làm tối, khó thấy).
            let (bgc, fg, hover) = if dark { (0xFF24262Cu32, 0xFFEDEFF4u32, 0xFF33363Eu32) } else { (0xFFFFFFFFu32, 0xFF17181Cu32, 0xFFECEDF1u32) };
            bar.set_background_color(0x00000000);
            // Nút vẽ sẵn thành ảnh (nền bo góc, viền mảnh, nét rõ) cho sáng và tối: nền của nút chữ không hiện
            // trên lớp nổi, chỉ còn nét mảnh đen trên trang đang làm tối (khó thấy).
            let _ = (bgc, fg, hover);
            let pngs: [(i32, &str, [&[u8]; 6], [&[u8]; 6]); 3] = [
                (1, tr("Đóng (Esc)"), glance_png!("close", "light"), glance_png!("close", "dark")),
                (2, tr("Mở thành tab (Ctrl+O)"), glance_png!("open", "light"), glance_png!("open", "dark")),
                (3, tr("Chia đôi với tab đang xem"), glance_png!("split", "light"), glance_png!("split", "dark")),
            ];
            for (id, tip, light, dark_set) in pngs {
                let set = if dark { dark_set } else { light };
                if let Some(b) = label_button_create(Some(&mut handlers::GlanceButton::new(id, generation)), Some(&cs(""))) {
                    let img = |a: &[u8], b2: &[u8]| {
                        let i = image_create();
                        if let Some(i) = &i {
                            i.add_png(1.0, Some(a));
                            i.add_png(2.0, Some(b2));
                        }
                        i
                    };
                    // Ba nút liền thành một thanh dọc bo tròn hai đầu (vẽ bởi tools/gen-glance.py), có ảnh riêng khi rê và khi bấm.
                    let (mut normal, mut hot, mut down) = (img(set[0], set[1]), img(set[2], set[3]), img(set[4], set[5]));
                    b.set_image(ButtonState::NORMAL, normal.as_mut());
                    b.set_image(ButtonState::HOVERED, hot.as_mut());
                    b.set_image(ButtonState::PRESSED, down.as_mut());
                    b.set_horizontal_alignment(HorizontalAlignment::CENTER);
                    // Bỏ phần đệm mặc định của nút chữ: không thì ảnh 36 px bị ép nhỏ và cắt mất (nút thứ ba trước bị cắt).
                    b.set_insets(Some(&Insets { top: 0, left: 0, bottom: 0, right: 0 }));
                    b.set_minimum_size(Some(&Size { width: 36, height: 36 }));
                    b.set_maximum_size(Some(&Size { width: 36, height: 36 }));
                    b.set_ink_drop_enabled(0);
                    b.set_tooltip_text(Some(&cs(tip)));
                    let mut bv = View::from(&b);
                    bar.add_child_view(Some(&mut bv));
                }
            }
            let mut bv = View::from(&bar);
            if let Some(c) = w.add_overlay_view(Some(&mut bv), DockingMode::CUSTOM, 0) {
                self.peek_extra.push(c);
            }
        }
        self.layout_peek();
        // Esc đóng, Ctrl+O mở thành tab, như phím của Zen.
        w.set_accelerator(acc::PEEK_CLOSE, 0x1B, 0, 0, 0, 1);
        w.set_accelerator(acc::PEEK_EXPAND, 0x4F, 0, 1, 0, 1);
        self.schedule_push();
    }

    /// Mở Cửa hàng Chrome từ thanh lệnh: trả bàn phím về trang đang xem rồi mới tạo cửa sổ kiểu Chrome
    /// (tạo ngay khi thanh lệnh còn giữ bàn phím làm libcef sập trên Windows).
    fn open_store(&mut self, url: &str) {
        self.ui_call("__dw.closeBar && __dw.closeBar()");
        if let Some(v) = self.session.active_tab().and_then(|t| self.live.get(&t)) {
            v.request_focus();
        }
        let url = url.to_string();
        post_ui_delayed(400, move || handlers::open_chrome_window(&url));
    }

    /// Nút quanh khung xem nhanh.
    pub fn glance_action(&mut self, action: i32, generation: u64) {
        if generation != self.peek_generation || self.peek_view.is_none() { return; }
        match action {
            0 | 1 => self.close_peek(),
            2 => self.handle(Command::PeekToTab),
            3 => {
                self.promote_peek(true);
            }
            _ => {}
        }
    }

    // Không đưa liên kết từ hồ sơ riêng sang hồ sơ khác khi mở thành tab/chia đôi.
    fn peek_promotion_allowed(&mut self) -> bool {
        let Some(source) = &self.peek_source else { return false };
        if !self.peek_source_visible(source) { return false; }
        if source.profile != self.session.current().profile {
            self.toast(tr("Không thể mở thành tab ở không gian dùng đăng nhập khác"));
            return false;
        }
        true
    }

    fn promote_peek(&mut self, split: bool) {
        if !self.peek_promotion_allowed() { return; }
        let Some(url) = self.peek_current_url() else { return };
        let source = self.peek_source.as_ref().and_then(|s| s.tab);
        if split && split_is_full(&self.split, 0) {
            self.toast(tr("Chia màn hình tối đa 4 trang"));
            return;
        }
        self.close_peek();
        // Khi mở từ ô thứ hai của màn hình chia, dùng tab gốc chứ không dùng
        // tab vô tình đang nhận focus.
        if split {
            if let Some(t) = source { self.session.activate(t); }
            let id = self.session.open_tab(&url, None, false);
            self.wake(id);
            self.handle(Command::Split { tab: id });
        } else {
            self.session.open_tab(&url, source, true);
            self.show_active();
        }
    }

    /// Địa chỉ trang đang hiện trong khung xem nhanh (có thể đã bấm sang trang khác).
    fn peek_current_url(&self) -> Option<String> {
        let (view, _, first) = self.peek_view.as_ref()?;
        let now = view.browser().and_then(|b| b.main_frame()).map(|f| crate::tasks::s(&f.url())).unwrap_or_default();
        let now = crate::safety::original_of(&now).unwrap_or(now);
        Some(if now.is_empty() || now == "about:blank" { first.clone() } else { now })
    }

    /// Gửi danh sách tiện ích cho thanh bên: thanh chỉ hiện tiện ích đang bật và được ghim,
    /// mọi tiện ích khác nằm trong menu của nút mảnh ghép.
    fn push_extensions(&mut self) {
        let dir = profile().join("User Data").join("Default");
        let mut list = crate::import::installed_extensions(&dir);
        for e in &mut list {
            if let Some(on) = self.settings.ext_pins.get(&e.id) {
                e.pinned = *on;
            }
        }
        let v = serde_json::to_value(list).unwrap_or_default();
        self.ui_call(&format!("__dw.extensions({v})"));
    }

    fn layout_peek(&self) {
        if self.temp_ctx {
            return;
        }
        let (Some((_, ctrl, _)), Some(w)) = (&self.peek_view, &self.window) else { return };
        let b = w.bounds();
        let sb = handlers::slot_width();
        let (cw, ch) = (b.width - sb, b.height);
        // Chừa bên phải đủ chỗ cho cột nút.
        let (mw, mh) = ((cw as f32 * 0.08) as i32 + 30, (ch as f32 * 0.06) as i32 + 12);
        let left = if self.settings.sidebar_right { 0 } else { sb };
        let r = Rect { x: left + mw, y: mh, width: (cw - 2 * mw).max(300), height: (ch - 2 * mh).max(200) };
        ctrl.set_bounds(Some(&r));
        ctrl.set_visible(1);
        if let Some(bar) = self.peek_extra.first() {
            bar.set_bounds(Some(&Rect { x: r.x + r.width + 10, y: r.y + 4, width: 36, height: 3 * 36 }));
            bar.set_visible(1);
        }
    }

    /// Lớp phủ tối trong tab đang xem (và tab chia đôi) khi mở xem nhanh.
    fn glance_dim(&mut self, on: bool) {
        const ON: &str = "(()=>{if(document.getElementById('__dwGlanceDim'))return;const d=document.createElement('div');d.id='__dwGlanceDim';\
Object.assign(d.style,{position:'fixed',inset:'0',background:'rgba(0,0,0,.36)',zIndex:'2147483647',opacity:'0',transition:'opacity .18s ease-out'});\
d.addEventListener('mousedown',e=>{e.preventDefault();e.stopPropagation();console.log('[deskway-glance-out]');},true);\
(document.body||document.documentElement).appendChild(d);requestAnimationFrame(()=>{d.style.opacity='1';});})();";
        const OFF: &str = "(()=>{const d=document.getElementById('__dwGlanceDim');if(d)d.remove();})();";
        let mut tabs: Vec<TabId> = self.session.active_tab().into_iter().collect();
        tabs.extend(self.split.iter().copied());
        if !on { tabs.extend(self.prev_visible.iter().copied()); }
        tabs.sort_unstable();
        tabs.dedup();
        for t in tabs {
            if let Some(f) = self.browser(t).and_then(|b| b.main_frame()) {
                f.execute_java_script(Some(&cs(if on { ON } else { OFF })), Some(&cs("deskway://glance")), 0);
            }
        }
    }

    /// Trang báo người dùng bấm vào lớp phủ tối quanh khung xem nhanh.
    pub fn on_glance_out(&mut self, browser: i32) {
        // Chỉ nhận cú bấm trên lớp phủ đang hiện ở cửa sổ có Glance.
        if self.peek_view.is_none() || !self.tab_of(browser).is_some_and(|t|
            self.view_win.get(&t) == Some(&self.cur_win) && self.visible_tabs().contains(&t)) { return; }
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-glance] bấm ra ngoài, đóng");
        }
        self.close_peek();
    }

    fn close_peek(&mut self) {
        self.peek_generation = self.peek_generation.wrapping_add(1);
        self.peek_pending = None;
        self.peek_source = None;
        self.peek_title.clear();
        for c in self.peek_extra.drain(..) {
            c.destroy();
        }
        if self.peek_view.is_some() {
            self.glance_dim(false);
        }
        if let Some((view, ctrl, _)) = self.peek_view.take() {
            if let Some(h) = view.browser().and_then(|b| b.host()) {
                h.close_browser(1);
            }
            ctrl.destroy();
            if let Some(w) = &self.window {
                w.remove_accelerator(acc::PEEK_CLOSE);
                w.remove_accelerator(acc::PEEK_EXPAND);
            }
            self.schedule_push();
        }
    }

    // ---------------- Bảng web (Opera sidebar messengers) ----------------

    fn calm_panel_geometry(&self) -> Option<(Rect, i32)> {
        if self.settings.look != "calm" || self.cur_win != 0 {
            return None;
        }
        let (Some(i), Some(w), Some(ct)) = (self.panel_open, &self.window, &self.content) else { return None };
        if w.is_fullscreen() != 0 || !self.panels.contains_key(&i) { return None; }
        let p = self.settings.panels.get(i)?;
        let b = ct.bounds();
        panel_geometry(b.width, b.height, w.size().width, top_inset().max(CARD_GAP), self.settings.sidebar_right, p.pinned, self.visible_tabs().len(), self.split_mode)
    }

    fn panel_reserve(&self) -> i32 {
        self.calm_panel_geometry().map(|(_, reserve)| reserve).unwrap_or(0)
    }

    fn hide_panel_header(&self) {
        for p in self.pops.iter().filter(|p| is_panel_header(&p.name)) {
            if p.ctrl.is_visible() != 0 { p.ctrl.set_visible(0); }
        }
    }

    /// Chỉ gọi từ lệnh UI, không từ callback xếp bố cục.
    /// Đóng bảng chỉ ẩn nó, như theme Frost: bảng vẫn giữ đăng nhập và vẫn báo tin nhắn mới (Zalo, Messenger).
    /// `destroy` (mở bảng thành tab) thì huỷ hẳn trang của bảng.
    fn close_calm_panel(&mut self, destroy: bool) {
        if let Some(i) = self.panel_open.take() {
            if destroy {
                if let Some((view, ctrl)) = self.panels.remove(&i) {
                    ctrl.set_visible(0);
                    if let Some(h) = view.browser().and_then(|b| b.host()) { h.close_browser(1); }
                    ctrl.destroy();
                }
            } else if let Some((_, ctrl)) = self.panels.get(&i) {
                ctrl.set_visible(0);
            }
        }
        self.hide_panel_header();
        let v = self.visible_tabs();
        self.place_panes(&v);
        self.schedule_push();
    }

    fn toggle_panel(&mut self, index: usize) {
        let calm = self.settings.look == "calm";
        if calm && index >= self.settings.panels.len() { return; }
        if calm && self.panel_open.is_some() {
            let same = self.panel_open == Some(index);
            self.close_calm_panel(false);
            if same { self.focus_back(false); return; }
        }
        if self.panel_open == Some(index) {
            if let Some((_, c)) = self.panels.get(&index) {
                c.set_visible(0);
            }
            self.panel_open = None;
            self.schedule_push();
            return;
        }
        if let Some(prev) = self.panel_open.take() {
            if let Some((_, c)) = self.panels.get(&prev) {
                c.set_visible(0);
            }
        }
        let Some(p) = self.settings.panels.get(index).cloned() else { return };
        if !self.panels.contains_key(&index) {
            let Some(w) = self.window.clone() else { return };
            let settings = self.browser_settings();
            let mut delegate = TabViewDelegate::new(0);
            let Some(view) = browser_view_create(Some(&mut self.tab_client), Some(&cs(&p.url)), Some(&settings), None, None, Some(&mut delegate)) else {
                return;
            };
            let mut v = View::from(&view);
            let Some(ctrl) = w.add_overlay_view(Some(&mut v), DockingMode::CUSTOM, 1) else { return };
            self.panels.insert(index, (view, ctrl));
        }
        self.panel_open = Some(index);
        self.layout_panel();
        if calm {
            let v = self.visible_tabs();
            self.place_panes(&v);
            if let Some((view, _)) = self.panels.get(&index) { view.request_focus(); }
        }
        self.schedule_push();
    }

    fn layout_panel(&self) {
        if self.temp_ctx || self.cur_win != 0 {
            return;
        }
        if self.settings.look == "calm" {
            let geometry = if self.desk || self.center_bar { None } else { self.calm_panel_geometry() };
            let Some((mut rect, _)) = geometry else {
                self.hide_panel_header();
                if let Some((_, c)) = self.panel_open.and_then(|i| self.panels.get(&i)) {
                    if c.is_visible() != 0 { c.set_visible(0); }
                }
                return;
            };
            let (Some(w), Some(ct), Some((_, ctrl))) = (&self.window, &self.content, self.panel_open.and_then(|i| self.panels.get(&i))) else { return };
            let o = Self::view_origin_in_window(w, &View::from(ct));
            rect.x += o.x;
            rect.y += o.y;
            if let Some(p) = self.pops.iter().rev().find(|p| is_panel_header(&p.name) && p.shown) {
                for old in self.pops.iter().filter(|x| is_panel_header(&x.name) && x.name != p.name) {
                    if old.ctrl.is_visible() != 0 { old.ctrl.set_visible(0); }
                }
                let header = Rect { height: PANEL_HEADER_H, ..rect.clone() };
                let old = p.ctrl.bounds();
                if (old.x, old.y, old.width, old.height) != (header.x, header.y, header.width, header.height) {
                    p.ctrl.set_bounds(Some(&header));
                }
                if p.ctrl.is_visible() == 0 { p.ctrl.set_visible(1); }
                rect.y += PANEL_HEADER_H;
                rect.height -= PANEL_HEADER_H;
            } else { self.hide_panel_header(); }
            let old = ctrl.bounds();
            if (old.x, old.y, old.width, old.height) != (rect.x, rect.y, rect.width, rect.height) {
                ctrl.set_bounds(Some(&rect));
            }
            if ctrl.is_visible() == 0 { ctrl.set_visible(1); }
            return;
        }
        self.hide_panel_header();
        let (Some(i), Some(w)) = (self.panel_open, &self.window) else { return };
        let Some((v, ctrl)) = self.panels.get(&i) else { return };
        let b = w.bounds();
        let width = 420.min(b.width / 2);
        let x = if self.settings.sidebar_right { 8 } else { b.width - width - 8 };
        // Thanh địa chỉ trên trang: chừa chỗ cho nó (nút thu nhỏ, đóng cửa sổ nằm ở đó).
        let y = top_inset().max(8);
        ctrl.set_bounds(Some(&Rect { x, y, width, height: (b.height - y - 8).max(200) }));
        ctrl.set_visible(1);
        v.request_focus();
    }


    // ---------------- Tìm trong trang ----------------

    pub fn on_find_result(&mut self, count: i32, active: i32) {
        self.ui_call(&format!("__dw.findResult({count},{active})"));
    }

    /// Kết quả tìm đang chọn nằm ngoài phần trang đang thấy (Chromium không tự cuộn khi ô tìm nằm ở thanh bên,
    /// vì trang không giữ bàn phím): cuộn trang cho kết quả nằm khoảng một phần ba từ trên xuống.
    pub fn find_reveal(&self, browser: i32, y: i32, h: i32) {
        let Some(b) = self.browser_by_id(browser) else { return };
        let z = b.host().map(|h| 1.2f64.powf(h.zoom_level())).unwrap_or(1.0).max(0.25);
        let Some(js) = find_reveal_js(y, h, z) else { return };
        if let Some(f) = b.main_frame() {
            f.execute_java_script(Some(&cs(&js)), Some(&cs("deskway://find")), 0);
        }
    }

    // ---------------- Phím tắt ----------------

    pub fn on_accelerator(&mut self, id: i32) {
        use acc::*;
        match id {
            NEW_TAB => self.focus_bar("new"),
            FOCUS_BAR => self.focus_bar("go"),
            CLOSE_TAB => {
                if let Some(t) = self.session.active_tab() {
                    self.close(t)
                }
            }
            REOPEN => self.handle(Command::ReopenClosed),
            NEXT | PREV => self.cycle(if id == NEXT { 1 } else { -1 }),
            RELOAD | RELOAD_F5 => self.handle(Command::Reload),
            BACK => self.handle(Command::Back),
            FORWARD => self.handle(Command::Forward),
            COMPACT => {
                // Thanh bên đang tự thu vì chia màn hình: phím này trước hết mở nó ra lại.
                if self.split_fold {
                    return self.handle(Command::SplitKeepSidebar);
                }
                let on = !self.settings.compact;
                self.handle(Command::Settings { patch: serde_json::json!({ "compact": on }) })
            }
            SPLIT => match (self.split.is_empty(), self.session.active_tab()) {
                (false, _) => self.handle(Command::Unsplit),
                (true, Some(t)) => self.handle(Command::Split { tab: t }),
                _ => {}
            },
            SPLIT_GRID => self.handle(Command::SplitMode { mode: 2 }),
            SPLIT_COLS => self.handle(Command::SplitMode { mode: 0 }),
            SPLIT_ROWS => self.handle(Command::SplitMode { mode: 1 }),
            UNSPLIT => self.handle(Command::Unsplit),
            PANE_FOCUS => {
                let win = self.cur_win;
                post_ui_delayed(30, move || defer(move |sh| sh.pane_accelerator(win, id)));
            }
            NEW_WINDOW => self.open_window(None),
            DESK => {
                if let Some(sb) = &self.sidebar {
                    sb.request_focus();
                }
                self.ui_call("window.__dw&&__dw.toggleDesk&&__dw.toggleDesk()");
            }
            DEVTOOLS => self.handle(Command::DevTools),
            PIN => {
                if let Some(t) = self.session.active_tab() {
                    let on = !self.session.is_pinned(t);
                    self.handle(Command::Pin { tab: t, on })
                }
            }
            ZOOM_IN => self.handle(Command::Zoom { dir: 1 }),
            ZOOM_OUT => self.handle(Command::Zoom { dir: -1 }),
            ZOOM_RESET => self.handle(Command::Zoom { dir: 0 }),
            FULLSCREEN => {
                if let Some(w) = &self.window {
                    w.set_fullscreen((w.is_fullscreen() == 0) as i32);
                }
            }
            FIND => self.focus_bar("find"),
            TAB_SEARCH => {
                if let Some(sb) = &self.sidebar {
                    sb.request_focus();
                }
                self.ui_call("window.__dw&&__dw.openTabSearch&&__dw.openTabSearch()");
            }
            // Như nút cạnh khung: xoá khung đang giữ bàn phím ngay trong lúc xử lý phím là không an toàn.
            PEEK_CLOSE | PEEK_EXPAND => {
                let generation = self.peek_generation;
                let action = if id == PEEK_CLOSE { 1 } else { 2 };
                post_ui_delayed(30, move || defer(move |sh| sh.glance_action(action, generation)));
            }
            COPY_URL => {
                if let Some(u) = self.session.active_tab().and_then(|t| self.session.tabs.get(&t)).map(|t| t.url.clone()) {
                    self.ui_call(&format!("__dw.copy({})", serde_json::to_string(&u).unwrap()));
                }
            }
            PRIVATE => self.handle(Command::SpacePrivate),
            COPY_MD => {
                if let Some((title, u)) = self.session.active_tab().and_then(|t| self.session.tabs.get(&t)).map(|t| (t.title.clone(), t.url.clone())) {
                    let t = title.replace(['[', ']'], "");
                    let md = format!("[{}]({})", if t.is_empty() { u.clone() } else { t }, u);
                    self.ui_call(&format!("__dw.copy({})", serde_json::to_string(&md).unwrap()));
                }
            }
            BOOKMARK => self.handle(Command::BookmarkToggle { tab: None }),
            AI => self.ai_toggle(),
            HISTORY => self.handle(Command::OpenLibrary { section: "history".into() }),
            BOOKMARKS => self.handle(Command::OpenLibrary { section: "bookmarks".into() }),
            PRINT => self.handle(Command::Print),
            n if (GOTO_BASE + 1..=GOTO_BASE + 9).contains(&n) => {
                let order = self.session.order(self.session.active_space);
                let k = (n - GOTO_BASE) as usize;
                // Ctrl+9 là tab cuối, như Chrome.
                let pick = if k == 9 { order.last() } else { order.get(k - 1) };
                if let Some(&t) = pick {
                    self.handle(Command::Activate { tab: t });
                }
            }
            SPACE_NEXT => self.handle(Command::SpaceStep { dir: 1 }),
            SPACE_PREV => self.handle(Command::SpaceStep { dir: -1 }),
            CLEAR_SPACE => self.handle(Command::ClearSpace),
            n if (SPACE_ALT_BASE + 1..=SPACE_ALT_BASE + 9).contains(&n) => {
                if let Some(sp) = self.session.spaces.get((n - SPACE_ALT_BASE - 1) as usize) {
                    let id = sp.id;
                    self.handle(Command::SpaceSwitch { space: id });
                }
            }
            n if (SPACE_BASE + 1..=SPACE_BASE + 9).contains(&n) => {
                if let Some(sp) = self.session.spaces.get((n - SPACE_BASE - 1) as usize) {
                    let id = sp.id;
                    self.handle(Command::SpaceSwitch { space: id });
                }
            }
            _ => {}
        }
    }

    fn cycle(&mut self, dir: i32) {
        if self.settings.ctrl_tab_recent {
            // Như Firefox, Zen: giữ Ctrl bấm Tab nhiều lần thì đi lùi dần theo lần dùng gần nhất.
            let fresh = self.mru_cycle.as_ref().map(|(_, _, t)| t.elapsed().as_millis() > 1500).unwrap_or(true);
            if fresh {
                let mut order = self.session.order(self.session.active_space);
                order.sort_by_key(|t| std::cmp::Reverse((self.session.tabs.get(t).map(|x| x.last_active).unwrap_or(0), self.session.used_seq.get(t).copied().unwrap_or(0))));
                if let Some(a) = self.session.active_tab() {
                    order.retain(|t| *t != a);
                    order.insert(0, a);
                }
                self.mru_cycle = Some((order, 0, std::time::Instant::now()));
            }
            let Some((order, i, t)) = self.mru_cycle.as_mut() else { return };
            if order.len() < 2 {
                return;
            }
            let n = order.len() as i32;
            *i = ((*i as i32 + dir).rem_euclid(n)) as usize;
            *t = std::time::Instant::now();
            let next = order[*i];
            self.handle(Command::Activate { tab: next });
            return;
        }
        let order = self.session.order(self.session.active_space);
        if order.is_empty() {
            return;
        }
        let cur = self.session.active_tab().and_then(|a| order.iter().position(|t| *t == a)).unwrap_or(0) as i32;
        let n = order.len() as i32;
        let next = order[((cur + dir).rem_euclid(n)) as usize];
        self.handle(Command::Activate { tab: next });
    }

    fn focus_bar(&mut self, mode: &str) {
        let js = format!("__dw.focusBar({})", serde_json::to_string(mode).unwrap());
        // Thanh địa chỉ trên trang cũng gõ ở thanh lệnh nổi do thanh bên vẽ, nên bàn phím về thanh bên.
        self.bar_editing = true;
        self.focus_sidebar();
        self.ui_call(&js);
    }

    fn focus_window_foreground(&self) -> bool {
        if self.temp_ctx { return false; }
        let Some(w) = &self.window else { return false };
        #[cfg(windows)]
        {
            // Overlay Views có trạng thái activate riêng; HWND thật mới cho
            // biết phím đến cửa sổ Deskway này hay ứng dụng/cửa sổ khác.
            let root = raw_hwnd(w);
            root != 0 && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() as isize == root }
        }
        #[cfg(not(windows))]
        { w.is_active() != 0 }
    }

    // RequestFocus và BrowserHost.set_focus đều chọn WebView; đường Host
    // chạy ngay trên luồng UI, đường View được CEF gửi sang lượt sự kiện sau.
    fn focus_sidebar(&self) {
        if !self.focus_window_foreground() { return; }
        if let Some(sb) = &self.sidebar {
            sb.request_focus();
            if let Some(h) = sb.browser().and_then(|b| b.host()) {
                h.set_focus(1);
            }
        }
    }

    fn focus_bar_document(&self, focused: bool) {
        if !self.focus_window_foreground() {
            if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                eprintln!("[deskway-bar-focus] window={} skip foreground=false", self.cur_win);
            }
            return;
        }
        // CEF Views gọi WebView::RequestFocus ở cả hai API; nếu FocusManager
        // còn ghi nhận WebView cũ thì gọi lại cùng đích không tạo OnFocus.
        // Khi document báo mất focus, chuyển focus thật qua trang cùng cửa sổ
        // rồi về sidebar ngay trong một lượt UI, không chờ hay gõ lại chữ.
        if !focused {
            if let Some(t) = self.session.active_tab().filter(|t| {
                self.view_win.get(t).copied() == Some(self.cur_win) && !self.detached.contains_key(t)
            }) {
                if let Some(h) = self.browser(t).and_then(|b| b.host()) {
                    h.set_focus(1);
                }
            }
        }
        self.focus_sidebar();
        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
            eprintln!("[deskway-bar-focus] window={} document={} handoff={}", self.cur_win, focused, !focused);
        }
    }

    pub fn close_browser_tab(&mut self, browser: i32) {
        if let Some(t) = self.tab_of(browser) {
            self.close(t);
            self.schedule_push();
        }
    }

    fn close(&mut self, tab: TabId) {
        if let Some(u) = self.session.tabs.get(&tab).map(|t| t.url.clone()) {
            Self::print_preview_closed(&u);
        }
        self.put_to_sleep(tab);
        self.session.close_tab(tab);
        if self.session.active_tab().is_none() && self.session.current().items.is_empty() && self.session.current().pinned.is_empty() {
            // Không gian trống: mở tab mới để cửa sổ không trắng.
            self.session.open_tab(&newtab_url(), None, true);
        }
        self.show_active();
    }

    // ---------------- Lệnh từ thanh bên ----------------

    pub fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::Ready => {
                if let (Ok(dir), Some(s)) = (std::env::var("DESKWAY_SELFTEST"), crate::START.get()) {
                    let _ = std::fs::write(PathBuf::from(dir).join("ready.json"), format!("{{\"sidebar_ready_ms\": {}}}", s.elapsed().as_millis()));
                }
                crate::update::ui_ready();
                if let Some(m) = crate::update::last_failure() {
                    self.update_state["held"] = true.into();
                    self.ui_call(&format!("__dw.toast({})", serde_json::to_string(&m).unwrap_or_default()));
                }
                self.push_now()
            }
            Command::Activate { tab } => {
                if let Some((Some(w), _)) = self.detached.get(&tab) {
                    // Tab ở cửa sổ riêng: đưa cửa sổ đó lên trước.
                    w.activate();
                    w.bring_to_top();
                    return;
                }
                self.session.activate(tab);
                self.show_active();
                self.prewoken.remove(&tab);
                if self.thumb_pending.remove(&tab).is_some() {
                    // Rời tab khi đang chụp dở: trang về đúng cỡ trước khi người dùng nhìn thấy nó.
                    self.heal_scale(tab);
                }
                // Lúc đổi tab chỉ hiện trang mới; ảnh cho mặt bàn chụp sau, khi người dùng đã ở yên tab này.
                self.snap_when_idle();
            }
            Command::Detach { tab } => self.detach(tab),
            Command::Reattach { tab } => self.reattach(tab),
            Command::Close { tab } => self.close(tab),
            Command::ClearSpace => {
                let loose = self.session.loose_tabs(self.session.current().id);
                let blank = |sh: &Shell, t: &TabId| sh.session.tabs.get(t).map(|t| t.url.is_empty() || t.url == newtab_url()).unwrap_or(true);
                // Chỉ còn đúng trang trống đang mở: không có gì để dọn.
                if loose.is_empty() || (loose.len() == 1 && blank(self, &loose[0])) {
                    self.ui_call(&format!("__dw.toast({})", serde_json::to_string(tr("Không có tab lẻ nào để dọn")).unwrap_or_default()));
                    return;
                }
                // Đóng hết rồi mới hiện tab còn lại, để không đánh thức từng tab sắp bị đóng.
                for t in loose {
                    self.put_to_sleep(t);
                }
                let Some(c) = self.session.clear_loose() else { return };
                let n = c.tabs.len();
                let mut filler = None;
                if self.session.active_tab().is_none() && self.session.current().items.is_empty() && self.session.current().pinned.is_empty() {
                    filler = Some(self.session.open_tab(&newtab_url(), None, true));
                }
                self.cleared = Some((c, filler));
                self.show_active();
                self.schedule_push();
                self.ui_call(&format!("__dw.cleared({n})"));
            }
            Command::ClearUndo => {
                let Some((c, filler)) = self.cleared.take() else { return };
                let space = c.space;
                // Trang trống Deskway tự mở lúc dọn sạch: chưa dùng tới thì bỏ đi.
                let drop = filler.filter(|t| self.session.tabs.get(t).map(|t| t.url.is_empty() || t.url == newtab_url()).unwrap_or(false));
                if !self.session.undo_clear(c) {
                    return;
                }
                if let Some(t) = drop {
                    let (back, cur) = (self.session.space(space).and_then(|s| s.active), self.session.active_space);
                    self.put_to_sleep(t);
                    self.session.close_tab(t);
                    self.session.closed.retain(|x| x.id != t);
                    if let Some(s) = self.session.space_mut(space) {
                        s.active = back;
                    }
                    self.session.active_space = cur;
                }
                self.show_active();
                self.after_change();
            }
            Command::New { url, background, island } => {
                let u = url.map(|u| to_url(&u, &self.settings)).filter(|u| !u.is_empty()).unwrap_or_else(newtab_url);
                if handlers::is_web_store(&u) {
                    self.open_store(&u);
                    return;
                }
                let id = match island.and_then(|i| self.session.open_in_island(&u, i, !background)) {
                    Some(id) => id,
                    None => self.session.open_tab(&u, None, !background),
                };
                if background {
                    self.wake(id);
                }
                self.show_active();
            }
            Command::Go { text, new_tab } => {
                // Địa chỉ nội bộ gõ thẳng: mở trang của Deskway, không đem đi tìm kiếm.
                match text.trim().trim_end_matches('/').to_ascii_lowercase().as_str() {
                    SETTINGS_URL => return self.handle(Command::OpenSettings),
                    LIBRARY_URL => return self.handle(Command::OpenLibrary { section: "history".into() }),
                    ai::AI_URL => return self.open_internal(ai::AI_URL),
                    "deskway://desk" => return self.ui_call("openDesk()"),
                    "deskway://spaces" => return self.ui_call("openOverview()"),
                    _ => {}
                }
                let u = to_url(&text, &self.settings);
                if u.is_empty() {
                    return;
                }
                // Cửa hàng Chrome: mở thẳng ở cửa sổ kiểu Chrome (cài tiện ích chỉ chạy ở đó).
                if handlers::is_web_store(&u) {
                    self.open_store(&u);
                    return;
                }
                match (new_tab, self.active_browser()) {
                    (false, Some(b)) => {
                        if let Some(f) = b.main_frame() {
                            f.load_url(Some(&cs(&u)));
                        }
                        if let Some(t) = self.session.active_tab().and_then(|a| self.session.tabs.get_mut(&a)) {
                            t.pending_url = u.clone();
                            t.loading = true;
                        }
                        self.schedule_push();
                        if let Some(v) = self.session.active_tab().and_then(|t| self.live.get(&t)) {
                            v.request_focus();
                        }
                    }
                    _ => {
                        self.session.open_tab(&u, None, true);
                        self.show_active();
                    }
                }
            }
            Command::Back => {
                let active = self.session.active_tab();
                let op = active.and_then(|a| self.session.tabs.get(&a)).and_then(|t| t.opener);
                if let (Some(a), Some(op)) = (active, op) {
                    // Như Zen: tab mở từ một liên kết, Lùi hết trang thì đóng và quay về tab đã mở nó.
                    // Cùng điều kiện với nút Lùi sáng (protocol::back_closes_tab).
                    if protocol::back_closes_tab(&self.session, a, self.settings.close_on_back) {
                        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                            eprintln!("[deskway-back] hết trang, đóng tab {a}, về tab {op}");
                        }
                        self.handle(Command::Close { tab: a });
                        self.handle(Command::Activate { tab: op });
                        return;
                    }
                }
                if let Some(b) = self.active_browser() {
                    b.go_back()
                }
            }
            Command::Forward => {
                if let Some(b) = self.active_browser() {
                    b.go_forward()
                }
            }
            Command::Reload => {
                if let Some(b) = self.active_browser() {
                    b.reload()
                }
            }
            Command::Stop => {
                if let Some(b) = self.active_browser() {
                    b.stop_load()
                }
            }
            Command::Pin { tab, on } => {
                self.session.pin(tab, on);
                self.after_change();
            }
            Command::PinUrl { tab, reset } => {
                if let Some(t) = self.session.tabs.get_mut(&tab) {
                    if reset {
                        let u = t.pin_url.clone();
                        if !u.is_empty() && u != t.url {
                            if self.live.contains_key(&tab) {
                                if let Some(f) = self.browser(tab).and_then(|b| b.main_frame()) {
                                    f.load_url(Some(&cs(&u)));
                                }
                            } else {
                                t.url = u;
                            }
                        }
                    } else {
                        t.pin_url = t.url.clone();
                        self.ui_call(&format!("__dw.toast({})", serde_json::to_string(tr("Đã đặt trang này làm trang ghim")).unwrap_or_default()));
                    }
                }
                self.after_change();
            }
            Command::SharePage { tab } => {
                let Some(t) = self.session.tabs.get(&tab) else { return };
                if !t.url.starts_with("http") {
                    return;
                }
                let (title, url) = (t.title.clone(), t.url.clone());
                let hwnd = self.window.as_ref().map(|w| raw_hwnd(w)).unwrap_or(0);
                if let Err(e) = crate::share::share(hwnd, &title, &url) {
                    // Không mở được bảng Chia sẻ: chép địa chỉ để dán.
                    self.ui_call(&format!("__dw.copy({})", serde_json::to_string(&url).unwrap_or_default()));
                    let msg = trf("Không mở được bảng Chia sẻ ({e}). Đã chép địa chỉ trang", &[("e", &e.to_string())]);
                    self.ui_call(&format!("__dw.toast({})", serde_json::to_string(&msg).unwrap_or_default()));
                }
            }
            Command::Share { tab, on } => {
                let before = self.session.profile_of(tab);
                if on && !self.session.is_pinned(tab) {
                    self.session.pin(tab, true);
                }
                self.session.share(tab, on);
                if self.session.profile_of(tab) != before && self.live.contains_key(&tab) {
                    // Essentials dùng chung luôn ở đăng nhập chung: mở lại tab trong hồ sơ đó.
                    self.put_to_sleep(tab);
                }
                self.show_active();
            }
            Command::Move { tab, space, target } => {
                let was_active = self.session.active_tab() == Some(tab);
                let before = self.session.profile_of(tab);
                self.session.move_tab(tab, space, target);
                if self.session.profile_of(tab) != before && self.live.contains_key(&tab) {
                    // Sang không gian dùng đăng nhập khác: mở lại tab trong hồ sơ mới.
                    self.put_to_sleep(tab);
                }
                if was_active && space != self.session.active_space {
                    // Kéo tab đang mở sang không gian khác: đi theo nó.
                    self.session.activate(tab);
                }
                self.show_active();
            }
            Command::Group { tabs, name } => {
                self.session.group(&tabs, &name);
                self.after_change();
            }
            Command::Ungroup { island } => {
                self.session.ungroup(island);
                self.after_change();
            }
            Command::RenameIsland { island, name } => {
                if let Some(i) = self.session.island_mut(island) {
                    i.name = name.chars().take(40).collect();
                }
                self.after_change();
            }
            Command::ColorIsland { island, color } => {
                if crate::model::ISLAND_COLORS.contains(&color.as_str()) {
                    if let Some(i) = self.session.island_mut(island) {
                        i.color = color;
                    }
                }
                self.after_change();
            }
            Command::Collapse { island, collapsed } => {
                if let Some(i) = self.session.island_mut(island) {
                    i.collapsed = collapsed;
                }
                self.after_change();
            }
            Command::CloseIsland { island } => {
                for t in island_tree_tabs(&self.session, island) {
                    self.put_to_sleep(t);
                    self.session.close_tab(t);
                }
                if self.session.active_tab().is_none() {
                    self.session.open_tab(&newtab_url(), None, true);
                }
                self.show_active();
            }
            Command::Split { tab } => {
                if split_is_full(&self.split, tab) {
                    self.ui_call(&format!("__dw.toast&&__dw.toast({})", serde_json::to_string(tr("Chia màn hình tối đa 4 trang")).unwrap_or_default()));
                    return;
                }
                let active = self.session.active_tab();
                if active.map(|a| self.split.contains(&a)).unwrap_or(false) && !self.split.contains(&tab) && self.split.len() < 4 {
                    // Đang chia màn hình: thêm một ô (tối đa 4), như kéo thêm tab vào nhóm chia của Zen.
                    self.split.push(tab);
                    if self.split.len() >= 3 && self.split_mode == 0 {
                        self.split_mode = 2;
                    }
                    self.session.activate(tab);
                } else {
                    let partner = match active {
                        Some(a) if a != tab => Some(a),
                        _ => {
                            // Chia đôi với tab kế tiếp trong danh sách.
                            let order = self.session.order(self.session.active_space);
                            let i = order.iter().position(|t| *t == tab).unwrap_or(0);
                            order.get(i + 1).or(order.get(i.wrapping_sub(1))).copied()
                        }
                    };
                    if let Some(p) = partner {
                        self.split = vec![p, tab];
                        self.session.activate(tab);
                    }
                }
                self.show_active();
            }
            Command::SplitMode { mode } => {
                let mode = mode.min(2);
                if self.split.is_empty() {
                    // Chưa chia: lấy tab đang xem và các tab kế tiếp (lưới 4 ô, cột hay hàng 2 ô).
                    if let Some(a) = self.session.active_tab() {
                        let order = self.session.order(self.session.active_space);
                        let i = order.iter().position(|t| *t == a).unwrap_or(0);
                        let want = if mode == 2 { 4 } else { 2 };
                        let mut v = vec![a];
                        v.extend(order.iter().skip(i + 1).copied().take(want - 1));
                        if v.len() < want {
                            v.extend(order.iter().take(i).rev().copied().take(want - v.len()));
                        }
                        if v.len() >= 2 {
                            self.split = v;
                        }
                    }
                }
                self.split_mode = mode;
                self.show_active();
            }
            Command::SplitSwap { a, b } => {
                let (ia, ib) = (self.split.iter().position(|t| *t == a), self.split.iter().position(|t| *t == b));
                match (ia, ib) {
                    (Some(i), Some(j)) => self.split.swap(i, j),
                    (None, Some(j)) if self.session.tabs.contains_key(&a) && !self.detached.contains_key(&a) => {
                        self.split[j] = a;
                        self.session.activate(a);
                    }
                    _ => return,
                }
                self.show_active();
            }
            Command::SplitMove { tab, by } => {
                if let Some(i) = self.split.iter().position(|t| *t == tab) {
                    let n = self.split.len() as i32;
                    let j = ((i as i32 + by) % n + n) % n;
                    self.split.swap(i, j as usize);
                    self.show_active();
                }
            }
            Command::TabDragStart { tab } => {
                if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                    eprintln!("[deskway-drag] bắt đầu kéo tab {tab}");
                }
                crate::trace_input::note("keo tab bat dau");
                handlers::TAB_DRAGGING.store(true, std::sync::atomic::Ordering::Relaxed);
                // Xoá dấu "vừa bấm Esc" còn sót từ trước khi bắt đầu kéo.
                let _ = esc_down();
                let running = self.tab_drag.is_some();
                self.tab_drag = Some((tab, false, None));
                if !running {
                    post_ui_delayed(30, || defer(|sh| sh.drag_tick()));
                }
            }
            Command::TabDragEnd { tab, inside } => {
                let esc = self.tab_drag.as_ref().map(|(_, e, _)| *e).unwrap_or(false) || esc_down() || mouse_held();
                self.tab_drag = None;
                handlers::TAB_DRAGGING.store(false, std::sync::atomic::Ordering::Relaxed);
                if let Some((oc, _, _)) = self.drag_preview.take() {
                    oc.destroy();
                }
                let zone = self.drag_zone();
                if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                    eprintln!("[deskway-drag] thả tab {tab}: inside={inside} esc={esc} vùng={:?}", zone.as_ref().map(|(e, _)| *e));
                }
                crate::trace_input::note(&format!("keo tab tha inside={inside} esc={esc} vung={:?}", zone.as_ref().map(|(e, _)| *e)));
                if !inside && !esc {
                    if let Some((edge, _)) = zone {
                        self.drop_tab_split(tab, edge);
                    }
                }
            }
            Command::SplitRatio { x, y, done } => {
                let v = self.visible_tabs();
                let Some(ct) = self.content.clone() else { return };
                if let [a, b] = v[..] {
                    let c = View::from(&ct).bounds_in_screen();
                    let all = reserved_pane_rects(1, 0, c.width, c.height, self.settings.sidebar_right, 0.5, self.panel_reserve())[0].clone();
                    // Con trỏ ở giữa vách.
                    let (at, len) = if self.split_mode == 1 { (y - c.y - all.y, all.height) } else { (x - c.x - all.x, all.width) };
                    let free = (len - CARD_GAP).max(1);
                    let lo = MIN_PANE.min(free / 2) as f32 / free as f32;
                    self.split_ratio = (((at - CARD_GAP / 2) as f32 / free as f32).clamp(lo, 1.0 - lo), a, b);
                    self.layout_split(&v);
                }
                if done {
                    self.focus_back(false);
                }
            }
            Command::SplitEven => {
                self.split_ratio = (0.5, 0, 0);
                let v = self.visible_tabs();
                self.layout_split(&v);
                self.focus_back(false);
            }
            Command::SplitKeepSidebar => {
                self.split_keep = true;
                self.peek = false;
                let v = self.visible_tabs();
                self.update_split_fold(&v);
                self.schedule_push();
            }
            Command::SplitRemove { tab } => {
                self.split.retain(|t| *t != tab);
                if self.split.len() < 2 {
                    self.split.clear();
                }
                self.show_active();
            }
            Command::KeysCapture { on } => {
                if on != self.keys_capture {
                    self.pane_controls_reset();
                    self.keys_capture = on;
                    if let Some(w) = self.window.clone() {
                        w.remove_all_accelerators();
                        if !on {
                            self.register_accelerators(&w);
                        }
                    }
                }
            }
            Command::Unsplit => {
                self.split.clear();
                self.show_active();
            }
            Command::Sleep { tab } => {
                if Some(tab) != self.session.active_tab() {
                    self.put_to_sleep(tab);
                }
                self.after_change();
            }
            Command::KeepAwake { tab, on } => {
                if let Some(t) = self.session.tabs.get_mut(&tab) {
                    t.keep_awake = on;
                }
                self.after_change();
            }
            Command::Mute { tab, on } => {
                if let Some(h) = self.browser(tab).and_then(|b| b.host()) {
                    h.set_audio_muted(on as i32);
                }
                if let Some(t) = self.session.tabs.get_mut(&tab) {
                    t.muted = on;
                }
                self.after_change();
            }
            Command::UpdateCheck => self.check_update(true),
            Command::UpdateRestart => {
                let feed = crate::update::feed_for(&self.settings.update_url, &self.settings.update_channel);
                if crate::update::pending_for(&crate::update::install_dir(), &feed).is_some() {
                    crate::RESTART_AFTER_EXIT.store(true, std::sync::atomic::Ordering::SeqCst);
                    self.save_now();
                    if let Some(w) = &self.window {
                        w.close();
                    }
                }
            }
            Command::Zap { tab } => {
                self.handle(Command::Activate { tab });
                if let Some(b) = self.browser(tab) {
                    crate::handlers::zapping().lock().unwrap().insert(b.identifier());
                    self.zap_picked.insert(b.identifier(), 0);
                    if let Some(f) = b.main_frame() {
                        f.execute_java_script(Some(&cs(crate::ui::ZAP_JS)), Some(&cs("deskway://zap")), 0);
                    }
                    if let Some(h) = b.host() { h.set_focus(1); }
                }
            }
            Command::Boost { host, boost } => {
                let h = host.trim_start_matches("www.").to_string();
                if h.is_empty() { return; }
                match boost {
                    Some(b) if !b.is_empty() => { self.settings.boosts.insert(h.clone(), b); }
                    _ => { self.settings.boosts.remove(&h); }
                }
                crate::set_settings_global(self.settings.clone());
                self.settings.save(&profile());
                // Áp ngay lên mọi tab đang mở của trang này, không cần tải lại.
                let css = self.settings.boost_css(&h).unwrap_or_default();
                let js = crate::handlers::boost_js(&css);
                let ids: Vec<TabId> = self.session.tabs.iter()
                    .filter(|(_, t)| crate::model::host_of(&t.url).trim_start_matches("www.") == h)
                    .map(|(id, _)| *id).collect();
                for id in ids {
                    if let Some(f) = self.browser(id).and_then(|b| b.main_frame()) {
                        f.execute_java_script(Some(&cs(&js)), Some(&cs("deskway://boost")), 0);
                    }
                }
                self.after_change();
            }
            Command::Thumb { tab } => {
                let img = self.thumbs.get(&tab).cloned()
                    .or_else(|| std::fs::read_to_string(profile().join("thumbs").join(format!("{tab}.b64"))).ok())
                    .unwrap_or_default();
                if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                    eprintln!("[deskway-thumb] xin ảnh tab {tab}: {} byte", img.len());
                }
                self.ui_call(&format!("__dw.thumb({tab},{})", serde_json::to_string(&img).unwrap_or_default()));
            }
            Command::NewWindow { space } => self.open_window(space),
            Command::CloseWindow { win } => {
                let w = win.unwrap_or(self.cur_win);
                if w == 0 {
                    let main = if self.cur_win == 0 { self.window.clone() } else { self.wins.iter().find(|(id, _)| *id == 0).and_then(|(_, c)| c.window.clone()) };
                    if let Some(m) = main { m.close(); }
                } else {
                    self.close_window(w);
                }
            }
            Command::FocusWindow { win } => {
                self.focus_window(win);
                if let Some(w) = &self.window { w.activate(); }
            }
            Command::IslandParent { island, parent } => {
                if !self.session.set_island_parent(island, parent) {
                    self.ui_call(&format!("__dw.toast({})", serde_json::to_string(tr("Chỉ lồng được một tầng: đảo con không chứa đảo khác")).unwrap_or_default()));
                }
                self.after_change();
            }
            Command::IslandChild { island } => {
                let id = self.session.open_tab(&newtab_url(), None, true);
                if let Some(child) = self.session.group(&[id], tr("Đảo con")) {
                    self.session.set_island_parent(child, Some(island));
                }
                self.show_active();
            }
            Command::FeedNew { url } => self.feed_fetch(None, url.trim().to_string()),
            Command::FeedSet { island, url } => {
                let url = url.trim().to_string();
                if let Some(i) = self.session.island_mut(island) {
                    i.feed = url.clone();
                }
                self.after_change();
                if !url.is_empty() {
                    self.feed_fetch(Some(island), url);
                }
            }
            Command::SitePermForget { origin } => {
                // Chromium cũng nhớ riêng: phải trả về "hỏi lại" ở đó nữa, không thì "Quên" không có tác dụng.
                if let Some((a, d)) = self.settings.site_permissions.remove(&origin) {
                    let profs: Vec<String> = std::iter::once(String::new()).chain(self.contexts.keys().cloned()).collect();
                    for p in profs {
                        self.reset_permission(&p, &origin, a | d);
                    }
                }
                crate::set_settings_global(self.settings.clone());
                self.settings.save(&profile());
                self.after_change();
            }
            Command::SiteClearCookies { tab, url, profile } => {
                // Thẻ thông tin trang gửi tab + URL đã hiện lúc người dùng xác nhận.
                // Nếu chuyển tab/cửa sổ/trang thì bỏ lệnh; không lấy hồ sơ của không gian hiện tại.
                if self.session.active_tab() != Some(tab)
                    || self.session.profile_of(tab) != profile
                    || self.view_win.get(&tab).copied() != Some(self.cur_win) {
                    return;
                }
                let Some(b) = self.browser(tab) else { return };
                // Nếu hồ sơ vừa đổi mà browser cũ chưa đóng thì từ chối, không xoá nhầm.
                if self.permission_profile(&b).as_deref() != Some(profile.as_str()) { return; }
                let Some(f) = b.main_frame() else { return };
                let actual = crate::tasks::s(&f.url());
                let Ok(requested) = url::Url::parse(&url) else { return };
                let Ok(actual_url) = url::Url::parse(&actual) else { return };
                if !matches!(requested.scheme(), "http" | "https") || requested.host_str().is_none()
                    || requested.origin() != actual_url.origin() {
                    return;
                }
                // Chính BrowserHost biết context thật, kể cả tab ghim dùng chung hoặc tab riêng tư.
                let manager = b.host().and_then(|h| h.request_context()).and_then(|c| c.cookie_manager(None));
                let ok = manager.is_some_and(|m| {
                    let mut cb = SiteCookiesDeleted::new(self.cur_win);
                    m.delete_cookies(Some(&cs(&actual)), None, Some(&mut cb)) != 0
                });
                if !ok {
                    self.toast(tr("Không xoá được cookie của trang này"));
                }
            }
            Command::Unzap { host } => {
                self.settings.zapped.remove(&host);
                crate::set_settings_global(self.settings.clone());
                self.settings.save(&profile());
                if let Some(b) = self.session.active_tab().and_then(|t| self.browser(t)) {
                    b.reload();
                }
                self.schedule_push();
            }
            Command::Duplicate { tab } => {
                if self.session.duplicate_tab(tab).is_some() {
                    self.show_active();
                }
            }
            Command::ReopenClosed => {
                // Vừa Dọn xong thì mở lại cả đợt về chỗ cũ, không phải từng tab một.
                if self.cleared.as_ref().map(|(c, _)| c.tabs.last().map(|t| t.id) == self.session.closed.last().map(|t| t.id)).unwrap_or(false) {
                    self.handle(Command::ClearUndo);
                    self.ui_call("__dw.cleared(0)");
                    return;
                }
                if self.session.reopen_closed().is_some() {
                    self.show_active();
                }
            }
            Command::SpaceSwitch { space } => {
                let locked = self.session.space(space).map(|s| s.locked).unwrap_or(false);
                if locked && !self.unlocked.contains(&space) {
                    self.hello_then(space, None);
                    return;
                }
                if self.session.space(space).is_some() {
                    self.session.active_space = space;
                    if self.session.active_tab().is_none() {
                        let first = self.session.order(space).first().copied();
                        match first {
                            Some(t) => self.session.activate(t),
                            None => {
                                self.session.open_tab(&newtab_url(), None, true);
                            }
                        }
                    }
                    self.show_active();
                }
            }
            Command::SpaceLock { space, on } => {
                if on {
                    std::thread::spawn(move || {
                        let ok = crate::hello::available();
                        defer(move |sh| {
                            if !ok {
                                sh.ui_call(&format!("__dw.toast({})", serde_json::to_string(tr("Máy chưa cài Windows Hello (mã PIN, vân tay hoặc khuôn mặt). Cài trong Cài đặt Windows > Tài khoản > Tuỳ chọn đăng nhập")).unwrap_or_default()));
                                return;
                            }
                            if let Some(s) = sh.session.spaces.iter_mut().find(|s| s.id == space) {
                                s.locked = true;
                            }
                            sh.unlocked.insert(space);
                            sh.after_change();
                            sh.ui_call(&format!("__dw.toast({})", serde_json::to_string(tr("Đã khoá không gian bằng Windows Hello")).unwrap_or_default()));
                        });
                    });
                } else {
                    // Bỏ khoá cũng phải xác nhận.
                    self.hello_then(space, Some(false));
                }
            }
            Command::SpaceAdd { name, icon, color } => {
                let id = self.session.add_space(&name, &icon, &color);
                self.handle(Command::SpaceSwitch { space: id });
            }
            Command::MoveAll { from, to } => {
                let before: Vec<(TabId, String)> = self.session.own_order(from).into_iter().map(|t| (t, self.session.profile_of(t))).collect();
                self.session.move_all(from, to);
                for (t, p) in before {
                    if self.session.profile_of(t) != p && self.live.contains_key(&t) {
                        // Sang không gian dùng đăng nhập khác: mở lại tab trong hồ sơ mới.
                        self.put_to_sleep(t);
                    }
                }
                self.session.active_space = to;
                if self.session.active_tab().is_none() {
                    if let Some(t) = self.session.own_order(to).last().copied() {
                        self.session.activate(t);
                    }
                }
                self.show_active();
            }
            Command::SpaceEdit { space, name, icon, color } => {
                if let Some(sp) = self.session.space_mut(space) {
                    sp.name = name;
                    sp.icon = icon.chars().take(16).collect();
                    sp.color = color;
                }
                self.after_change();
            }
            Command::SpaceProfile { space, own } => {
                let tabs = self.session.order(space);
                if let Some(sp) = self.session.space_mut(space) {
                    if sp.profile == "private" {
                        return;
                    }
                    sp.profile = if own { format!("kg{space}") } else { String::new() };
                }
                // Mở lại các tab đang chạy trong hồ sơ mới.
                for t in tabs {
                    if self.live.contains_key(&t) {
                        self.put_to_sleep(t);
                    }
                }
                self.show_active();
            }
            Command::SpacePrivate => {
                if let Some(sp) = self.session.spaces.iter().find(|s| s.profile == "private").map(|s| s.id) {
                    self.handle(Command::SpaceSwitch { space: sp });
                    return;
                }
                let id = self.session.add_space(tr("Riêng tư"), "private", "violet");
                if let Some(sp) = self.session.space_mut(id) {
                    sp.profile = "private".into();
                }
                self.handle(Command::SpaceSwitch { space: id });
            }
            Command::SpaceRemove { space } => {
                if self.session.space(space).map(|s| s.profile == "private").unwrap_or(false) {
                    // Đóng không gian riêng tư thì bỏ luôn cookie của nó.
                    self.contexts.remove("private");
                }
                for t in self.session.order(space) {
                    self.put_to_sleep(t);
                }
                self.session.remove_space(space);
                let cur = self.session.active_space;
                self.handle(Command::SpaceSwitch { space: cur });
            }
            Command::SiteAdblock { on } => {
                let host = self.active_host();
                if !host.is_empty() {
                    self.settings.allow_sites.retain(|h| h != &host);
                    if !on {
                        self.settings.allow_sites.push(host);
                    }
                    crate::blocker::set_allowlist(self.settings.allow_sites.clone());
                    self.settings.save(&profile());
                    if let Some(b) = self.active_browser() {
                        b.reload();
                    }
                }
                self.schedule_push();
            }
            Command::FeatureHintSeen { .. } => {}, // Chỉ nhận từ đúng sidebar trong handle_from.
            Command::Settings { patch } => {
                let before = self.settings.clone();
                self.settings.patch(&patch);
                crate::blocker::set_enabled(self.settings.adblock);
                apply_safety(&self.settings);
                if before.launch_on_login != self.settings.launch_on_login {
                    if let Err(e) = crate::default_browser::set_launch_on_login(self.settings.launch_on_login) {
                        self.ui_call(&format!("__dw.toast({})", serde_json::to_string(&trf("Không đặt được mở cùng Windows: {e}", &[("e", &e.to_string())])).unwrap_or_default()));
                    }
                }
                if before.update_channel != self.settings.update_channel {
                    // Đổi kênh: xem ngay kênh mới có gì.
                    crate::set_settings_global(self.settings.clone());
                    self.check_update(true);
                }
                if before.compact != self.settings.compact || before.sidebar_icons != self.settings.sidebar_icons || before.sidebar_width != self.settings.sidebar_width || before.split_fold != self.settings.split_fold {
                    let v = self.visible_tabs();
                    self.update_split_fold(&v);
                    self.apply_sidebar_width();
                }
                if before.bar_top != self.settings.bar_top {
                    self.layout_sidebar();
                    self.apply_top_inset();
                }
                if before.sidebar_right != self.settings.sidebar_right {
                    if let Some(w) = self.window.clone() {
                        self.apply_sidebar_side(&w);
                    }
                    let id = self.sidebar.as_ref().and_then(|v| v.browser()).map(|b| b.identifier()).unwrap_or(-1);
                    let r = self.drag_regions.clone();
                    self.set_drag_regions(id, r);
                }
                if before.look != self.settings.look {
                    // Ảnh vùng thả thuộc theme cũ thì bỏ; góc bo và viền trang đặt lại ở mọi cửa sổ.
                    if let Some((oc, _, _)) = self.drag_preview.take() {
                        oc.destroy();
                    }
                    self.layout_panel();
                    self.regrid();
                    self.glass_forget_all();
                }
                if before.keys != self.settings.keys {
                    self.pane_controls_reset();
                    for (_, c) in &self.wins {
                        if let Some(w) = &c.window {
                            w.remove_all_accelerators();
                            self.register_accelerators(w);
                        }
                    }
                    if let Some(w) = self.window.clone() {
                        w.remove_all_accelerators();
                        self.register_accelerators(&w);
                        if self.peek_view.is_some() {
                            w.set_accelerator(acc::PEEK_CLOSE, 0x1B, 0, 0, 0, 1);
                            w.set_accelerator(acc::PEEK_EXPAND, 0x4F, 0, 1, 0, 1);
                        }
                    }
                }
                if before.allow_sites != self.settings.allow_sites {
                    crate::blocker::set_allowlist(self.settings.allow_sites.clone());
                }
                if before.lists != self.settings.lists {
                    crate::blocker::load_in_background(profile(), self.settings.lists.clone());
                }
                crate::set_settings_global(self.settings.clone());
                // Trang đang mở đọc phím xem nhanh và công tắc vuốt từ cấu hình riêng: gửi lại khi đổi,
                // không thì Alt/Ctrl+bấm vẫn đi đường cũ (tải trang, mở tab nền) cho tới khi tải lại trang.
                if crate::settings::page_config_changed(&before, &self.settings) {
                    self.refresh_page_config();
                }
                self.settings.save(&profile());
                self.schedule_push();
            }
            Command::Window { action } => {
                if let Some(w) = &self.window {
                    match action.as_str() {
                        "minimize" => w.minimize(),
                        "maximize" => {
                            if w.is_maximized() != 0 {
                                w.restore()
                            } else {
                                w.maximize()
                            }
                        }
                        "close" => w.close(),
                        _ => {}
                    }
                }
                self.schedule_push();
            }
            Command::Suggest { q } => {
                let win = self.cur_win;
                let v = protocol::suggest(&self.session, &self.unlocked, &q);
                self.with_win_pub(win, &format!("__dw.suggestions({v})"));
                // Gợi ý của bộ máy tìm kiếm: không gửi khi gõ địa chỉ, khi ở không gian riêng tư hay đã tắt.
                let t = q.trim().to_string();
                let looks_url = t.starts_with('@') || t.contains("://") || (!t.contains(' ') && t.contains('.'));
                let private = self.session.current().profile == "private";
                if self.settings.search_suggestions && !private && t.chars().count() >= 2 && t.len() <= 200 && !looks_url {
                    let engine = self.settings.search.clone();
                    std::thread::spawn(move || {
                        let list = crate::update::search_suggestions(&engine, &t);
                        if list.is_empty() {
                            return;
                        }
                        let js = format!("__dw.engineSuggest({},{})", serde_json::to_string(&t).unwrap_or_default(), serde_json::to_string(&list).unwrap_or_default());
                        post_ui(move || defer(move |sh| sh.with_win_pub(win, &js)));
                    });
                }
            }
            Command::Reader => {
                if let Some(f) = self.active_browser().and_then(|b| b.main_frame()) {
                    f.execute_java_script(Some(&cs(include_str!("../assets/reader.js"))), Some(&cs("deskway://reader")), 0);
                }
            }
            Command::Screenshot => {
                // Bảng web đang phủ trang thì chụp bảng đang thấy; không có trang nào
                // chụp được (tab đang ngủ, chưa có tab) thì báo lỗi, không im lặng.
                let panel = self.panel_open.and_then(|i| self.panels.get(&i)).and_then(|(v, _)| v.browser());
                match panel.or_else(|| self.active_browser()) {
                    Some(b) => {
                        let page = b.main_frame().map(|f| crate::tasks::s(&f.url())).unwrap_or_default();
                        let page = if page.is_empty() {
                            self.session.active_tab().and_then(|t| self.session.tabs.get(&t)).map(|t| t.url.clone()).unwrap_or_default()
                        } else {
                            page
                        };
                        self.start_screenshot(b.identifier(), &page);
                    }
                    None => self.screenshot_failed("no-active-page"),
                }
            }
            Command::DevTools => {
                if let Some(h) = self.active_browser().and_then(|b| b.host()) {
                    let info = WindowInfo::default();
                    let settings = BrowserSettings::default();
                    h.show_dev_tools(Some(&info), None, Some(&settings), None);
                }
            }
            Command::Extensions => handlers::open_chrome_window("chrome://extensions"),
            Command::WebStore => handlers::open_chrome_window("https://chromewebstore.google.com/"),
            Command::ExtensionList => self.push_extensions(),
            Command::ExtPin { id, on } => {
                self.settings.ext_pins.insert(id, on);
                self.settings.save(&profile());
                self.push_extensions();
            }
            Command::ExtPage { id } => handlers::open_chrome_window(&format!("chrome://extensions/?id={id}")),
            Command::ExtensionPopup { id } => {
                let dir = profile().join("User Data").join("Default");
                if let Some(e) = crate::import::installed_extensions(&dir).into_iter().find(|e| e.id == id) {
                    if !e.popup.is_empty() {
                        handlers::open_chrome_window(&format!("chrome-extension://{}/{}", e.id, e.popup));
                    } else {
                        handlers::open_chrome_window(&format!("chrome://extensions/?id={}", e.id));
                    }
                }
            }
            Command::Zoom { dir } => {
                if let Some(h) = self.zoom_target().and_then(|b| b.host()) {
                    // Các mức như Chrome (25% đến 500%), để số phần trăm tròn.
                    let pct = zoom_pct(h.zoom_level());
                    let next = match dir {
                        0 => 100,
                        d if d > 0 => ZOOM_STEPS.iter().copied().find(|p| *p > pct).unwrap_or(500),
                        _ => ZOOM_STEPS.iter().rev().copied().find(|p| *p < pct).unwrap_or(25),
                    };
                    h.set_zoom_level(zoom_level_of(next));
                    self.last_zoom = Some(next);
                    self.schedule_push();
                    self.ui_call(&format!("__dw.zoomFlash&&__dw.zoomFlash({next})"));
                }
            }
            Command::ImportScan => {
                std::thread::spawn(|| {
                    let found = crate::import::scan();
                    let list: Vec<serde_json::Value> = found
                        .iter()
                        .map(|s| serde_json::json!({"id": s.id, "name": s.name, "kind": s.kind, "path": s.profile.display().to_string()}))
                        .collect();
                    let v = serde_json::Value::Array(list);
                    post_ui(move || defer(move |sh| sh.ui_call(&format!("__dw.importers({v})"))));
                });
            }
            Command::Import { source } => {
                std::thread::spawn(move || {
                    let Some(src) = crate::import::scan().into_iter().find(|s| s.id == source) else { return };
                    let imp = crate::import::import(&src);
                    post_ui(move || {
                        defer(move |sh| {
                            let sum = sh.session.apply_import(&imp);
                            let report = serde_json::json!({
                                "source": imp.source, "summary": sum, "notes": imp.notes,
                                "extensions": imp.extensions, "report": imp.report,
                            });
                            sh.ui_call(&format!("__dw.imported({report})"));
                            sh.after_change();
                        })
                    });
                });
            }
            Command::PasswordsImport { .. } => {}, // Chỉ qua handle_from với browser nguồn.
            Command::SidebarResize { px } => {
                if std::env::var_os("DESKWAY_SELFTEST").is_some() || std::env::var_os("DESKWAY_LOG_UI").is_some() {
                    eprintln!("[deskway-resize] {px}");
                }
                if !self.settings.compact && !self.icons_only() && px > 0 {
                    let px = px.clamp(200, 420);
                    handlers::set_sidebar_width(px);
                    handlers::set_slot_width(px);
                    if let Some(w) = &self.window {
                        w.invalidate_layout();
                        w.layout();
                    }
                    self.layout_sidebar();
                }
            }
            Command::OpenSettings => self.open_settings(),
            Command::TranslateClear => self.translation_clear(),
            // Thẻ được kiểm tra ở handle_from; tin worker chỉ đến client dịch riêng.
            Command::TranslateConsent { .. } | Command::TranslateChunk { .. } |
            Command::TranslateWorkerReady { .. } | Command::TranslateResult { .. } | Command::TranslateError { .. } => {},
            Command::Ai { op, data } => self.ai_command(op, data),
            Command::Desk { on } => {
                if on != self.desk {
                    self.desk = on;
                    if on {
                        // Ảnh mới nhất của tab đang xem, để tờ của nó trên bàn đúng như trang.
                        self.snap_active();
                        if let Some(sb) = &self.sidebar {
                            sb.request_focus();
                        }
                    }
                    self.layout_sidebar();
                    if self.settings.look == "calm" { let v = self.visible_tabs(); self.place_panes(&v); }
                    if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                        eprintln!("[deskway-desk] {on}");
                    }
                }
            }
            Command::Pop { name, show, rel, x, y, w, h, focus, kb } => {
                let Some(win) = self.window.clone() else { return };
                let size = win.size();
                let base = if rel == "top" {
                    self.pops.iter().find(|p| p.name == "dw-top").map(|p| p.ctrl.bounds()).map(|b| (b.x, b.y)).unwrap_or((0, 0))
                } else {
                    self.sidebar_ctrl.as_ref().map(|c| c.bounds()).map(|b| (b.x, b.y)).unwrap_or((0, 0))
                };
                let Some(i) = self.pops.iter().position(|p| p.name == name) else { return };
                let was_shown = self.pops[i].shown;
                self.pops[i].shown = show;
                self.pops[i].focus_requested = show && focus;
                if name == "dw-top" {
                    self.layout_top();
                    self.apply_top_inset();
                } else if name == "dw-div" {
                    let v = self.visible_tabs();
                    self.place_div(&v);
                } else if is_panel_header(&name) {
                    self.layout_panel();
                } else if !show {
                    self.pops[i].ctrl.set_visible(0);
                } else {
                    let (pw, ph) = (w.clamp(40, size.width.max(40)), h.clamp(24, size.height.max(24)));
                    let px = (base.0 + x).clamp(0, (size.width - pw).max(0));
                    let py = (base.1 + y).clamp(0, (size.height - ph).max(0));
                    let p = &self.pops[i];
                    p.ctrl.set_bounds(Some(&Rect { x: px, y: py, width: pw, height: ph }));
                    if p.ctrl.is_visible() == 0 {
                        p.ctrl.set_visible(1);
                    }
                    self.schedule_glass();
                }
                // Thẻ vừa hiện, vừa ẩn hay đổi cỡ: viền trang đang tập trung có thể phải tránh ra hoặc trở lại.
                if (show || was_shown) && name != "dw-top" && name != "dw-div" && self.settings.look == "calm" && self.split.len() > 1 {
                    let v = self.visible_tabs();
                    self.place_corners(&v);
                }
                if is_panel_header(&name) {
                    if show && !was_shown && self.cur_win == 0 && !self.temp_ctx && self.settings.look == "calm" {
                        if let Some((view, ctrl)) = self.panel_open.and_then(|i| self.panels.get(&i)) {
                            if ctrl.is_visible() != 0 { view.request_focus(); }
                        }
                    }
                } else if show && focus && !self.temp_ctx {
                    self.pops[i].view.request_focus();
                } else if show && !was_shown {
                    // Hiện một lớp nổi có thể giành bàn phím: trả về chỗ người dùng đang gõ.
                    self.focus_back(kb || self.bar_editing);
                }
            }
            Command::TopDrag { gaps } => {
                self.top_drag = gaps.into_iter().filter(|g| g.1 > 4).take(8).collect();
                if !self.temp_ctx {
                    let r = self.drag_regions.clone();
                    let sb = self.sidebar.as_ref().and_then(|v| v.browser()).map(|b| b.identifier()).unwrap_or(-1);
                    self.set_drag_regions(sb, r);
                }
            }
            Command::PopFocusBack { sidebar } => {
                self.pop_focus_sidebar = Some(sidebar);
            }
            Command::BarEditing { on, focused } => {
                self.bar_editing = on;
                // Document đã đặt lại ô nhập sau khi chuyển giữa popup và sidebar.
                if on { self.focus_bar_document(focused); }
            }
            Command::Quit => {
                eprintln!("[deskway-quit] người dùng chọn Thoát Deskway");
                self.save_now();
                self.quit_now = true;
                // Đóng cửa sổ chính (cửa sổ thêm đóng trước nó); nếu không có cửa sổ thì thoát luôn.
                self.swap_ctx(0);
                if let Some(w) = self.window.clone() {
                    w.close();
                } else {
                    self.quit_watchdog();
                }
                // Phòng khi cửa sổ không chịu đóng: vẫn thoát sau 5 giây.
                post_ui_delayed(5000, || defer(|sh| sh.quit_watchdog()));
            }
            Command::PopGesture => {
                if let Some(b) = self.sidebar.as_ref().and_then(|v| v.browser()) {
                    crate::cold::eval_gesture(&b, "window.__dw && __dw.popGo && __dw.popGo()");
                }
            }
            Command::PopClose { name } => {
                if let Some(i) = self.pops.iter().position(|p| p.name == name) {
                    let p = self.pops.remove(i);
                    p.ctrl.set_visible(0);
                    if let Some(h) = p.view.browser().and_then(|b| b.host()) {
                        h.close_browser(1);
                    }
                    p.ctrl.destroy();
                    if name == "dw-top" {
                        self.apply_top_inset();
                    } else if is_panel_header(&name) && self.settings.look == "calm" {
                        self.layout_panel();
                    }
                }
            }
            Command::TabSearch { request } => {
                let v = protocol::tab_search(&self.session, &self.unlocked);
                // Không gửi dữ liệu tìm kiếm sang các trang nội bộ khác.
                if let Some(f) = self.sidebar.as_ref().and_then(|v| v.browser()).and_then(|b| b.main_frame()) {
                    f.execute_java_script(Some(&cs(&format!("__dw.tabSearchResults&&__dw.tabSearchResults({request},{v})"))), Some(&cs("deskway://shell")), 0);
                }
            }
            Command::TabSearchPick { tab } => {
                if let Some(tab) = tab {
                    // Tab có thể đã đóng, bị dời hoặc khoá kể từ khi mở ô tìm.
                    if protocol::tab_search_allowed(&self.session, &self.unlocked, tab) {
                        self.handle(Command::Activate { tab });
                    } else {
                        self.focus_back(false);
                        self.ui_call(&format!("__dw.toast({})", serde_json::to_string(tr("Tab không còn mở hoặc đã bị khoá")).unwrap_or_default()));
                    }
                } else {
                    self.focus_back(false);
                }
            }
            Command::Overview => self.push_overview(),
            Command::SpaceMove { space, index } => {
                self.session.move_space(space, index);
                self.after_change();
                self.push_overview();
            }
            Command::IslandMove { island, space } => {
                let before: Vec<(TabId, String)> = self.session.tabs.keys().map(|t| (*t, self.session.profile_of(*t))).collect();
                let moved = self.session.move_island(island, space);
                for t in moved {
                    // Sang không gian dùng đăng nhập khác: tab mở lại trong hồ sơ của không gian mới.
                    let was = before.iter().find(|(id, _)| *id == t).map(|(_, p)| p.clone()).unwrap_or_default();
                    if was != self.session.profile_of(t) && self.live.contains_key(&t) {
                        self.put_to_sleep(t);
                    }
                }
                self.show_active();
                self.after_change();
                self.push_overview();
            }
            Command::SpaceDelete { space, into } => {
                if into != 0 && into != space && self.session.space(into).is_some() {
                    // Dời mọi tab sang không gian kia, gom thành một đảo mang tên không gian cũ.
                    let name = self.session.space(space).map(|s| s.name.clone()).unwrap_or_default();
                    let tabs: Vec<TabId> = {
                        let mut v = self.session.order(space);
                        if let Some(sp) = self.session.space(space) {
                            for t in &sp.pinned {
                                if !v.contains(t) {
                                    v.push(*t);
                                }
                            }
                        }
                        v
                    };
                    for t in &tabs {
                        let before = self.session.profile_of(*t);
                        self.session.move_tab(*t, into, crate::model::Target::List { index: usize::MAX });
                        if before != self.session.profile_of(*t) && self.live.contains_key(t) {
                            self.put_to_sleep(*t);
                        }
                    }
                    let cur = self.session.active_space;
                    self.session.active_space = into;
                    if !tabs.is_empty() {
                        self.session.group(&tabs, &name);
                    }
                    self.session.active_space = cur;
                }
                for t in self.session.order(space) {
                    self.put_to_sleep(t);
                }
                if let Some(saved) = self.session.take_space(space) {
                    self.removed_space = Some(saved);
                }
                let cur = self.session.active_space;
                self.handle(Command::SpaceSwitch { space: cur });
                self.after_change();
                self.push_overview();
            }
            Command::SpaceRestore => {
                if let Some((pos, sp, tabs)) = self.removed_space.take() {
                    self.session.restore_space(pos, sp, tabs);
                    self.after_change();
                    self.push_overview();
                }
            }
            Command::TestNote { key, value } => {
                if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                    self.test_notes.insert(key, value);
                }
            }
            Command::NewtabData { data } => {
                if data != self.nt_json && serde_json::from_str::<serde_json::Value>(&data).is_ok() {
                    self.nt_json = data;
                    let ids: Vec<i32> = self.by_browser.keys().copied().collect();
                    for b in ids {
                        self.push_newtab(b);
                    }
                }
            }
            Command::Prewake { tab } => {
                let sleeping = self.session.tabs.get(&tab).map(|t| t.sleeping).unwrap_or(false);
                if sleeping && !self.live.contains_key(&tab) && self.session.active_tab() != Some(tab) {
                    self.wake(tab);
                    self.prewoken.insert(tab, std::time::Instant::now());
                    if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                        eprintln!("[deskway-prewake] tab {tab}");
                    }
                    // Rê qua mà không mở: 20 giây sau cho ngủ lại, RAM không tăng vì chuột lướt qua.
                    post_ui_delayed(20_000, move || defer(move |sh| {
                        if sh.prewoken.remove(&tab).is_some() && !sh.visible_all().contains(&tab) {
                            sh.put_to_sleep(tab);
                            sh.schedule_push();
                        }
                    }));
                    self.schedule_push();
                }
            }
            Command::BarHeight { px } => {
                if px != self.center_h {
                    self.center_h = px.max(0);
                    if self.center_bar && !self.temp_ctx {
                        self.layout_sidebar();
                    }
                }
            }
            Command::ChromeColor { color } => {
                if let Some(c) = protocol::css_rgb(&color) {
                    let changed = self.chrome_rgb != c;
                    self.chrome_rgb = c;
                    if !self.temp_ctx {
                        self.apply_halo();
                        self.ai_theme();
                        // Góc bo của trang vẽ bằng ảnh theo màu khung: đổi màu thì vẽ lại ngay, không để góc màu cũ
                        // lộ ra cho tới lần xếp bố cục sau (đổi Tối ↔ Theo Windows).
                        if changed {
                            let v = self.visible_tabs();
                            self.place_corners(&v);
                        }
                    }
                    if let Some(ct) = &self.content {
                        ct.set_background_color(c);
                    }
                    self.native_pane_color(c);
                    // Chỗ chừa cho thanh bên: lộ ra khi thanh bên nổi lên giữa (thanh lệnh của thanh địa chỉ trên trang).
                    if let Some(sl) = &self.slot {
                        sl.set_background_color(c);
                    }
                    if let Some(w) = &self.window {
                        w.set_background_color(c);
                    }
                }
            }
            Command::DefaultBrowser => {
                match crate::default_browser::register() {
                    Ok(()) => {
                        crate::default_browser::open_settings();
                        self.ui_call(&format!("window.__dw&&__dw.toast({})", serde_json::to_string(tr("Đã đăng ký với Windows. Trong cửa sổ vừa mở, chọn Deskway cho HTTP và HTTPS")).unwrap_or_default()));
                    }
                    Err(e) => self.ui_call(&format!("window.__dw&&__dw.toast({})", serde_json::to_string(&trf("Không đăng ký được: {e}", &[("e", &e.to_string())])).unwrap())),
                }
                self.schedule_push();
            }
            Command::OpenLibrary { section } => {
                let fresh = !self.session.tabs.values().any(|t| t.url == LIBRARY_URL);
                self.open_internal(LIBRARY_URL);
                // Tab mới đọc mục cần mở khi tải xong (hỏi lại vỏ); tab cũ thì chuyển mục ngay.
                self.library_section = section.clone();
                if !fresh {
                    self.ui_call(&format!("window.__dw&&__dw.section&&__dw.section({})", serde_json::to_string(&section).unwrap()));
                }
            }
            Command::LibraryQuery { kind, q } => {
                if kind == "section" {
                    let sec = std::mem::take(&mut self.library_section);
                    self.ui_call(&format!("window.__dw&&__dw.section&&__dw.section({})", serde_json::to_string(&sec).unwrap()));
                    return;
                }
                let v = protocol::library(&self.session, &kind, &q);
                self.ui_call(&format!("window.__dw&&__dw.library&&__dw.library({v})"));
            }
            Command::BookmarkToggle { tab } => {
                let Some(t) = tab.or_else(|| self.session.active_tab()) else { return };
                let Some((url, title)) = self.session.tabs.get(&t).map(|x| (x.url.clone(), x.title.clone())) else { return };
                if url.starts_with("deskway:") || url.is_empty() {
                    self.ui_call(&format!("window.__dw&&__dw.toast({})", serde_json::to_string(tr("Trang này không thêm dấu trang được")).unwrap_or_default()));
                    return;
                }
                let added = self.session.toggle_bookmark(&url, &title);
                self.ui_call(&format!("window.__dw&&__dw.toast({})", serde_json::to_string(if added { tr("Đã thêm dấu trang. Xem tất cả: Ctrl+Shift+O") } else { tr("Đã bỏ dấu trang") }).unwrap()));
                self.schedule_save();
                self.schedule_push();
            }
            Command::BookmarkRemove { url } => {
                self.session.remove_bookmark(&url);
                self.schedule_save();
                self.schedule_push();
                let v = protocol::library(&self.session, "bookmarks", "");
                self.ui_call(&format!("window.__dw&&__dw.library&&__dw.library({v})"));
            }
            Command::HistoryRemove { url } => {
                self.session.remove_history(&url);
                self.schedule_save();
            }
            Command::ClearData { hours, history, cookies, cache, site_data } => {
                use crate::browsing_data::{queue, Kind};
                let mut messages = Vec::new();
                if history {
                    let since = if hours == 0 { 0 } else { crate::model::now().saturating_sub(hours.saturating_mul(3600)) };
                    self.session.clear_history_since(since);
                    self.schedule_save();
                    messages.push(tr("Đã xoá lịch sử").to_string());
                }
                // Dữ liệu trên đĩa của mọi hồ sơ (cả hồ sơ chưa mở lần này) chỉ xoá
                // an toàn khi CEF chưa giữ file. Không tạo thêm context chỉ để xoá.
                let mut queued = Vec::new();
                let mut failed = Vec::new();
                for (selected, kind, name) in [
                    (cookies, Kind::Cookies, "cookie"),
                    (cache, Kind::Cache, tr("bộ nhớ đệm")),
                    (site_data, Kind::SiteData, tr("dữ liệu trang")),
                ] {
                    if selected {
                        if queue(&profile(), kind).is_ok() {
                            queued.push(name);
                        } else {
                            failed.push(name);
                        }
                    }
                }
                if !queued.is_empty() {
                    messages.push(trf("Sẽ xoá {items} ở mọi không gian khi mở lại Deskway", &[("items", &queued.join(", "))]));
                }
                if !failed.is_empty() {
                    messages.push(trf("Không đặt được lịch xoá {items}", &[("items", &failed.join(", "))]));
                }
                if messages.is_empty() {
                    messages.push(tr("Chưa chọn gì để xoá").to_string());
                }
                let msg = messages.join(". ");
                self.ui_call(&format!("window.__dw&&__dw.toast({})", serde_json::to_string(&msg).unwrap_or_default()));
            }
            Command::Print => self.print_active(),
            Command::Refresh => {
                self.glass_forget_all();
                self.push_now();
            }
            Command::GlassPicture { .. } | Command::GlassPictureRemove => {}, // Chỉ nhận từ đúng trang Cài đặt trong handle_from.
            Command::CloseOthers { tab } => {
                if let Some(sp) = self.session.space_of(tab) {
                    let others: Vec<TabId> = self.session.order(sp).into_iter().filter(|t| *t != tab && !self.session.is_pinned(*t)).collect();
                    for t in others {
                        self.close(t);
                    }
                }
            }
            Command::CloseBelow { tab } => {
                if let Some(sp) = self.session.space_of(tab) {
                    let order = self.session.order(sp);
                    let below: Vec<TabId> = order.iter().skip_while(|t| **t != tab).skip(1).copied().filter(|t| !self.session.is_pinned(*t)).collect();
                    for t in below {
                        self.close(t);
                    }
                }
            }
            Command::ReloadTab { tab } => {
                match self.browser(tab) {
                    Some(b) => b.reload(),
                    None => {
                        self.session.activate(tab);
                        self.show_active();
                    }
                }
            }
            Command::TabIcon { tab, icon } => {
                if let Some(t) = self.session.tabs.get_mut(&tab) {
                    let i = icon.trim();
                    t.icon = if i.chars().count() <= 4 && !i.is_ascii() { i.to_string() } else { String::new() };
                }
                self.after_change();
            }
            Command::TabLabel { tab, label } => {
                if let Some(t) = self.session.tabs.get_mut(&tab) {
                    t.label = label.trim().chars().take(80).collect();
                }
                self.after_change();
            }
            Command::LoginFill { id, fill } => {
                let front = self.card_front();
                if let Some(card) = self.pending_fill.take(id, &front) {
                    if fill { self.do_login_fill(card); }
                }
                self.schedule_push();
            }
            Command::GenPassword { id, use_it } => {
                let front = self.card_front();
                if let Some(card) = self.pending_gen.take(id, &front) {
                    let browser = card.browser;
                    let url = card.payload;
                    if use_it {
                        if let Some(f) = self.browser_by_id(browser).and_then(|b| b.main_frame()) {
                            // Chỉ điền khi khung chính vẫn là trang đó.
                            if crate::vault::norm_host(&crate::tasks::s(&f.url())) == crate::vault::norm_host(&url) {
                                let pass = strong_password();
                                f.execute_java_script(Some(&cs(&fill_js("", &pass, true))), Some(&cs("deskway://passwords")), 0);
                                self.gen_pass = Some((browser, crate::vault::norm_host(&url), pass));
                                self.ui_call(&format!("__dw.toast({})", serde_json::to_string(tr("Đã điền mật khẩu mạnh. Bấm đăng ký là Deskway lưu lại")).unwrap_or_default()));
                            }
                        }
                    }
                }
                self.schedule_push();
            }
            Command::LoginSave { id, save, never } => {
                let front = self.card_front();
                if let Some(card) = self.pending_login.take(id, &front) {
                    if !save && !never {
                        self.login_later.offer(card.browser, card.tab, (card.payload, std::time::Instant::now(), LoginAfter::Later));
                        self.schedule_push();
                        return;
                    }
                    // Sau "Lưu" hay "Không bao giờ" vẫn để nút chìa khoá trên thanh địa chỉ một lúc, để đổi ý được.
                    // Đã lưu thì không giữ mật khẩu trong bộ nhớ nữa; chọn không bao giờ thì giữ, để bấm chìa khoá còn lưu được.
                    let (url, user, pass, update) = card.payload.clone();
                    let kept = if save { (url, user, String::new(), update) } else { (url, user, pass, update) };
                    let after = if save { LoginAfter::Saved } else { LoginAfter::Never };
                    self.save_login_answer(card.payload, save, never);
                    self.login_later.offer(card.browser, card.tab, (kept, std::time::Instant::now(), after));
                }
                self.schedule_push();
            }
            Command::LoginReoffer { id } => {
                let front = self.card_front();
                // Chìa khoá sau khi đã lưu chỉ mở bảng nhỏ ở thanh bên (không cần gì từ đây).
                let saved = self.login_later.visible(&front).any(|c| c.id == id && c.payload.2 == LoginAfter::Saved);
                if !saved {
                    if let Some(card) = self.login_later.take(id, &front) {
                        if card.payload.1.elapsed() < LOGIN_LATER_FOR {
                            self.pending_login.offer(card.browser, card.tab, card.payload.0);
                        }
                    }
                }
                self.schedule_push();
            }
            Command::SleepSpace { space, others } => {
                let active = self.session.active_tab();
                let ids: Vec<_> = self.session.spaces.iter().map(|s| s.id).filter(|id| (*id == space) != others).collect();
                for sp in ids {
                    for t in self.session.own_order(sp) {
                        if Some(t) != active {
                            self.put_to_sleep(t);
                        }
                    }
                }
                self.after_change();
            }
            Command::SpaceStep { dir } => {
                let ids: Vec<_> = self.session.spaces.iter().map(|s| s.id).collect();
                if ids.len() > 1 {
                    let i = ids.iter().position(|x| *x == self.session.active_space).unwrap_or(0) as i32;
                    let n = ids.len() as i32;
                    let j = ((i + dir.signum()) % n + n) % n;
                    self.handle(Command::SpaceSwitch { space: ids[j as usize] });
                }
            }
            Command::SleepIsland { island } => {
                let tabs: Vec<TabId> = self
                    .session
                    .spaces
                    .iter()
                    .flat_map(|s| s.items.iter())
                    .filter_map(|i| match i {
                        crate::model::Item::Island(is) if is.id == island => Some(is.tabs.clone()),
                        _ => None,
                    })
                    .flatten()
                    .collect();
                let active = self.session.active_tab();
                for t in tabs {
                    if Some(t) != active {
                        self.put_to_sleep(t);
                    }
                }
                self.after_change();
            }
            Command::PasswordManager { .. } => {}, // Chỉ qua handle_from với browser nguồn.
            // Không có browser nguồn khi gọi handle() trực tiếp: không đọc hay sửa kho.
            // Bài thử (tệp lệnh chỉ có khi DESKWAY_SELFTEST) được xoá một tài khoản giả để thử lại lời hỏi lưu.
            Command::PasswordRemove { host, user } if std::env::var_os("DESKWAY_SELFTEST").is_some() => {
                let _ = self.vault().delete_login(&host, &user);
            }
            Command::PasswordsList | Command::PasswordRemove { .. } | Command::PasswordsClear => {},
            Command::Permission { .. } => {}, // Chỉ nhận từ đúng thanh bên trong handle_from.
            // Hộp chọn được định tuyến theo browser trong handle_from.
            Command::DownloadChooseDirectory => {},
            Command::DownloadResetDirectory => self.set_download_directory(None),
            Command::DownloadOpen { id } => {
                if let Some(d) = self.downloads.iter().find(|d| d.id == id && d.state == "done" && !d.path.is_empty()) {
                    Self::reveal(&d.path, false);
                }
            }
            Command::DownloadShow { id } => {
                if let Some(d) = self.downloads.iter().find(|d| d.id == id && d.state == "done" && !d.path.is_empty()) {
                    Self::reveal(&d.path, true);
                }
            }
            Command::DownloadCancel { id } => {
                if let Some(cb) = self.download_cbs.remove(&id) {
                    cb.cancel();
                }
            }
            Command::DownloadKeep { id, card } => {
                if card && !crate::guard::card_visible(id, |t, w| self.download_card_visible(t, w, &self.card_front())) { return; }
                crate::guard::keep(id);
                if let Some(d) = self.downloads.iter_mut().find(|d| d.id == id && d.state == "held") {
                    d.state = "running".into();
                }
                self.schedule_push();
            }
            Command::DownloadDiscard { id, card } => {
                if card && !crate::guard::card_visible(id, |t, w| self.download_card_visible(t, w, &self.card_front())) { return; }
                crate::guard::discard(id);
                if let Some(cb) = self.download_cbs.remove(&id) {
                    cb.cancel();
                }
                self.downloads.retain(|d| d.id != id);
                self.schedule_push();
            }
            Command::SafetyUpdate => crate::safety::update_now(),
            Command::DownloadsClear => {
                self.downloads.retain(|d| matches!(d.state.as_str(), "running" | "paused" | "held"));
                self.schedule_push();
            }
            Command::PeekClose => self.close_peek(),
            Command::Glance { url } => {
                if let Some(b) = self.active_browser() {
                    self.open_peek_from(b.identifier(), url);
                }
            }
            Command::Panel { index } => {
                if self.cur_win != 0 {
                    self.ui_call(&format!("__dw.toast({})", serde_json::to_string(tr("Bảng web mở ở cửa sổ chính")).unwrap_or_default()));
                } else {
                    self.toggle_panel(index)
                }
            }
            Command::PanelPin { index, on } => {
                if self.cur_win == 0 && self.settings.look == "calm" && self.panel_open == Some(index) {
                    if let Some(p) = self.settings.panels.get_mut(index) {
                        p.pinned = on;
                        crate::set_settings_global(self.settings.clone());
                        self.settings.save(&profile());
                        let v = self.visible_tabs();
                        self.place_panes(&v);
                        self.schedule_push();
                    }
                }
            }
            Command::PanelClose { index } => {
                if self.cur_win == 0 && self.settings.look == "calm" && self.panel_open == Some(index) {
                    self.close_calm_panel(false);
                    self.focus_back(false);
                }
            }
            Command::PanelToTab { index } => {
                if self.cur_win == 0 && self.settings.look == "calm" && self.panel_open == Some(index) {
                    let url = self.panels.get(&index).and_then(|(v, _)| v.browser()).and_then(|b| b.main_frame()).map(|f| crate::tasks::s(&f.url()));
                    if let Some(url) = url.filter(|u| url::Url::parse(u).is_ok_and(|x| matches!(x.scheme(), "http" | "https") && x.host_str().is_some())) {
                        self.close_calm_panel(true);
                        self.session.open_tab(&url, None, true);
                        self.show_active();
                    }
                }
            }
            Command::PanelAdd { name, url } => {
                let url = to_url(&url, &self.settings);
                if !url.is_empty() {
                    self.settings.panels.push(crate::settings::WebPanel { name: name.chars().take(30).collect(), url, pinned: false });
                    self.settings.save(&profile());
                }
                self.schedule_push();
            }
            Command::TraceInputStart => {
                match crate::trace_input::begin(&profile(), "cai dat") {
                    Ok(path) => {
                        self.trace_tree("bat");
                        self.refresh_page_config();
                        if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                            eprintln!("[deskway-trace] {}", path.display());
                        }
                        self.ui_call(&format!("__dw.toast&&__dw.toast({})", serde_json::to_string(tr("Đang ghi trong 3 phút. Cuộn trackpad như lúc bị lỗi, xong thì bấm Mở thư mục")).unwrap_or_default()));
                        // Hết giờ thì báo lại trang Cài đặt.
                        crate::tasks::post_ui_delayed(181_000, || defer(|sh| {
                            sh.refresh_page_config();
                            sh.schedule_push();
                        }));
                    }
                    Err(e) => {
                        eprintln!("[deskway-trace] loi {e}");
                        self.ui_call(&format!("__dw.toast&&__dw.toast({})", serde_json::to_string(&trf("Không ghi được tệp: {reason}", &[("reason", &e)])).unwrap_or_default()));
                    }
                }
                self.schedule_push();
            }
            Command::TraceInputStop => {
                crate::trace_input::stop();
                self.refresh_page_config();
                self.schedule_push();
            }
            Command::TraceInputReveal => {
                match crate::trace_input::status() {
                    Some((path, _, _)) if path.exists() => Self::reveal(&path.to_string_lossy(), true),
                    _ => Self::reveal(&profile().to_string_lossy(), false),
                }
            }
            Command::PanelRemove { index } => {
                if index < self.settings.panels.len() {
                    let was_open = self.panel_open == Some(index);
                    // Chỉ đóng đúng bảng bị bỏ; bảng khác giữ trang và đăng nhập.
                    if let Some((view, ctrl)) = self.panels.remove(&index) {
                        ctrl.set_visible(0);
                        if let Some(h) = view.browser().and_then(|b| b.host()) {
                            h.close_browser(1);
                        }
                        ctrl.destroy();
                    }
                    // Bảng sau bảng bị bỏ dời chỉ số lên một.
                    let old = std::mem::take(&mut self.panels);
                    self.panels = old.into_iter().map(|(i, v)| (if i > index { i - 1 } else { i }, v)).collect();
                    self.panel_open = panel_open_after_remove(self.panel_open, index);
                    self.settings.panels.remove(index);
                    self.settings.save(&profile());
                    if was_open {
                        self.hide_panel_header();
                        let v = self.visible_tabs();
                        self.place_panes(&v);
                    } else if self.panel_open.is_some() {
                        self.layout_panel();
                    }
                }
                self.schedule_push();
            }
            Command::Unarchive { url } => {
                self.session.archived.retain(|a| a.url != url);
                self.session.open_tab(&url, None, true);
                self.show_active();
            }
            Command::PeekToTab => self.promote_peek(false),
            Command::Find { text, forward, next } => {
                if let Some(h) = self.active_browser().and_then(|b| b.host()) {
                    if text.is_empty() {
                        h.stop_finding(1);
                        self.on_find_result(0, 0);
                    } else {
                        h.find(Some(&cs(&text)), forward as i32, 0, next as i32);
                    }
                }
            }
            Command::FindStop => {
                if let Some(h) = self.active_browser().and_then(|b| b.host()) {
                    h.stop_finding(1);
                }
            }
            Command::Peek { on, center } => {
                if std::env::var("DESKWAY_SELFTEST").is_ok() {
                    eprintln!("[deskway-peek] {on} {center}");
                }
                self.peek = on;
                self.center_bar = on && center && (self.settings.compact || self.icons_only() || self.settings.bar_top);
                self.apply_sidebar_width();
                if self.center_bar && !self.temp_ctx {
                    // Thanh lệnh nổi nhận bàn phím ngay cả sau khi đổi bố cục.
                    self.focus_sidebar();
                }
            }
        }
    }

    fn after_change(&mut self) {
        self.schedule_push();
        self.schedule_save();
    }

    fn sidebar_sizes(&self) -> (i32, i32) {
        // Thu gọn kiểu Zen: thanh bên ẩn, chỉ còn khe 8 px ở mép trái; rê chuột vào khe thì thanh bên
        // hiện đè lên trang (không đẩy trang), rời chuột thì ẩn lại.
        let full = self.settings.sidebar_width.clamp(200, 420);
        if self.settings.compact {
            (HOVER_STRIP, if self.peek { full } else { HOVER_STRIP })
        } else if self.icons_only() {
            (ICON_STRIP, if self.peek { full } else { ICON_STRIP })
        } else {
            (full, full)
        }
    }

    fn apply_sidebar_width(&mut self) {
        let (slot, over) = self.sidebar_sizes();
        handlers::set_sidebar_width(over);
        handlers::set_slot_width(slot);
        if let Some(w) = &self.window {
            w.invalidate_layout();
            w.layout();
        }
        self.layout_sidebar();
        self.schedule_push();
    }

    /// Thanh địa chỉ trên trang: dải ngang phía trên các trang, cạnh thanh bên. Ẩn khi mở mặt bàn.
    fn layout_top(&self) {
        let (Some(top), Some(w)) = (self.pops.iter().find(|p| p.name == "dw-top"), &self.window) else { return };
        if !top.shown || self.desk || !self.settings.bar_top {
            top.ctrl.set_visible(0);
            return;
        }
        let size = w.size();
        // Thanh bên thu gọn đang bung ra đè lên trang: thanh trên chừa chỗ cho nó, không che.
        let side = if self.peek && (self.settings.compact || self.icons_only()) { handlers::sidebar_width() } else { handlers::slot_width() };
        let x = if self.settings.sidebar_right { 0 } else { side };
        top.ctrl.set_bounds(Some(&Rect { x, y: 0, width: (size.width - side).max(100), height: TOP_BAR_H }));
        // Gọi hiện lại một lớp nổi đang hiện làm nó giành bàn phím (ô gõ đang mở bị mất chữ): chỉ hiện khi đang ẩn.
        if top.ctrl.is_visible() == 0 {
            top.ctrl.set_visible(1);
        }
    }

    fn wanted_top_inset(&self) -> i32 {
        let on = self.settings.bar_top && self.pops.iter().any(|p| p.name == "dw-top" && p.shown);
        if on { TOP_BAR_H } else { CARD_GAP }
    }

    /// Mép trên của các trang theo chỗ đặt thanh địa chỉ; đổi thì xếp lại các trang.
    fn apply_top_inset(&mut self) {
        let want = self.wanted_top_inset();
        if top_inset() != want {
            TOP_INSET.store(want, std::sync::atomic::Ordering::Relaxed);
            let v = self.visible_tabs();
            self.layout_split(&v);
            self.layout_peek();
            let id = self.sidebar.as_ref().and_then(|v| v.browser()).map(|b| b.identifier()).unwrap_or(-1);
            let r = self.drag_regions.clone();
            self.set_drag_regions(id, r);
        }
    }

    /// Gắn các cửa sổ con thanh bên vừa mở vào đúng cửa sổ (ẩn, chờ thanh bên đặt chỗ).
    pub fn attach_pops(&mut self) {
        for (parent, name, view) in handlers::take_new_pops() {
            let Some(win) = self.win_of_sidebar(parent) else {
                if let Some(h) = view.browser().and_then(|b| b.host()) {
                    h.close_browser(1);
                }
                continue;
            };
            let cell = std::cell::RefCell::new(Some(view));
            self.with_win(win, |sh| {
                let Some(view) = cell.borrow_mut().take() else { return };
                let Some(w) = sh.window.clone() else { return };
                if let Some(i) = sh.pops.iter().position(|p| p.name == name) {
                    let old = sh.pops.remove(i);
                    old.ctrl.destroy();
                }
                // Đang gõ ở thanh bên (thanh lệnh mở bằng Ctrl+L) thì trả bàn phím về thanh bên, không về trang:
                // trước đây cửa sổ con mới tạo lần đầu ở cửa sổ thứ hai làm ô gõ mất focus và thanh lệnh tự đóng.
                let typing = sh.sidebar.as_ref().is_some_and(|sb| View::from(sb).has_focus() != 0);
                let mut v = View::from(&view);
                // Thanh địa chỉ trên trang chỉ là các nút chuột. Ô nhập luôn
                // ở sidebar; popup này không được giữ focus native (kể cả
                // khi vừa tạo hoặc đưa lên trước khi đổi vị trí thanh).
                let can_activate = (name != "dw-top") as i32;
                let Some(ctrl) = w.add_overlay_view(Some(&mut v), DockingMode::CUSTOM, can_activate) else { return };
                ctrl.set_visible(0);
                if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                    eprintln!("[deskway-pop] gắn {name}");
                }
                let popup_id = view.browser().map(|b| b.identifier());
                sh.pops.push(Pop { name: name.clone(), view, ctrl, regions: vec![], shown: false, focus_requested: false });
                // Cửa sổ con mới (đang ẩn) giành bàn phím: phím tắt và chữ gõ sẽ mất. Trả lại ngay và thêm
                // hai lần nữa, vì Chromium có thể đưa bàn phím cho nó lần nữa khi tải xong.
                let editing = sh.bar_editing;
                let to_sidebar = sh.pop_focus_sidebar.take().unwrap_or(false) || typing || editing;
                if is_panel_header(&name) {
                    if !sh.temp_ctx {
                        if let Some((view, _)) = sh.panel_open.and_then(|i| sh.panels.get(&i)) { view.request_focus(); }
                        else { sh.focus_back(to_sidebar); }
                    }
                } else {
                    sh.focus_back(to_sidebar);
                    if let Some(popup_id) = popup_id {
                        for ms in [250, 900] {
                            post_ui_delayed(ms, move || defer(move |sh| {
                                sh.with_win(win, |sh| {
                                    // Chỉ chữa popup đã được tạo ở lượt này nếu chính nó
                                    // đang giữ focus ngoài ý muốn. Không giành bàn phím từ
                                    // ô lệnh/trang được người dùng chọn sau đó, hay popup
                                    // cùng tên vừa mở lại trong lần đổi bố cục khác.
                                    if !sh.focus_window_foreground() { return; }
                                    if sh.pops.iter().any(|p| !p.focus_requested
                                        && p.view.browser().is_some_and(|b| b.identifier() == popup_id)
                                        && View::from(&p.view).has_focus() != 0)
                                    {
                                        sh.focus_back(sh.bar_editing || (!editing && to_sidebar));
                                    }
                                });
                            }));
                        }
                    }
                }
                sh.ui_call(&format!("__dw.popReady && __dw.popReady({})", serde_json::to_string(&name).unwrap_or_default()));
            });
        }
    }

    fn focus_back(&self, to_sidebar: bool) {
        // Kết quả tạo/đổi cỡ popup đến muộn của cửa sổ khác không được giành bàn phím.
        if self.temp_ctx { return; }
        if to_sidebar || self.center_bar || self.desk {
            self.focus_sidebar();
        } else if let Some(v) = self.session.active_tab().and_then(|t| self.live.get(&t)) {
            v.request_focus();
        } else {
            self.focus_sidebar();
        }
    }

    fn layout_sidebar(&self) {
        self.layout_top();
        self.schedule_glass();
        if self.settings.look == "calm" { self.layout_panel(); }
        self.ai_layout();
        let (Some(ctrl), Some(w)) = (&self.sidebar_ctrl, &self.window) else { return };
        let size = w.size();
        if self.desk {
            // Mặt bàn: trang thanh bên phủ cả cửa sổ; các trang web vẫn nằm nguyên bên dưới, không tải lại.
            ctrl.set_bounds(Some(&Rect { x: 0, y: 0, width: size.width, height: size.height }));
            if ctrl.is_visible() == 0 { ctrl.set_visible(1); }
            self.set_bar_halo(None);
            return;
        }
        if self.center_bar {
            // Thanh lệnh nổi: đặt khung thanh bên vào giữa, phía trên cửa sổ; trang vẫn nằm nguyên.
            // Đặt giữa vùng trang, không giữa cả cửa sổ: khung bo tròn được vẽ trong trang, nên phần thanh lệnh
            // nằm đè lên thanh bên (ngoài trang) sẽ lộ ra thành một khối vuông không có khung.
            let (ax, aw, atop) = match &self.content {
                Some(ct) => {
                    let o = Self::view_origin_in_window(w, &View::from(ct));
                    let b = ct.bounds();
                    if b.width >= 360 { (o.x, b.width, o.y.max(0)) } else { (0, size.width, 0) }
                }
                None => (0, size.width, 0),
            };
            let width = (aw - 80).clamp(320.min(aw - 24).max(200), 680);
            // Vừa khít nội dung (ô lệnh và gợi ý) khi thanh bên đã báo chiều cao; chưa biết thì dùng cỡ cũ.
            let cap = (size.height - 120).clamp(120, 480);
            let height = if self.center_h > 0 { self.center_h.clamp(64, cap) } else { cap.max(240).min(480) };
            let x = ax + (aw - width) / 2;
            let y = (size.height / 7).clamp(40, 140).max(atop + 16);
            ctrl.set_bounds(Some(&Rect { x, y, width, height }));
            if ctrl.is_visible() == 0 { ctrl.set_visible(1); }
            self.set_bar_halo(Some(Rect { x, y, width, height }));
            return;
        }
        self.set_bar_halo(None);
        let x = if self.settings.sidebar_right { size.width - handlers::sidebar_width() } else { 0 };
        ctrl.set_bounds(Some(&Rect { x, y: 0, width: handlers::sidebar_width(), height: size.height }));
        if ctrl.is_visible() == 0 { ctrl.set_visible(1); }
    }

    /// Đặt chỗ khung bo tròn dưới thanh lệnh nổi (None: gỡ).
    fn set_bar_halo(&self, r: Option<Rect>) {
        // Lớp nền thanh lệnh gắn với cửa sổ đang dùng, không xoá nó vì bố cục nền.
        if self.temp_ctx { return; }
        let key = r.as_ref().map(|r| (r.x, r.y, r.width, r.height));
        if self.bar_halo.get() == key {
            // Cùng chỗ: chỉ vẽ lại ở trang nào đã chuyển chỗ, đổi phóng to hay vừa tải lại.
            if key.is_some() {
                self.apply_halo();
            }
            return;
        }
        let was_open = self.bar_halo.get().is_some();
        self.bar_halo.set(key);
        if key.is_none() {
            const OFF: &str = "(()=>{const s=document.getElementById('__dwBarScrim');if(s)s.remove();})();";
            let mut tabs: Vec<TabId> = self.visible_tabs();
            for t in self.halo_tabs.borrow_mut().drain(..) {
                if !tabs.contains(&t) {
                    tabs.push(t);
                }
            }
            self.halo_done.borrow_mut().clear();
            for t in tabs {
                if let Some(f) = self.browser(t).and_then(|b| b.main_frame()) {
                    f.execute_java_script(Some(&cs(OFF)), Some(&cs("deskway://bar")), 0);
                }
            }
            return;
        }
        self.apply_halo();
        // Vừa mở thanh lệnh: bố cục cửa sổ (thanh địa chỉ trên trang, chia màn hình...) có thể chưa xếp xong,
        // nên vị trí trang đọc lúc này có thể còn cũ. Xem lại sau khi Chromium xếp xong.
        if !was_open {
            for ms in [60, 250, 700] {
                post_ui_delayed(ms, || defer(|sh| sh.apply_halo()));
            }
        }
    }

    /// Thanh lệnh nổi là một lớp nổi góc vuông, không vẽ được bóng hay góc bo ra ngoài nó (Windows).
    /// Trang đang xem vẽ thay: một lớp làm tối nhẹ và một khung bo tròn có bóng cùng màu với thanh lệnh,
    /// rộng hơn thanh lệnh 8 px mỗi phía; thanh lệnh nằm gọn trong khung đó nên nhìn ra là một bảng bo tròn nổi hẳn.
    /// Cho bài thử: những trang có khung dưới thanh lệnh đang lệch so với chỗ thanh lệnh thật (tab, đã vẽ, đúng ra).
    fn halo_stale(&self) -> Vec<serde_json::Value> {
        let Some((rx, ry, rw, rh)) = self.bar_halo.get() else { return vec![] };
        let Some(w) = self.window.clone() else { return vec![] };
        let mut out = vec![];
        for t in self.visible_tabs() {
            let (Some(b), Some(view)) = (self.browser(t), self.live.get(&t)) else { continue };
            let o = Self::view_origin_in_window(&w, &View::from(view));
            let z = b.host().map(|h| 1.2f64.powf(h.zoom_level())).unwrap_or(1.0).max(0.25);
            let (x, y) = ((((rx - 8 - o.x) as f64) / z * 10.0) as i64, (((ry - 8 - o.y) as f64) / z * 10.0) as i64);
            let (hw, hh) = ((((rw + 16) as f64) / z * 10.0) as i64, (((rh + 16) as f64) / z * 10.0) as i64);
            let done = self.halo_done.borrow().get(&t).copied();
            if done.map(|d| (d.0, d.1, d.2, d.3)) != Some((x, y, hw, hh)) {
                out.push(serde_json::json!({ "tab": t, "drawn": done.map(|d| vec![d.0 / 10, d.1 / 10, d.2 / 10, d.3 / 10]), "want": [x / 10, y / 10, hw / 10, hh / 10] }));
            }
        }
        out
    }

    fn apply_halo(&self) {
        let Some((rx, ry, rw, rh)) = self.bar_halo.get() else { return };
        let Some(w) = self.window.clone() else { return };
        let dark = {
            let c = self.chrome_rgb;
            ((c >> 16) & 255) * 299 + ((c >> 8) & 255) * 587 + (c & 255) * 114 < 128_000
        };
        let (bg, ring, scrim) = if dark { ("#24262c", "rgba(235,238,245,.10)", "rgba(0,0,0,.42)") } else { ("#ffffff", "rgba(20,24,40,.10)", "rgba(16,20,32,.26)") };
        let tabs: Vec<TabId> = self.visible_tabs();
        {
            let mut ht = self.halo_tabs.borrow_mut();
            for t in &tabs {
                if !ht.contains(t) {
                    ht.push(*t);
                }
            }
        }
        for t in tabs {
            let Some(b) = self.browser(t) else { continue };
            let Some(f) = b.main_frame() else { continue };
            let Some(view) = self.live.get(&t) else { continue };
            let o = Self::view_origin_in_window(&w, &View::from(view));
            let z = b.host().map(|h| 1.2f64.powf(h.zoom_level())).unwrap_or(1.0).max(0.25);
            const M: i32 = 8;
            let (x, y) = (((rx - M - o.x) as f64) / z, ((ry - M - o.y) as f64) / z);
            let (hw, hh) = (((rw + 2 * M) as f64) / z, ((rh + 2 * M) as f64) / z);
            let done = ((x * 10.0) as i64, (y * 10.0) as i64, (hw * 10.0) as i64, (hh * 10.0) as i64, dark);
            if self.halo_done.borrow().get(&t) == Some(&done) {
                continue;
            }
            self.halo_done.borrow_mut().insert(t, done);
            let rad = 18.0 / z;
            let js = format!(
                "(()=>{{let s=document.getElementById('__dwBarScrim');if(!s){{s=document.createElement('div');s.id='__dwBarScrim';\
Object.assign(s.style,{{position:'fixed',inset:'0',background:'{scrim}',zIndex:'2147483646',pointerEvents:'none',opacity:'0',transition:'opacity .12s ease-out'}});\
const h=document.createElement('div');h.id='__dwBarHalo';s.appendChild(h);(document.documentElement||document.body).appendChild(s);requestAnimationFrame(()=>{{s.style.opacity='1';}});}}\
Object.assign(s.firstChild.style,{{position:'fixed',left:'{x:.1}px',top:'{y:.1}px',width:'{hw:.1}px',height:'{hh:.1}px',borderRadius:'{rad:.1}px',background:'{bg}',\
boxShadow:'0 0 0 1px {ring}, 0 22px 56px rgba(0,0,0,.34), 0 4px 14px rgba(0,0,0,.18)'}});}})();"
            );
            f.execute_java_script(Some(&cs(&js)), Some(&cs("deskway://bar")), 0);
            if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                eprintln!("[deskway-halo] tab {t} bar {rx},{ry},{rw},{rh} trang {},{} zoom {z:.2} -> khung {x:.0},{y:.0},{hw:.0},{hh:.0}", o.x, o.y);
            }
        }
    }

    fn active_host(&self) -> String {
        self.session.active_tab().and_then(|t| self.session.tabs.get(&t)).map(|t| host_of(&t.url)).unwrap_or_default()
    }

    // ---------------- Đẩy trạng thái sang thanh bên ----------------

    pub fn ui_call(&self, js: &str) {
        if let Some(f) = self.sidebar.as_ref().and_then(|v| v.browser()).and_then(|b| b.main_frame()) {
            f.execute_java_script(Some(&cs(js)), Some(&cs("deskway://shell")), 0);
        }
        // Trang cài đặt (nếu đang mở) cũng nhận trạng thái và kết quả.
        for (id, t) in &self.session.tabs {
            if t.url.starts_with("deskway://") {
                if let Some(f) = self.browser(*id).and_then(|b| b.main_frame()) {
                    f.execute_java_script(Some(&cs(js)), Some(&cs("deskway://shell")), 0);
                }
            }
        }
    }

    fn open_settings(&mut self) {
        self.open_internal(SETTINGS_URL);
    }

    /// Mở trang nội bộ: có tab rồi thì chuyển sang tab đó.
    fn open_internal(&mut self, page: &str) {
        let existing = self.session.tabs.values().find(|t| t.url == page).map(|t| t.id);
        let id = match existing {
            Some(id) => {
                if let Some(sp) = self.session.space_of(id) {
                    if sp != self.session.active_space {
                        self.handle(Command::SpaceSwitch { space: sp });
                    }
                }
                self.session.activate(id);
                id
            }
            None => self.session.open_tab(page, None, true),
        };
        let _ = id;
        self.show_active();
    }

    fn schedule_push(&mut self) {
        if self.push_pending {
            return;
        }
        self.push_pending = true;
        // Gộp các cập nhật trong 16 ms thành một lần vẽ lại.
        post_ui_delayed(16, || defer(|sh| sh.push_now()));
    }

    fn push_now(&mut self) {
        self.push_pending = false;
        self.update_pinned_sites();
        self.expire_once();
        // File dữ liệu hỏng đã để riêng hay đã khôi phục: báo người dùng một lần.
        // Toast xếp hàng (ảnh chụp hỏng, danh sách chặn quảng cáo tải hụt qua notify)
        // cũng rút ở đây khi thanh bên đã tải xong; chưa xong thì hẹn đẩy lại sau 1 giây.
        if self.sidebar.as_ref().and_then(|v| v.browser()).map(|b| b.is_loading() == 0).unwrap_or(false) {
            if crate::browsing_data::take_failed() {
                self.toast(tr("Chưa xoá hết dữ liệu duyệt. Deskway sẽ thử lại khi mở lại"));
            }
            for n in crate::safefile::take_notices() {
                self.ui_call(&format!("__dw.toast({})", serde_json::to_string(&n).unwrap_or_default()));
            }
            for n in crate::blocker::take_notices() {
                self.ui_call(&format!("window.__dw&&__dw.toast({})", serde_json::to_string(&n).unwrap_or_default()));
            }
            self.pending_toast_retries = 0;
            for n in std::mem::take(&mut self.pending_toasts) {
                self.ui_call(&format!("window.__dw&&__dw.toast({})", serde_json::to_string(&n).unwrap_or_default()));
            }
        } else if !self.pending_toasts.is_empty() && self.pending_toast_retries < 30 {
            // Thanh bên thường tải xong trong vài giây; quá 30 lần thì thôi hẹn lại.
            self.pending_toast_retries += 1;
            post_ui_delayed(1000, || defer(|sh| sh.schedule_push()));
        }
        // Mặt bàn, thanh bên nổi, toàn màn hình hay màu nền vừa đổi: đặt lại góc bo khung trang.
        if !self.temp_ctx {
            let v = self.visible_tabs();
            self.place_corners(&v);
            self.place_div(&v);
        }
        let host = self.active_host();
        // Thẻ hỏi quyền thuộc về tab của nó: chỉ hiện khi tab đó đang mở trước mặt (kể cả trong chia màn hình).
        let front: Vec<TabId> = self.session.active_tab().into_iter().chain(self.split.iter().copied()).collect();
        let permission_front = self.card_front();
        let prompts: Vec<serde_json::Value> = self
            .prompts
            .iter()
            .filter(|(_, p)| self.permission_visible(p, &permission_front))
            .map(|(id, p)| serde_json::json!({"id": id, "origin": host_of(&p.origin), "perms": perm_names(p.perms, p.media), "peek": p.source.peek}))
            .collect();
        let x = Extra {
            downloads: serde_json::to_value(&self.downloads).unwrap_or_default(),
            prompts: serde_json::Value::Array({
                let card_front = self.card_front();
                let mut v = crate::guard::cards_for(|t, w| self.download_card_visible(t, w, &card_front));
                v.extend(prompts);
                if let Some(card) = self.translation_consent_card(&front) { v.push(card); }
                for c in self.pending_login.visible(&card_front) {
                    let (url, user, _, update) = &c.payload;
                    v.push(serde_json::json!({"kind": "login", "id": c.id, "origin": crate::vault::norm_host(url), "user": user, "update": update}));
                }
                // Chỉ tên trang, không có tên đăng nhập hay mật khẩu: đủ để hiện nút chìa khoá.
                // Đã lưu thì kèm tên đăng nhập (như thẻ hỏi lưu vẫn hiện), không bao giờ kèm mật khẩu.
                for c in self.login_later.visible(&card_front) {
                    if c.payload.1.elapsed() < LOGIN_LATER_FOR {
                        let saved = c.payload.2 == LoginAfter::Saved;
                        v.push(serde_json::json!({"kind": "loginLater", "id": c.id, "origin": crate::vault::norm_host(&c.payload.0 .0),
                            "after": c.payload.2.word(), "user": if saved { c.payload.0 .1.as_str() } else { "" }}));
                    }
                }
                for c in self.pending_gen.visible(&card_front) {
                    v.push(serde_json::json!({"kind": "genpw", "id": c.id, "origin": crate::vault::norm_host(&c.payload)}));
                }
                for c in self.pending_fill.visible(&card_front) {
                    let (url, user) = &c.payload;
                    v.push(serde_json::json!({"kind": "fill", "id": c.id, "origin": crate::vault::norm_host(url), "user": user}));
                }
                v
            }),
            peek: self.peek_view.as_ref().map(|(_, _, u)| u.clone()),
            panel: if self.settings.look == "calm" && self.cur_win != 0 { None } else { self.panel_open },
            split: (!self.split.is_empty()).then(|| self.split.clone()),
            split_mode: self.split_mode,
            split_fold: self.split_fold,
            split_div: self.visible_tabs().len() == 2,
            detached: self.detached.keys().copied().collect(),
            settings: &self.settings,
            maximized: self.window.as_ref().map(|w| w.is_maximized() != 0).unwrap_or(false),
            adblock_total: crate::blocker::total_blocked(),
            site_allowed: crate::blocker::is_allowed_site(&host),
            site_host: host,
            live_count: self.live.len(),
            cold_count: self.cold.len(),
            update: self.update_state.clone(),
            default_browser: serde_json::json!({ "registered": crate::default_browser::registered(), "is_default": crate::default_browser::is_default() }),
            zoom: self.zoom_now(),
        };
        let mut v = protocol::snapshot(&self.session, &x);
        v["update"]["store"] = serde_json::json!(crate::store::packaged());
        v["trace"] = crate::trace_input::status().map(|(p, on, left)| serde_json::json!({
            "on": on, "left": left, "exists": p.exists(),
            "file": p.file_name().map(|f| f.to_string_lossy().to_string()),
        })).unwrap_or(serde_json::Value::Null);
        if crate::i18n::english() {
            if let Some(shortcuts) = v["shortcuts"].as_array_mut() {
                for shortcut in shortcuts {
                    if let Some(label) = shortcut["label"].as_str() {
                        shortcut["label"] = serde_json::json!(crate::keys::localized_label(label));
                    }
                }
            }
        }
        if self.extra_push {
            // Thanh bên của cửa sổ khác: chỉ gửi cho thanh bên đó.
            if let Some(f) = self.sidebar.as_ref().and_then(|v| v.browser()).and_then(|b| b.main_frame()) {
                f.execute_java_script(Some(&cs(&format!("window.__dw&&__dw.update({v})"))), Some(&cs("deskway://shell")), 0);
            }
            return;
        }
        self.ui_call(&format!("window.__dw&&__dw.update({v})"));
        let others: Vec<u32> = self.wins.iter().map(|(id, _)| *id).collect();
        for w in others {
            self.with_win(w, |sh| {
                sh.extra_push = true;
                sh.push_now();
                sh.extra_push = false;
            });
        }
    }

    fn schedule_save(&mut self) {
        if self.save_pending {
            return;
        }
        self.save_pending = true;
        post_ui_delayed(2000, || defer(|sh| sh.save_now()));
    }

    pub fn save_now(&mut self) {
        self.save_pending = false;
        self.settings.save(&profile());
        if let Ok(t) = serde_json::to_string(&self.session.without_private()) {
            let _ = write_atomic(&profile().join("session.json"), t.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn tab_cards_deduplicate_and_reject_stale_or_other_tab() {
        use super::TabCards;
        let mut cards = TabCards::default();
        let a = cards.offer(1, 10, "first");
        assert_eq!(cards.offer(1, 10, "first"), a);
        let b = cards.offer(2, 20, "second");
        assert_ne!(a, b);
        assert_eq!(cards.visible(&[10]).map(|c| c.id).collect::<Vec<_>>(), vec![a]);
        assert!(cards.take(a, &[20]).is_none());
        let changed = cards.offer(1, 10, "new payload");
        assert_ne!(a, changed);
        assert!(cards.take(a, &[10]).is_none());
        assert_eq!(cards.take(b, &[10,20]).unwrap().payload, "second");
        assert!(cards.take(b, &[20]).is_none());
        cards.remove_browser(1);
        assert_eq!(cards.visible(&[10]).count(), 0);
        for i in 1..=30 { cards.offer(i, i as u64, "fixture"); }
        assert_eq!(cards.entries.len(), 16);
    }

    #[test]
    fn single_page_content_insets_match_manual_geometry() {
        use super::{content_insets, CARD_GAP, TOP_BAR_H};
        for top in [CARD_GAP, TOP_BAR_H] {
            for reserve in [0, 420] {
                let l = content_insets(top, false, reserve);
                let r = content_insets(top, true, reserve);
                assert_eq!((l.top, l.left, l.bottom, l.right), (top, 0, CARD_GAP, CARD_GAP + reserve));
                assert_eq!((r.top, r.left, r.bottom, r.right), (top, CARD_GAP + reserve, CARD_GAP, 0));
            }
        }
    }

    #[test]
    fn sidebar_background_messages_do_not_activate_windows() {
        use super::{Command, Shell};
        for raw in [
            r#"{"cmd":"extension_list"}"#,
            r#"{"cmd":"test_note","key":"probe","value":"v"}"#,
            r#"{"cmd":"suggest","q":"chu"}"#,
            r#"{"cmd":"bar_height","px":100}"#,
            r#"{"cmd":"bar_editing","on":true}"#,
            r#"{"cmd":"bar_editing","on":false}"#,
            r#"{"cmd":"peek","on":false}"#,
            r#"{"cmd":"pop_close","name":"dw-sug"}"#,
            r#"{"cmd":"ready"}"#,
        ] {
            let cmd = super::protocol::parse(raw).unwrap();
            assert!(Shell::sidebar_background_command(&cmd), "{cmd:?}");
        }
        for cmd in [Command::NewWindow { space: None }, Command::Go { text: "chu".into(), new_tab: false }, Command::Activate { tab: 1 }] {
            assert!(!Shell::sidebar_background_command(&cmd), "{cmd:?}");
        }
    }

    #[test]
    fn ui_page_check() {
        let sb = "file:///C:/Users/k/AppData/Local/Deskway/ui/sidebar.html";
        assert!(super::is_ui_page(sb, sb));
        assert!(super::is_ui_page("file:///C:/Users/k/AppData/Local/Deskway/ui/settings.html#memory", sb));
        assert!(!super::is_ui_page("file:///C:/Users/k/AppData/Local/Deskway/ui/newtab.html", sb));
        assert!(!super::is_ui_page("file:///C:/evil/settings.html", sb));
        assert!(!super::is_ui_page("https://example.com/sidebar.html", sb));
        assert!(!super::is_ui_page(sb, ""));
        assert!(super::is_ui_page("file:///C:/Users/k/AppData/Local/Deskway/ui/library.html", sb));
    }
}

#[cfg(test)]
mod corner_tests {
    use super::*;

    fn px(png: &[u8], x: u32, y: u32) -> [u8; 4] {
        image::load_from_memory(png).unwrap().to_rgba8().get_pixel(x, y).0
    }

    #[test]
    fn edge_is_one_solid_line() {
        let p = edge_png(0xFF3A63C9, true, 2);
        assert_eq!(px(&p, 0, 0), [0x3A, 0x63, 0xC9, 255]);
        assert_eq!(px(&p, 8191, 1), [0x3A, 0x63, 0xC9, 255]);
        assert_eq!(px(&edge_png(0xFF86A6F0, false, 1), 0, 4095), [0x86, 0xA6, 0xF0, 255]);
        assert!(p.len() < 4096);
    }

    #[test]
    fn card_crossing_page_frame() {
        let page = (264, 8, 560, 754);
        let c = |x, y, width, height| Rect { x, y, width, height };
        assert!(!crosses_frame(&c(272, 52, 340, 124), page, 12)); // thẻ xin quyền nằm gọn trong trang
        assert!(!crosses_frame(&c(900, 52, 340, 124), page, 12)); // thẻ nằm ở trang bên kia
        assert!(crosses_frame(&c(700, 52, 340, 124), page, 12)); // vắt qua cạnh phải
        assert!(crosses_frame(&c(20, 40, 260, 700), page, 12)); // menu lấn vào từ thanh bên
        assert!(crosses_frame(&c(266, 10, 5, 5), page, 12)); // đè lên góc bo
    }

    #[test]
    fn frost_corner_has_no_ring() {
        let p = corner_png(0xFFECEDF1, 0, 8, 0, 1);
        assert_eq!(px(&p, 0, 0), [0xEC, 0xED, 0xF1, 255]); // ngoài cung: màu nền
        assert_eq!(px(&p, 7, 7)[3], 0); // trong cung: trong suốt
    }

    #[test]
    fn calm_corner_ring_meets_the_edges() {
        // Góc trên trái: nét viền chạm hai đầu ảnh, nơi hai cạnh thẳng bắt đầu.
        let p = corner_png(0xFFECEEF2, 0, 12, 0xFF3A63C9, 1);
        assert_eq!(px(&p, 0, 0), [0xEC, 0xEE, 0xF2, 255]);
        assert!(px(&p, 11, 0)[2] > 0xB0 && px(&p, 11, 0)[0] < 0x50 && px(&p, 11, 0)[3] > 200);
        assert!(px(&p, 0, 11)[0] < 0x50 && px(&p, 0, 11)[3] > 200);
        assert_eq!(px(&p, 11, 11)[3], 0);
    }

    #[test]
    fn drop_hint_only_in_calm() {
        let mid = |calm, hint| { let p = drop_preview_png(400, 300, calm, hint); px(&p, 140, 150)[3] };
        assert_eq!(mid(true, true), 255);
        assert!(mid(true, false) < 60 && mid(false, true) < 60);
    }
}

#[cfg(test)]
mod pane_tests {
    use super::*;

    #[test]
    fn pinned_panel_keeps_pages_and_divider_apart_on_either_side() {
        for right in [false, true] {
            for (n, mode) in [(1, 0), (2, 0), (2, 1), (3, 2), (4, 2), (4, 0)] {
                for ratio in [0.05, 0.5, 0.95] {
                    let (panel, reserve) = panel_geometry(1600, 800, 1864, 8, right, true, n, mode).unwrap();
                    assert_eq!(reserve, 420 + CARD_GAP);
                    let pages = reserved_pane_rects(n, mode, 1600, 800, right, ratio, reserve);
                    assert_eq!(pages.len(), n);
                    for page in &pages {
                        assert!(!overlaps(page, &panel));
                        assert!(page.width >= MIN_PANE && page.height > 0);
                        assert!(page.x >= 0 && page.x + page.width <= 1600);
                        let gap = if right { page.x - (panel.x + panel.width) } else { panel.x - (page.x + page.width) };
                        assert!(gap >= CARD_GAP);
                    }
                    if n == 2 && mode == 0 { assert_eq!(pages[1].x - (pages[0].x + pages[0].width), CARD_GAP); }
                }
            }
        }
    }

    #[test]
    fn narrow_panel_floats_and_top_bar_is_clear() {
        for right in [false, true] {
            for (width, n, mode) in [(420, 1, 0), (780, 2, 0), (1200, 4, 0)] {
                let (panel, reserve) = panel_geometry(width, 700, width + 264, TOP_BAR_H, right, true, n, mode).unwrap();
                assert_eq!(reserve, 0);
                assert_eq!(panel.y, TOP_BAR_H);
                assert!(panel.height > PANEL_HEADER_H && panel.x >= 0 && panel.x + panel.width <= width);
                let a = pane_rects(n, mode, width, 700, right, 0.5);
                let b = reserved_pane_rects(n, mode, width, 700, right, 0.5, reserve);
                assert_eq!(a.iter().map(|r| (r.x,r.y,r.width,r.height)).collect::<Vec<_>>(), b.iter().map(|r| (r.x,r.y,r.width,r.height)).collect::<Vec<_>>());
            }
            assert_eq!(panel_geometry(1600, 800, 1864, TOP_BAR_H, right, false, 2, 0).unwrap().1, 0);
            assert!(panel_geometry(100, 700, 500, TOP_BAR_H, right, true, 1, 0).is_none());
            assert!(panel_geometry(1600, 80, 1864, TOP_BAR_H, right, true, 1, 0).is_none());
        }
    }

    #[test]
    fn panel_pin_backward_compatible_and_commands_parse() {
        let mut p: crate::settings::WebPanel = serde_json::from_str(r#"{"name":"Example","url":"https://example.test/"}"#).unwrap();
        assert!(!p.pinned);
        p.pinned = true;
        let mut settings = crate::settings::Settings::default();
        assert!(settings.panels.iter().all(|p| !p.pinned));
        settings.panels.push(p);
        let back: crate::settings::Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(back.panels.last().unwrap().pinned);
        assert_eq!(crate::protocol::parse(r#"{"cmd":"panel_pin","index":0,"on":true}"#), Some(Command::PanelPin { index: 0, on: true }));
        assert_eq!(crate::protocol::parse(r#"{"cmd":"panel_to_tab","index":1}"#), Some(Command::PanelToTab { index: 1 }));
        assert_eq!(crate::protocol::parse(r#"{"cmd":"panel_close","index":2}"#), Some(Command::PanelClose { index: 2 }));
    }

    #[test]
    fn panes_fill_card_area() {
        let one = pane_rects(1, 0, 1000, 700, false, 0.5);
        assert_eq!((one[0].x, one[0].y, one[0].width, one[0].height), (0, 8, 992, 684));
        let cols = pane_rects(3, 0, 1000, 700, false, 0.5);
        assert_eq!(cols.len(), 3);
        assert_eq!(cols[2].x + cols[2].width, 992);
        let rows = pane_rects(2, 1, 1000, 700, true, 0.5);
        assert_eq!((rows[0].x, rows[1].y + rows[1].height), (8, 692));
        let grid = pane_rects(4, 2, 1000, 700, false, 0.5);
        assert_eq!((grid[3].x + grid[3].width, grid[3].y + grid[3].height), (992, 692));
        assert_eq!(pane_rects(2, 2, 1000, 700, false, 0.5)[1].y, 8);
    }

    #[test]
    fn two_panes_follow_ratio() {
        let r = pane_rects(2, 0, 1408, 700, false, 0.6);
        assert_eq!((r[0].width, r[1].x - r[0].x - r[0].width, r[1].x + r[1].width), (835, CARD_GAP, 1400));
        // Kéo sát mép: trang nhỏ vẫn còn đủ MIN_PANE; cửa sổ quá nhỏ thì chia đôi.
        assert_eq!(pane_rects(2, 0, 1408, 700, false, 0.02)[0].width, MIN_PANE);
        assert_eq!(pane_rects(2, 0, 1408, 700, false, 0.99)[1].width, MIN_PANE);
        let t = pane_rects(2, 0, 316, 700, false, 0.9);
        assert_eq!((t[0].width, t[1].width), (150, 150));
        let v = pane_rects(2, 1, 1000, 708, false, 0.3);
        assert!(v[0].height < v[1].height && v[1].y + v[1].height == 700);
    }

    #[test]
    fn narrow_split_width() {
        // Màn hình 1400 (máy 125%): thanh bên đầy đủ thì mỗi trang 560, chỉ còn cột biểu tượng thì 662.
        assert_eq!(pane_width(2, 0, 1400, 264), Some(560));
        assert_eq!(pane_width(2, 0, 1400, ICON_STRIP), Some(662));
        assert!(pane_width(2, 0, 1920, 264).unwrap() > NARROW_PANE);
        assert_eq!(pane_width(2, 1, 1400, 264), None);
        assert_eq!(pane_width(4, 2, 1400, 264), Some(560));
        assert_eq!(pane_width(1, 0, 900, 264), None);
    }
}

/// Tên miền chính (hai phần cuối) để so hai địa chỉ có cùng trang không: mail.google.com và docs.google.com là một.
/// Tham số để Explorer mở thư mục chứa tệp và chọn tệp. Đường dẫn Windows không chứa ngoặc kép; có thì bỏ.
#[cfg_attr(not(windows), allow(dead_code))]
/// Người dùng đã trả lời thẻ hỏi lưu mật khẩu thế nào: nút chìa khoá trên thanh địa chỉ tuỳ theo đó.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoginAfter {
    /// "Không": bấm chìa khoá thì hỏi lại.
    Later,
    /// "Không bao giờ": bấm chìa khoá thì hỏi lại, chọn Lưu thì bỏ trang khỏi danh sách không bao giờ.
    Never,
    /// "Lưu": bấm chìa khoá thì thấy đã lưu và đường tới trang mật khẩu.
    Saved,
}
impl LoginAfter {
    fn word(self) -> &'static str {
        match self { LoginAfter::Later => "later", LoginAfter::Never => "never", LoginAfter::Saved => "saved" }
    }
}

fn explorer_select_arg(path: &str) -> Option<String> {
    if path.is_empty() || path.contains('"') || path.contains('\0') { return None; }
    Some(format!("/select,\"{path}\""))
}

/// Nút chìa khoá hỏi lại lưu mật khẩu còn hiện bao lâu sau khi trả lời thẻ hỏi lưu (Lưu, Không hay Không bao giờ).
const LOGIN_LATER_FOR: std::time::Duration = std::time::Duration::from_secs(600);

/// JS cuộn trang tới kết quả tìm: y, h là vị trí kết quả trong khung trang (DIP), z là mức phóng to của trang.
/// Chỉ cuộn khi kết quả nằm ngoài phần đang thấy; dữ liệu đều là số nên không chèn được gì vào JS.
fn find_reveal_js(y: i32, h: i32, zoom: f64) -> Option<String> {
    if h <= 0 || !zoom.is_finite() || zoom <= 0.0 { return None; }
    let top = (y as f64 / zoom).round() as i64;
    let bottom = ((y + h) as f64 / zoom).round() as i64;
    Some(format!("(()=>{{const t={top},b={bottom},v=innerHeight;if(t<0||b>v-16)scrollBy({{top:t-Math.round(v/3),behavior:'instant'}});}})()"))
}

/// Lời báo khi thoát chế độ ẩn phần tử: chỉ nói phần tử sẽ ẩn khi thật sự đã chọn phần tử nào.
fn zap_done_text(picked: usize) -> &'static str {
    if picked == 0 { tr("Không ẩn phần tử nào") } else { tr("Đã xong. Phần tử ẩn sẽ ẩn mỗi lần mở trang này") }
}

pub(crate) fn site_of(host: &str) -> String {
    let h = host.trim_start_matches("www.");
    let parts: Vec<&str> = h.split('.').collect();
    if parts.len() <= 2 { return h.to_string(); }
    let n = parts.len();
    // Đuôi hai tầng kiểu .com.vn, .co.uk.
    let two = matches!(parts[n - 2], "com" | "co" | "net" | "org" | "gov" | "edu" | "ac");
    let keep = if two && parts[n - 1].len() == 2 { 3 } else { 2 };
    parts[n.saturating_sub(keep)..].join(".")
}

#[cfg(test)]
mod shot_tests {
    #[test]
    fn find_reveal_scrolls_only_numbers() {
        let js = super::find_reveal_js(2400, 18, 1.0).unwrap();
        assert!(js.contains("t=2400,b=2418"), "{js}");
        assert!(super::find_reveal_js(100, 0, 1.0).is_none());
        let js = super::find_reveal_js(1200, 20, 1.2).unwrap();
        assert!(js.contains("t=1000,b=1017"), "{js}");
    }

    #[test]
    fn explorer_select_quotes_only_the_path() {
        assert_eq!(super::explorer_select_arg(r"D:\a\thư mục thử\example-domains.htm").as_deref(),
            Some(r#"/select,"D:\a\thư mục thử\example-domains.htm""#));
        assert_eq!(super::explorer_select_arg(r#"C:\x"y"#), None);
        assert_eq!(super::explorer_select_arg(""), None);
    }

    #[test]
    fn zap_message_only_promises_hiding_when_something_was_picked() {
        assert_eq!(super::zap_done_text(0), "Không ẩn phần tử nào");
        assert_eq!(super::zap_done_text(2), "Đã xong. Phần tử ẩn sẽ ẩn mỗi lần mở trang này");
    }

    use super::*;

    #[test]
    fn page_name_is_cleaned_for_a_file_name() {
        assert_eq!(clean_page_name("  Tin   tức: hôm nay?  "), "Tin tức hôm nay");
        assert_eq!(clean_page_name("a/b\\c*d"), "a b c d");
        assert_eq!(clean_page_name("..."), "");
        assert_eq!(clean_page_name("CON"), "CON_");
        assert_eq!(clean_page_name("com1"), "com1_");
        assert!(clean_page_name(&"x".repeat(200)).chars().count() <= 60);
    }

    #[test]
    fn screenshot_name_has_stamp_and_avoids_taken_paths() {
        assert_eq!(stamp_from_epoch(0), "1970-01-01 00-00-00");
        assert_eq!(stamp_from_epoch(1_767_000_000), "2025-12-29 09-20-00");
        let dir = std::path::Path::new("/tmp");
        let name = "Ảnh chụp example.com 2026-12-29 14-36-05.png";
        assert_eq!(unique_screenshot_path(dir, name, |_| false), dir.join(name));
        let taken = [dir.join(name), dir.join("Ảnh chụp example.com 2026-12-29 14-36-05 (2).png")];
        assert_eq!(
            unique_screenshot_path(dir, name, |p| taken.contains(&p.to_path_buf())),
            dir.join("Ảnh chụp example.com 2026-12-29 14-36-05 (3).png")
        );
    }
}

#[cfg(test)]
mod site_tests {
    #[test]
    fn same_site() {
        assert_eq!(super::site_of("mail.google.com"), "google.com");
        assert_eq!(super::site_of("www.vnexpress.net"), "vnexpress.net");
        assert_eq!(super::site_of("dichvucong.gov.vn"), "dichvucong.gov.vn");
        assert_eq!(super::site_of("a.b.com.vn"), "b.com.vn");
    }
}

impl Shell {
    fn trace_tree(&mut self, why: &str) {
        #[cfg(windows)]
        if let Some(w) = &self.window {
            crate::trace_input::snapshot(raw_hwnd(w) as _, why);
        }
        #[cfg(not(windows))]
        let _ = why;
    }
}

/// Số định danh cửa sổ Windows (HWND) của cửa sổ CEF, cho các API của Windows.
#[cfg(windows)]
fn raw_hwnd(w: &Window) -> isize {
    w.window_handle().0 as isize
}

#[cfg(not(windows))]
fn raw_hwnd(w: &Window) -> isize {
    w.window_handle() as isize
}

#[cfg(test)]
mod m5_tests {
    use super::*;

    #[test]
    fn split_fifth_frame_is_refused() {
        assert!(split_is_full(&[1, 2, 3, 4], 5));
        assert!(!split_is_full(&[1, 2, 3, 4], 4));
        assert!(!split_is_full(&[1, 2, 3], 4));
    }

    #[test]
    fn panel_index_shifts_after_remove() {
        assert_eq!(panel_open_after_remove(Some(2), 0), Some(1));
        assert_eq!(panel_open_after_remove(Some(0), 0), None);
        assert_eq!(panel_open_after_remove(Some(0), 2), Some(0));
        assert_eq!(panel_open_after_remove(None, 1), None);
    }

    #[test]
    fn island_tabs_include_children() {
        let mut s = Session::new();
        let space = s.active_space;
        let a = s.open_tab("https://a.example/", None, true);
        let b = s.open_tab("https://b.example/", None, false);
        let parent = s.group(&[a, b], "cha").unwrap();
        let c = s.open_tab("https://c.example/", None, false);
        let d = s.open_tab("https://d.example/", None, false);
        let e = s.open_tab("https://e.example/", None, false);
        let f = s.open_tab("https://f.example/", None, false);
        let child = s.group(&[c, d, e, f], "con").unwrap();
        assert!(s.set_island_parent(child, Some(parent)));
        let loose = s.open_tab("https://loose.example/", None, false);
        // Cha 2 tab + con 4 tab = 6, đúng số câu hỏi ở thanh bên; tab lẻ không dính.
        assert_eq!(island_tree_tabs(&s, parent), vec![a, b, c, d, e, f]);
        assert_eq!(island_tree_tabs(&s, child), vec![c, d, e, f]);
        assert!(island_tree_tabs(&s, 9999).is_empty());
        // Đóng như Command::CloseIsland: mọi tab vào danh sách mở lại được.
        for t in island_tree_tabs(&s, parent) { s.close_tab(t); }
        assert_eq!(s.order(space), vec![loose]);
        assert_eq!(s.closed.len(), 6);
        s.check().unwrap();
        // Ctrl+Shift+T: tab đóng sau cùng (f) mở lại trước.
        let back = s.reopen_closed().unwrap();
        assert_eq!(s.tabs[&back].url, "https://f.example/");
        assert_eq!(s.closed.len(), 5);
    }
}
