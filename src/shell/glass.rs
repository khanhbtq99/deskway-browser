//! Theme Liquid Glass: nền là một tấm ảnh phủ kín cửa sổ. Thanh bên, thanh trên và trang tab mới là những trang riêng, mỗi trang
//! tự vẽ phần ảnh của mình, nên phải biết mình nằm ở đâu trong cửa sổ. Ở đây còn có chỗ nhận ảnh nền của người dùng.
//! Theme khác không chạy qua hàm nào trong file này (chỉ tốn một phép so chuỗi).
use super::*;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

static PENDING: AtomicBool = AtomicBool::new(false);
/// Ảnh của người dùng tới từng khúc base64 (mỗi lệnh từ trang tối đa 64 KB).
const PIECE_MAX: usize = 60 * 1024;
const PICTURE_MAX: usize = 9 * 1024 * 1024;
const SIDE_MAX: u32 = 4096;
const OWN_JS: &str = "own.js";
const OWN_SMALL: &str = "own-nho.jpg";

/// Ảnh đang nhận dở, của đúng một trang Cài đặt.
#[derive(Default)]
pub(super) struct Upload {
    browser: i32,
    total: u32,
    next: u32,
    data: String,
}

impl Upload {
    /// Nhận một khúc. None: chưa đủ; Some(Ok): đủ; Some(Err): sai thứ tự hoặc quá lớn, bỏ hết.
    pub(super) fn piece(&mut self, browser: i32, seq: u32, total: u32, data: &str) -> Option<Result<String, ()>> {
        if seq == 0 {
            *self = Upload { browser, total, next: 0, data: String::new() };
        }
        let fits = total > 0 && data.len() <= PIECE_MAX && self.data.len() + data.len() <= PICTURE_MAX;
        if self.browser != browser || self.total != total || self.next != seq || seq >= total || !fits {
            *self = Upload::default();
            return Some(Err(()));
        }
        self.data.push_str(data);
        self.next += 1;
        (self.next == total).then(|| Ok(std::mem::take(self).data))
    }
}

/// Trang của Deskway vẽ ảnh nền: tab mới, Cài đặt, Thư viện.
pub(super) fn paints_wall(url: &str) -> bool {
    url.is_empty() || url.starts_with(SETTINGS_URL) || url.starts_with(LIBRARY_URL)
}

fn pics_dir() -> PathBuf {
    profile().join("ui").join("pics")
}

/// Kiểm ảnh bằng cách giải mã thật rồi cất vào hồ sơ: một bản để vẽ nền, một bản nhỏ cho ô chọn ảnh trong Cài đặt.
/// Ảnh cất đi được nén lại từ chính các điểm ảnh vừa giải mã, nên không byte nào của file gốc (vị trí chụp, thông tin máy ảnh,
/// phần thừa) còn lại. Ở đây mới ghi ra file tạm của lượt này; `commit_picture` mới đưa vào dùng.
pub(super) fn prepare_picture(dir: &Path, b64: &str, gen: u64) -> Option<()> {
    use base64::Engine;
    let b = base64::engine::general_purpose::STANDARD;
    let raw = b.decode(b64).ok()?;
    let mut rd = image::ImageReader::with_format(std::io::Cursor::new(&raw), image::ImageFormat::Jpeg);
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(SIDE_MAX);
    lim.max_image_height = Some(SIDE_MAX);
    lim.max_alloc = Some(128 * 1024 * 1024);
    rd.limits(lim);
    let img = rd.decode().ok()?;
    if img.width() < 16 || img.height() < 16 {
        return None;
    }
    drop(raw);
    let jpeg = |img: &image::RgbImage, q| {
        let mut out = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, q).encode_image(img).ok().map(|_| out)
    };
    let small = jpeg(&img.resize_to_fill(320, 196, image::imageops::FilterType::Triangle).to_rgb8(), 82)?;
    let big = jpeg(&img.into_rgb8(), 88)?;
    std::fs::create_dir_all(dir).ok()?;
    // Trang file:// không đọc được điểm ảnh của file ảnh, nên ảnh nằm trong một file JS nhỏ (xem ui::pictures).
    let [js, thumb] = temp_files(dir, gen);
    let ok = std::fs::write(&js, crate::ui::picture_js("own", &b.encode(big))).and_then(|_| std::fs::write(&thumb, small)).is_ok();
    if !ok {
        drop_picture(dir, gen);
    }
    ok.then_some(())
}

