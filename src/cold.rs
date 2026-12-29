//! Tab lạnh: cách giảm RAM mà không đóng tab.
//!
//! Tab ngủ (đóng tiến trình, bấm lại thì tải lại trang) tiết kiệm nhiều nhưng mất trạng thái
//! và phải chờ tải lại, nên chỉ dùng được cho tab bỏ lâu. Tab lạnh nhắm vào khoảng giữa:
//! tab vừa ẩn vài chục giây. Ba bước, theo thứ tự:
//! 1. Báo cho Chromium trong tiến trình đó là máy đang thiếu bộ nhớ (áp lực "critical"):
//!    Blink bỏ ảnh đã giải mã, bộ nhớ đệm phông và tài nguyên, V8 dọn rác và bỏ mã đã biên dịch.
//! 2. Đóng băng trang (vòng đời web "frozen"): JavaScript, hẹn giờ, hoạt hình dừng hẳn,
//!    nên trang không chạm lại vào bộ nhớ vừa dọn.
//! 3. Tiến trình render tự đẩy các trang bộ nhớ của mình ra khỏi RAM đang dùng:
//!    Windows: SetProcessWorkingSetSize(-1, -1), các trang đi vào vùng nén bộ nhớ của Windows 10/11.
//!    Linux: madvise(MADV_PAGEOUT), các trang đi vào zram hoặc swap.
//! Bấm lại tab: trang được rã đông, các trang bộ nhớ quay về khi dùng tới. Không tải lại,
//! giữ nguyên vị trí cuộn, chữ đang gõ, video đang dừng ở đâu.

use cef::*;

pub const MSG_TRIM: &str = "dw.trim";
/// Hỏi tiến trình render của tab: dùng bao nhiêu RAM riêng.
pub const MSG_MEM: &str = "dw.mem";
/// Trả lời: [pid, MB].
pub const MSG_MEM_REPLY: &str = "dw.memr";
/// Tiến trình render báo kết quả đẩy bộ nhớ (chỉ khi chạy thử): pid, thành công, MB trước, MB sau.
pub const MSG_TRIM_REPLY: &str = "dw.trimr";

thread_local! {
    /// Kết quả lần đẩy bộ nhớ gần nhất của tiến trình này: (thành công, MB trước, MB sau).
    pub static LAST_TRIM: std::cell::Cell<(bool, usize, usize)> = const { std::cell::Cell::new((false, 0, 0)) };
}

/// Nhờ tiến trình render của tab báo số RAM riêng của nó.
pub fn ask_mem(browser: &Browser) {
    let Some(frame) = browser.main_frame() else { return };
    if let Some(mut msg) = process_message_create(Some(&CefString::from(MSG_MEM))) {
        frame.send_process_message(ProcessId::RENDERER, Some(&mut msg));
    }
}

/// Chạy trong tiến trình render: số MB bộ nhớ riêng (Private Bytes) của chính tiến trình này.
pub fn private_mb() -> u32 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        unsafe {
            let mut c: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
            c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, c.cb) == 0 {
                return 0;
            }
            return (c.PrivateUsage >> 20) as u32;
        }
    }
    #[cfg(not(windows))]
    {
        // Linux (bài thử): VmRSS trong /proc/self/status, đơn vị kB.
        std::fs::read_to_string("/proc/self/status").ok()
            .and_then(|t| t.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok()))
            .map(|kb| (kb >> 10) as u32).unwrap_or(0)
    }
}

wrap_dev_tools_message_observer! {
    struct ColdObserver;

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            if std::env::var("DESKWAY_SELFTEST").is_ok() {
                let id = browser.map(|b| b.identifier()).unwrap_or(-1);
                let body = result.map(|r| String::from_utf8_lossy(&r[..r.len().min(200)]).to_string()).unwrap_or_default();
                eprintln!("[deskway-cold] devtools browser {id} lệnh {message_id} {} {body}", if success != 0 { "được" } else { "LỖI" });
            }
        }
    }
}

thread_local! {
    static OBSERVERS: std::cell::RefCell<std::collections::HashMap<i32, Registration>> = Default::default();
}

fn observe(browser: &Browser, host: &BrowserHost) {
    if std::env::var("DESKWAY_SELFTEST").is_err() {
        return;
    }
    let id = browser.identifier();
    let _ = OBSERVERS.try_with(|o| {
        let mut o = o.borrow_mut();
        if !o.contains_key(&id) {
            let mut obs = ColdObserver::new();
            if let Some(reg) = host.add_dev_tools_message_observer(Some(&mut obs)) {
                o.insert(id, reg);
            }
        }
    });
}

/// Gửi một lệnh DevTools tới trang của trình duyệt (không cần mở DevTools).
fn devtools(host: &BrowserHost, id: i32, method: &str, params: &[(&str, &str)]) {
    let mut dict = dictionary_value_create();
    if let Some(d) = dict.as_mut() {
        for (k, v) in params {
            d.set_string(Some(&CefString::from(*k)), Some(&CefString::from(*v)));
        }
    }
    host.execute_dev_tools_method(id, Some(&CefString::from(method)), dict.as_mut());
}

/// Chạy một đoạn JavaScript trong trang như thể người dùng vừa bấm (cần cho video nổi).
pub fn eval_gesture(browser: &Browser, expr: &str) {
    let Some(host) = browser.host() else { return };
    let mut dict = dictionary_value_create();
    if let Some(d) = dict.as_mut() {
        d.set_string(Some(&CefString::from("expression")), Some(&CefString::from(expr)));
        d.set_bool(Some(&CefString::from("userGesture")), 1);
    }
    host.execute_dev_tools_method(31, Some(&CefString::from("Runtime.evaluate")), dict.as_mut());
}

/// Bước 1 và 2: xả bộ nhớ đệm, dọn rác, đóng băng.
/// Trang đang giữ kết nối trực tiếp (WebSocket, WebRTC) thì không đóng băng, vì đóng băng làm
/// rớt kết nối: tin nhắn Zalo, Messenger không về nữa. Trang đó vẫn được dọn và đẩy bộ nhớ ra.
pub fn freeze(browser: &Browser, live_connection: bool) {
    let Some(host) = browser.host() else { return };
    observe(browser, &host);
    devtools(&host, 11, "Memory.simulatePressureNotification", &[("level", "critical")]);
    devtools(&host, 12, "HeapProfiler.collectGarbage", &[]);
    if !live_connection {
        devtools(&host, 13, "Page.setWebLifecycleState", &[("state", "frozen")]);
    } else if std::env::var("DESKWAY_SELFTEST").is_ok() {
        eprintln!("[deskway-cold] browser {} giữ kết nối trực tiếp: dọn bộ nhớ, không đóng băng", browser.identifier());
    }
}

/// Bước 3: nhờ tiến trình render của tab tự đẩy bộ nhớ ra vùng nén.
pub fn trim(browser: &Browser) {
    let Some(frame) = browser.main_frame() else { return };
    if let Some(mut msg) = process_message_create(Some(&CefString::from(MSG_TRIM))) {
        frame.send_process_message(ProcessId::RENDERER, Some(&mut msg));
    }
}

/// Rã đông khi người dùng mở lại tab.
pub fn thaw(browser: &Browser) {
    let Some(host) = browser.host() else { return };
    devtools(&host, 14, "Page.setWebLifecycleState", &[("state", "active")]);
}