fn temp_files(dir: &Path, gen: u64) -> [PathBuf; 2] {
    [dir.join(format!("{OWN_JS}.{gen}.moi")), dir.join(format!("{OWN_SMALL}.{gen}.moi"))]
}

/// Đưa ảnh vừa chuẩn bị vào dùng, cả hai file. Hỏng giữa chừng thì bỏ cả hai, không để ảnh lớn và ảnh nhỏ lệch nhau.
pub(super) fn commit_picture(dir: &Path, gen: u64) -> bool {
    let [js, thumb] = temp_files(dir, gen);
    let ok = js.exists() && std::fs::rename(&thumb, dir.join(OWN_SMALL)).is_ok() && std::fs::rename(&js, dir.join(OWN_JS)).is_ok();
    drop_picture(dir, gen);
    ok
}

/// Bỏ file tạm của một lượt.
pub(super) fn drop_picture(dir: &Path, gen: u64) {
    for f in temp_files(dir, gen) {
        let _ = std::fs::remove_file(f);
    }
}

impl Shell {
    fn glass(&self) -> bool {
        self.settings.look == "glass"
    }

    /// Cửa sổ chỉ hiện một trang của Deskway: trang tràn sát mép, ảnh nền liền một mảnh với thanh bên. Trang web thì vẫn là
    /// một thẻ có khung như mọi theme.
    pub(super) fn glass_flush(&self) -> bool {
        if !self.glass() || self.panel_reserve() != 0 {
            return false;
        }
        match self.visible_tabs().as_slice() {
            [t] => self.session.tabs.get(t).is_some_and(|t| paints_wall(&t.url)),
            _ => false,
        }
    }

    /// Lề của khung nội dung khi trang tràn sát mép.
    pub(super) fn glass_insets(&self) -> Option<Insets> {
        self.glass_flush().then(|| Insets { top: if top_inset() == TOP_BAR_H { TOP_BAR_H } else { 0 }, left: 0, bottom: 0, right: 0 })
    }

    /// Tab vừa đổi giữa trang của Deskway và trang web: đặt lại khung quanh trang.
    pub(super) fn glass_on_url(&self, tab: TabId, before: bool, after: bool) {
        if self.glass() && before != after && self.visible_all().contains(&tab) {
            post_ui(|| defer(|sh| sh.regrid()));
        }
    }

    /// Báo lại vị trí ở lượt sau của vòng sự kiện: lúc đó bố cục đã xếp xong. Gọi bao nhiêu lần cũng chỉ chạy một lượt.
    pub(super) fn schedule_glass(&self) {
        if !self.glass() || PENDING.swap(true, Ordering::Relaxed) {
            return;
        }
        post_ui(|| defer(|sh| {
            PENDING.store(false, Ordering::Relaxed);
            sh.push_glass();
            let others: Vec<u32> = sh.wins.iter().map(|(id, _)| *id).collect();
            for w in others {
                sh.with_win(w, |sh| sh.push_glass());
            }
        }));
    }

    /// Trang vừa tải lại thì quên vị trí đã gửi.
    pub(super) fn glass_forget(&self, browser: i32) {
        self.glass_sent.borrow_mut().remove(&browser);
        self.schedule_glass();
    }

    pub(super) fn glass_forget_all(&self) {
        self.glass_sent.borrow_mut().clear();
        self.schedule_glass();
    }

    fn push_glass(&self) {
        if !self.glass() {
            return;
        }
        let Some(w) = self.window.clone() else { return };
        let c = w.client_area_bounds_in_screen();
        if c.width <= 0 || c.height <= 0 || w.is_minimized() != 0 {
            return;
        }
        // Các cửa sổ con của thanh bên do thanh bên vẽ hộ, nên vị trí của chúng đi chung một lời gọi.
        let pops: serde_json::Map<String, serde_json::Value> = self.pops.iter().filter(|p| p.shown).map(|p| {
            let b = p.ctrl.bounds();
            (p.name.clone(), serde_json::json!([b.x, b.y]))
        }).collect();
        let mut views: Vec<(BrowserView, String)> = vec![];
        if let Some(sb) = &self.sidebar {
            views.push((sb.clone(), serde_json::Value::Object(pops).to_string()));
        }
        for t in self.visible_tabs() {
            if self.session.tabs.get(&t).is_some_and(|t| paints_wall(&t.url)) {
                if let Some(v) = self.live.get(&t) {
                    views.push((v.clone(), "null".into()));
                }
            }
        }
        for (view, pops) in views {
            let (Some(b), v) = (view.browser(), View::from(&view)) else { continue };
            let (o, s) = (Self::view_origin_in_window(&w, &v), v.bounds());
            if s.width <= 0 || s.height <= 0 {
                continue;
            }
            let js = format!("window.__dwAt&&__dwAt({},{},{},{},{},{pops})", o.x, o.y, c.width, c.height, s.width);
            let id = b.identifier();
            if self.glass_sent.borrow().get(&id) == Some(&js) {
                continue;
            }
            let Some(f) = b.main_frame() else { continue };
            f.execute_java_script(Some(&cs(&js)), Some(&cs("deskway://glass")), 0);
            self.glass_sent.borrow_mut().insert(id, js);
        }
    }