/// Chạy trong tiến trình render: đẩy bộ nhớ của chính tiến trình này ra khỏi RAM đang dùng.
/// Trả về số byte đã xử lý (ước lượng), để ghi nhật ký.
pub fn trim_self() -> usize {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        let ws = || unsafe {
            let mut c: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb);
            c.WorkingSetSize
        };
        let before = ws();
        // (-1, -1) nghĩa là bỏ hết các trang ra khỏi tập làm việc; Windows nén chúng trong RAM
        // (Memory Compression) hoặc ghi ra pagefile khi cần, và trả lại ngay khi tiến trình dùng tới.
        let ok = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
        let after = ws();
        // Tiến trình render chạy trong sandbox không ghi được file: số liệu cho bài thử gửi về tiến trình chính.
        let _ = LAST_TRIM.try_with(|c| c.set((ok != 0, before >> 20, after >> 20)));
        return before.saturating_sub(after);
    }
    #[cfg(target_os = "linux")]
    {
        let Ok(maps) = std::fs::read_to_string("/proc/self/maps") else { return 0 };
        let mut total = 0usize;
        for line in maps.lines() {
            let mut parts = line.split_whitespace();
            let (Some(range), Some(perms)) = (parts.next(), parts.next()) else { continue };
            let name = line.split_whitespace().nth(5).unwrap_or("");
            // Bỏ vùng không đọc được và vùng đặc biệt của nhân.
            if !perms.starts_with('r') || name.starts_with("[v") {
                continue;
            }
            let Some((a, b)) = range.split_once('-') else { continue };
            let (Ok(a), Ok(b)) = (usize::from_str_radix(a, 16), usize::from_str_radix(b, 16)) else { continue };
            if b <= a {
                continue;
            }
            let r = unsafe { libc::madvise(a as *mut libc::c_void, b - a, libc::MADV_PAGEOUT) };
            if r == 0 {
                total += b - a;
            }
        }
        return total;
    }
    #[allow(unreachable_code)]
    0
}


// ---------------- Chụp màn hình trang (như nút chụp của Zen) ----------------

wrap_dev_tools_message_observer! {
    struct ShotObserver {
        path: std::path::PathBuf,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            if message_id != SHOT_ID.try_with(|s| s.get()).unwrap_or(-1) {
                return;
            }
            let path = self.path.clone();
            let saved = (|| -> Option<()> {
                if success == 0 {
                    return None;
                }
                let v: serde_json::Value = serde_json::from_slice(result?).ok()?;
                use base64::Engine;
                let png = base64::engine::general_purpose::STANDARD.decode(v.get("data")?.as_str()?).ok()?;
                std::fs::write(&path, png).ok()
            })()
            .is_some();
            crate::shell::defer(move |sh| sh.on_screenshot(path, saved));
        }
    }
}

thread_local! {
    static SHOTS: std::cell::RefCell<Vec<Registration>> = Default::default();
    /// Mã DevTools của lần chụp màn hình gần nhất.
    static SHOT_ID: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
}

/// Chụp phần trang đang thấy thành ảnh PNG vào `path`; xong thì báo về vỏ.
/// Trả false khi CEF không nhận lệnh (không có host, hay execute_dev_tools_method trả 0).
pub fn screenshot(browser: &Browser, path: std::path::PathBuf) -> bool {
    let Some(host) = browser.host() else { return false };
    let mut obs = ShotObserver::new(path);
    if let Some(reg) = host.add_dev_tools_message_observer(Some(&mut obs)) {
        // Chỉ giữ một đăng ký: lần chụp trước đã xong, bỏ đi để kết quả mới không ghi đè ảnh cũ.
        let _ = SHOTS.try_with(|s| {
            let mut s = s.borrow_mut();
            s.clear();
            s.push(reg);
        });
    }
    let mut dict = dictionary_value_create();
    if let Some(d) = dict.as_mut() {
        d.set_string(Some(&CefString::from("format")), Some(&CefString::from("png")));
    }
    // Mỗi lần chụp một mã mới, tăng dần (CEF đòi mã không trùng trong một trình duyệt), ở dải riêng
    // để không đụng mã 42 của ảnh nhỏ tab ghim.
    let id = SHOT_ID.try_with(|s| { let n = s.get().max(100_000) + 1; s.set(n); n }).unwrap_or(100_001);
    host.execute_dev_tools_method(id, Some(&CefString::from("Page.captureScreenshot")), dict.as_mut()) != 0
}


// ---------------- Ảnh nhỏ của tab ghim (xem trước khi rê chuột, như Arc) ----------------