    /// Trang Cài đặt gửi ảnh nền lên. Chỉ nhận từ đúng tab Cài đặt, không nhận từ trang web hay thanh bên. Ảnh nền là cài đặt
    /// chung của cả Deskway, nên ở không gian riêng tư thì không thêm hay xoá ảnh trên máy.
    pub(super) fn glass_picture(&mut self, browser: i32, seq: u32, total: u32, data: String) {
        if !self.may_change_picture(browser) {
            return self.glass_reply(browser, false);
        }
        match self.glass_upload.piece(browser, seq, total, &data) {
            None => {}
            Some(Err(())) => self.glass_reply(browser, false),
            Some(Ok(b64)) => {
                // Mỗi lần chọn hay bỏ ảnh là một lượt mới: lượt cũ về trễ thì bỏ, ảnh đã bỏ không hiện lại.
                self.glass_gen += 1;
                let gen = self.glass_gen;
                std::thread::spawn(move || {
                    let ready = prepare_picture(&pics_dir(), &b64, gen).is_some();
                    post_ui(move || defer(move |sh| {
                        let ok = ready && sh.glass_gen == gen && commit_picture(&pics_dir(), gen);
                        drop_picture(&pics_dir(), gen);
                        if ok {
                            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(1);
                            sh.settings.glass_own = now;
                            sh.settings.glass_pic = "own".into();
                            sh.glass_saved();
                        }
                        sh.glass_reply(browser, ok);
                    }));
                });
            }
        }
    }

    /// Bỏ ảnh của người dùng: xoá khỏi máy và về ảnh có sẵn.
    pub(super) fn glass_picture_remove(&mut self, browser: i32) {
        if !self.may_change_picture(browser) {
            return;
        }
        self.glass_gen += 1;
        for f in [OWN_JS, OWN_SMALL] {
            let _ = std::fs::remove_file(pics_dir().join(f));
        }
        self.settings.glass_own = 0;
        if self.settings.glass_pic == "own" {
            self.settings.glass_pic = crate::settings::Settings::default().glass_pic;
        }
        self.glass_saved();
    }

    fn glass_saved(&mut self) {
        crate::set_settings_global(self.settings.clone());
        self.settings.save(&profile());
        self.schedule_push();
    }

    fn is_settings_tab(&self, browser: i32) -> bool {
        self.tab_of(browser).and_then(|t| self.session.tabs.get(&t)).is_some_and(|t| t.url.starts_with(SETTINGS_URL))
    }

    fn may_change_picture(&self, browser: i32) -> bool {
        self.is_settings_tab(browser) && self.tab_of(browser).is_some_and(|t| self.session.profile_of(t) != "private")
    }

    fn glass_reply(&self, browser: i32, ok: bool) {
        if !self.is_settings_tab(browser) {
            return;
        }
        if let Some(f) = self.browser_by_id(browser).and_then(|b| b.main_frame()) {
            f.execute_java_script(Some(&cs(&format!("window.__dw&&__dw.glassPic&&__dw.glassPic({ok})"))), Some(&cs("deskway://glass")), 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg(w: u32, h: u32) -> String {
        use base64::Engine;
        let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([x as u8, y as u8, 120]));
        let mut out = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80).encode_image(&img).unwrap();
        base64::engine::general_purpose::STANDARD.encode(out)
    }

    #[test]
    fn only_deskway_pages_paint_the_wall() {
        for u in ["", "deskway://settings", "deskway://settings#look", "deskway://library"] {
            assert!(paints_wall(u), "{u}");
        }
        for u in ["https://a.vn/", "deskway://ai", "https://a.vn/?u=deskway://settings"] {
            assert!(!paints_wall(u), "{u}");
        }
    }

    #[test]
    fn pieces_must_come_in_order_from_one_page() {
        let mut u = Upload::default();
        assert_eq!(u.piece(7, 0, 2, "ab"), None);
        assert_eq!(u.piece(7, 1, 2, "cd"), Some(Ok("abcd".into())));
        // Sai thứ tự, trang khác chen vào, quá nhiều khúc, khúc quá lớn: bỏ hết.
        assert_eq!(u.piece(7, 1, 2, "x"), Some(Err(())));
        assert_eq!(u.piece(7, 0, 3, "x"), None);
        assert_eq!(u.piece(8, 1, 3, "x"), Some(Err(())));
        assert_eq!(u.piece(7, 2, 3, "x"), Some(Err(())));
        assert_eq!(u.piece(7, 0, 0, ""), Some(Err(())));
        assert_eq!(u.piece(7, 0, 1, &"a".repeat(PIECE_MAX + 1)), Some(Err(())));
        let big = "a".repeat(PIECE_MAX);
        let mut seq = 0;
        while u.piece(7, seq, 1000, &big).is_none() { seq += 1; }
        assert!((seq as usize) * PIECE_MAX <= PICTURE_MAX);
        // Gửi lại từ đầu thì được.
        assert_eq!(u.piece(7, 0, 1, "ok"), Some(Ok("ok".into())));
    }

    #[test]
    fn own_picture_is_checked_and_kept_whole() {
        let dir = std::env::temp_dir().join(format!("deskway-anh-nen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let good = jpeg(200, 100);
        let store = |b64: &str, gen| prepare_picture(&dir, b64, gen).is_some() && commit_picture(&dir, gen);
        let saved = || {
            use base64::Engine;
            let js = String::from_utf8(std::fs::read(dir.join(OWN_JS)).unwrap()).unwrap();
            let b64 = js.split('"').nth(3).unwrap().to_string();
            base64::engine::general_purpose::STANDARD.decode(b64).unwrap()
        };
        let files = || std::fs::read_dir(&dir).unwrap().count();
        assert!(store(&good, 1));
        let first = std::fs::read(dir.join(OWN_JS)).unwrap();
        assert_eq!(image::load_from_memory(&saved()).map(|i| (i.width(), i.height())).unwrap(), (200, 100));
        assert_eq!(files(), 2);
        assert!(image::load_from_memory(&std::fs::read(dir.join(OWN_SMALL)).unwrap()).is_ok());
        // Không phải ảnh, ảnh hỏng, ảnh quá nhỏ hay quá rộng: không nhận, ảnh đang dùng còn nguyên.
        use base64::Engine;
        let b = base64::engine::general_purpose::STANDARD;
        for bad in ["@@@".to_string(), b.encode(b"<script>alert(1)</script>"), jpeg(4, 4), jpeg(5000, 20)] {
            assert!(!store(&bad, 2));
            assert_eq!(std::fs::read(dir.join(OWN_JS)).unwrap(), first);
        }
        // Ảnh cụt: hoặc không nhận, hoặc cất thành một ảnh lành lặn.
        if store(&good[..good.len() / 2 / 4 * 4], 3) {
            assert!(saved().ends_with(&[0xff, 0xd9]) && image::load_from_memory(&saved()).is_ok());
        }
        // Thông tin máy ảnh và phần thừa nhét trong file gốc không còn trong file cất.
        let mut raw = b.decode(&good).unwrap();
        let note = b"Exif\0\0GPS 21.02N 105.85E";
        let mut app1 = vec![0xff, 0xe1, 0, (note.len() + 2) as u8];
        app1.extend_from_slice(note);
        raw.splice(2..2, app1);
        raw.extend_from_slice(b"GPS thua");
        assert!(store(&b.encode(&raw), 4));
        assert!(!saved().windows(3).any(|w| w == b"GPS") && !saved().windows(4).any(|w| w == b"Exif"));
        // Bỏ ảnh khi lượt ghi còn dở: lượt đó không để lại gì.
        let now = std::fs::read(dir.join(OWN_JS)).unwrap();
        assert!(prepare_picture(&dir, &jpeg(300, 200), 5).is_some());
        assert_eq!(std::fs::read(dir.join(OWN_JS)).unwrap(), now);
        drop_picture(&dir, 5);
        assert!(!commit_picture(&dir, 5));
        assert_eq!((files(), std::fs::read(dir.join(OWN_JS)).unwrap() == now), (2, true));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