wrap_dev_tools_message_observer! {
    struct ThumbObserver {
        tab: crate::model::TabId,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            if message_id != 42 {
                return;
            }
            if success == 0 {
                let tab = self.tab;
                crate::shell::defer(move |sh| sh.thumb_failed(tab));
                return;
            }
            let Some(data) = result
                .and_then(|r| serde_json::from_slice::<serde_json::Value>(r).ok())
                .and_then(|v| v.get("data").and_then(|d| d.as_str()).map(|d| d.to_string()))
            else {
                return;
            };
            let tab = self.tab;
            std::thread::spawn(move || {
                let small = shrink_thumb(&data);
                crate::shell::defer(move |sh| match small {
                    Some(d) => sh.on_thumb(tab, d),
                    None => sh.thumb_failed(tab),
                });
            });
        }
    }
}

thread_local! {
    static THUMBS: std::cell::RefCell<std::collections::HashMap<i32, Registration>> = Default::default();
}

/// Chụp ảnh tab đang hiện cho mặt bàn và xem trước tab ghim.
/// Chụp nguyên cỡ, không dùng `clip`/`scale` của DevTools: với `clip` có `scale`, Chromium tạm đổi cỡ hiển thị
/// của trang (giả lập thiết bị) rồi chờ khung hình mới để trả lại; tab bị ẩn hay chuyển trang giữa chừng thì
/// không có khung hình, trang kẹt ở nửa cỡ (lỗi 0.2.69). Ảnh được thu nhỏ sau, ở luồng riêng (`shrink_thumb`).
pub fn thumb(browser: &Browser, tab: crate::model::TabId, _width: f64, _height: f64) {
    let Some(host) = browser.host() else { return };
    let id = browser.identifier();
    let mut obs = ThumbObserver::new(tab);
    if let Some(reg) = host.add_dev_tools_message_observer(Some(&mut obs)) {
        let _ = THUMBS.try_with(|t| {
            t.borrow_mut().insert(id, reg);
        });
    }
    let mut dict = dictionary_value_create();
    if let Some(d) = dict.as_mut() {
        d.set_string(Some(&CefString::from("format")), Some(&CefString::from("jpeg")));
        d.set_int(Some(&CefString::from("quality")), 70);
        d.set_bool(Some(&CefString::from("optimizeForSpeed")), 1);
    }
    host.execute_dev_tools_method(42, Some(&CefString::from("Page.captureScreenshot")), dict.as_mut());
}

/// Trả trang về đúng cỡ nếu nó đang kẹt ở cỡ giả lập (tab chụp bằng bản 0.2.69 trở về trước, hay lần chụp
/// không bao giờ xong). Đặt cỡ bằng chính cỡ khung rồi bỏ giả lập: không đổi gì nếu trang vốn đúng cỡ.
pub fn heal_scale(browser: &Browser, width: i32, height: i32) {
    let Some(host) = browser.host() else { return };
    let mut dict = dictionary_value_create();
    if let Some(d) = dict.as_mut() {
        d.set_int(Some(&CefString::from("width")), width.max(1));
        d.set_int(Some(&CefString::from("height")), height.max(1));
        d.set_double(Some(&CefString::from("deviceScaleFactor")), 0.0);
        d.set_bool(Some(&CefString::from("mobile")), 0);
    }
    host.execute_dev_tools_method(43, Some(&CefString::from("Emulation.setDeviceMetricsOverride")), dict.as_mut());
    host.execute_dev_tools_method(44, Some(&CefString::from("Emulation.clearDeviceMetricsOverride")), None);
}

/// Thu ảnh chụp nguyên cỡ (JPEG base64) về ảnh nhỏ cho mặt bàn: lấy phần đầu trang tỉ lệ khoảng 16:10,
/// rộng 480 px. Chạy ở luồng riêng, không chặn giao diện.
pub fn shrink_thumb(b64: &str) -> Option<String> {
    use base64::Engine;
    let raw = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    let img = image::load_from_memory_with_format(&raw, image::ImageFormat::Jpeg).ok()?;
    let (w, h) = (img.width(), img.height());
    if w < 8 || h < 8 {
        return None;
    }
    let ch = ((w as f64 * 0.62) as u32).min(h);
    let tw = w.min(480);
    let th = ((ch as f64) * tw as f64 / w as f64).round().max(1.0) as u32;
    let small = img.crop_imm(0, 0, w, ch).resize_exact(tw, th, image::imageops::FilterType::Triangle).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 62).encode_image(&small).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(out))
}
