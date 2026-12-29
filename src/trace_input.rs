//! Công tắc chẩn đoán cuộn và trackpad (tắt sẵn). Bật bằng biến môi trường DESKWAY_TRACE_INPUT=1 trước khi mở
//! Deskway. Ghi ra %LOCALAPPDATA%\Deskway\trace-input-<giờ>.txt các tin Windows về con trỏ, bánh xe, chạm,
//! đổi focus/kích hoạt và đổi vị trí cửa sổ trên luồng giao diện, kèm lớp cửa sổ nhận, độ trễ trong hàng đợi
//! và những lúc luồng giao diện bận. Không ghi địa chỉ trang, tiêu đề cửa sổ hay phím gõ. Tự dừng sau 3 phút
//! hoặc 20 MB.

#[cfg(windows)]
mod imp {
    use std::collections::HashMap;
    use std::io::Write;
    use std::sync::Mutex;
    use std::time::Instant;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::Pointer::GetPointerType;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    struct Trace {
        out: std::io::BufWriter<std::fs::File>,
        start: Instant,
        bytes: u64,
        classes: HashMap<isize, String>,
        last_tick: Option<Instant>,
        hooks: Vec<isize>,
        timer: usize,
        done: bool,
        path: std::path::PathBuf,
    }

    static TRACE: Mutex<Option<Trace>> = Mutex::new(None);
    const LIMIT_BYTES: u64 = 20 * 1024 * 1024;
    const LIMIT_SECS: u64 = 180;

    fn name(msg: u32) -> Option<&'static str> {
        Some(match msg {
            0x0005 => "WM_SIZE",
            0x0006 => "WM_ACTIVATE",
            0x0007 => "WM_SETFOCUS",
            0x0008 => "WM_KILLFOCUS",
            0x0018 => "WM_SHOWWINDOW",
            0x001C => "WM_ACTIVATEAPP",
            0x0021 => "WM_MOUSEACTIVATE",
            0x0046 => "WM_WINDOWPOSCHANGING",
            0x0047 => "WM_WINDOWPOSCHANGED",
            0x0119 => "WM_GESTURE",
            0x011A => "WM_GESTURENOTIFY",
            0x020A => "WM_MOUSEWHEEL",
            0x020E => "WM_MOUSEHWHEEL",
            0x0210 => "WM_PARENTNOTIFY",
            0x0215 => "WM_CAPTURECHANGED",
            0x0240 => "WM_TOUCH",
            0x0241 => "WM_NCPOINTERUPDATE",
            0x0242 => "WM_NCPOINTERDOWN",
            0x0243 => "WM_NCPOINTERUP",
            0x0245 => "WM_POINTERUPDATE",
            0x0246 => "WM_POINTERDOWN",
            0x0247 => "WM_POINTERUP",
            0x0249 => "WM_POINTERENTER",
            0x024A => "WM_POINTERLEAVE",
            0x024B => "WM_POINTERACTIVATE",
            0x024C => "WM_POINTERCAPTURECHANGED",
            0x024D => "WM_TOUCHHITTESTING",
            0x024E => "WM_POINTERWHEEL",
            0x024F => "WM_POINTERHWHEEL",
            0x0250 => "DM_POINTERHITTEST",
            0x0251 => "WM_POINTERROUTEDTO",
            0x0252 => "WM_POINTERROUTEDAWAY",
            0x0253 => "WM_POINTERROUTEDRELEASED",
            0x02A1 => "WM_MOUSEHOVER",
            0x02A3 => "WM_MOUSELEAVE",
            0x0002 => "WM_DESTROY",
            0x0001 => "WM_CREATE",
            _ => return None,
        })
    }

    fn class_of(t: &mut Trace, hwnd: HWND) -> String {
        let k = hwnd as isize;
        if let Some(c) = t.classes.get(&k) {
            return c.clone();
        }
        let mut buf = [0u16; 128];
        let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        let c = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        t.classes.insert(k, c.clone());
        c
    }

    fn detail(msg: u32, w: WPARAM, l: LPARAM) -> String {
        let x = (l & 0xFFFF) as u16 as i16;
        let y = ((l >> 16) & 0xFFFF) as u16 as i16;
        match msg {
            0x020A | 0x020E => format!("delta={} keys={:#x} x={x} y={y}", ((w >> 16) & 0xFFFF) as u16 as i16, w & 0xFFFF),
            0x0245..=0x0253 if msg != 0x024D => {
                let id = (w & 0xFFFF) as u32;
                let mut kind = 0i32;
                let ok = unsafe { GetPointerType(id, &mut kind as *mut i32 as *mut _) } != 0;
                let kind = if !ok { "?" } else { match kind { 1 => "pointer", 2 => "touch", 3 => "pen", 4 => "mouse", 5 => "touchpad", _ => "?" } };
                let extra = if msg == 0x024E || msg == 0x024F { format!(" delta={}", ((w >> 16) & 0xFFFF) as u16 as i16) } else { format!(" flags={:#x}", (w >> 16) & 0xFFFF) };
                format!("id={id} type={kind}{extra} x={x} y={y}")
            }
            0x0046 | 0x0047 => {
                let p = l as *const WINDOWPOS;
                if p.is_null() { return String::new(); }
                let p = unsafe { &*p };
                format!("x={} y={} w={} h={} flags={:#x}", p.x, p.y, p.cx, p.cy, p.flags)
            }
            0x0018 => format!("show={w}"),
            0x0006 => format!("state={}", w & 0xFFFF),
            0x0007 | 0x0008 | 0x0215 => format!("other={:#x}", l),
            0x0210 => format!("event={:#x}", w & 0xFFFF),
            _ => String::new(),
        }
    }

    fn write_line(t: &mut Trace, line: &str) {
        if t.done {
            return;
        }
        let ms = t.start.elapsed().as_secs_f64() * 1000.0;
        let s = format!("{ms:.1}\t{line}\n");
        t.bytes += s.len() as u64;
        let _ = t.out.write_all(s.as_bytes());
        if t.bytes > LIMIT_BYTES || t.start.elapsed().as_secs() > LIMIT_SECS {
            let _ = t.out.write_all(b"# dung: du gioi han\n");
            let _ = t.out.flush();
            t.done = true;
        }
    }

    fn record(kind: &str, hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM, queued_ms: Option<i64>) {
        let Some(n) = name(msg) else { return };
        // Tin chuột thường dồn dày: chỉ ghi khi luồng giao diện xử lý được (không khoá chờ).
        let Ok(mut g) = TRACE.try_lock() else { return };
        let Some(t) = g.as_mut() else { return };
        if t.done {
            return;
        }
        let c = class_of(t, hwnd);
        let q = queued_ms.map(|q| format!(" queued={q}ms")).unwrap_or_default();
        let line = format!("{kind}\t{n}\t{:#x}\t{c}\t{}{q}", hwnd as isize, detail(msg, w, l));
        write_line(t, &line);
    }

    unsafe extern "system" fn get_msg(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        if code >= 0 && w == PM_REMOVE as usize && l != 0 {
            let m = &*(l as *const MSG);
            let now = GetTickCount();
            let q = now.wrapping_sub(m.time as u32) as i64;
            record("post", m.hwnd, m.message, m.wParam, m.lParam, Some(q));
        }
        CallNextHookEx(std::ptr::null_mut(), code, w, l)
    }

    unsafe extern "system" fn call_wnd(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        if code >= 0 && l != 0 {
            let c = &*(l as *const CWPSTRUCT);
            record("send", c.hwnd, c.message, c.wParam, c.lParam, None);
        }
        CallNextHookEx(std::ptr::null_mut(), code, w, l)
    }

    unsafe extern "system" fn tick(_h: HWND, _m: u32, _id: usize, _t: u32) {
        let Ok(mut g) = TRACE.try_lock() else { return };
        let Some(t) = g.as_mut() else { return };
        let now = Instant::now();
        if let Some(last) = t.last_tick {
            let gap = now.duration_since(last).as_millis();
            // Hẹn 50 ms; trễ hơn 100 ms nghĩa là luồng giao diện bị bận chừng ấy.
            if gap > 100 {
                write_line(t, &format!("ui\tbusy\tgap={gap}ms"));
            }
        }
        t.last_tick = Some(now);
        if !t.done && t.start.elapsed().as_secs() >= LIMIT_SECS {
            let _ = t.out.write_all(b"# dung: het 3 phut\n");
            t.done = true;
        }
        let _ = t.out.flush();
        if t.done {
            for h in t.hooks.drain(..) {
                UnhookWindowsHookEx(h as HHOOK);
            }
            if t.timer != 0 {
                KillTimer(std::ptr::null_mut(), t.timer);
                t.timer = 0;
            }
        }
    }

    unsafe extern "system" fn enum_child(h: HWND, l: LPARAM) -> i32 {
        let v = &mut *(l as *mut Vec<HWND>);
        v.push(h);
        1
    }

    /// Ghi cây cửa sổ con của một cửa sổ (lớp, vị trí, ẩn hiện), không ghi tiêu đề.
    pub fn snapshot(top: HWND, why: &str) {
        let mut kids: Vec<HWND> = Vec::new();
        unsafe { EnumChildWindows(top, Some(enum_child), &mut kids as *mut Vec<HWND> as LPARAM) };
        let Ok(mut g) = TRACE.lock() else { return };
        let Some(t) = g.as_mut() else { return };
        write_line(t, &format!("tree\t{why}\t{} cua so con", kids.len()));
        for h in std::iter::once(top).chain(kids) {
            let mut r = windows_sys::Win32::Foundation::RECT { left: 0, top: 0, right: 0, bottom: 0 };
            unsafe { GetWindowRect(h, &mut r) };
            let vis = unsafe { IsWindowVisible(h) } != 0;
            let parent = unsafe { GetParent(h) } as isize;
            let c = class_of(t, h);
            write_line(t, &format!("tree\t{:#x}\t{c}\tparent={parent:#x}\tvisible={vis}\t{},{} {}x{}", h as isize, r.left, r.top, r.right - r.left, r.bottom - r.top));
        }
    }

    /// Lúc mở Deskway: bật khi có biến DESKWAY_TRACE_INPUT=1.
    pub fn start(dir: &std::path::Path) {
        if std::env::var("DESKWAY_TRACE_INPUT").map(|v| v.trim() != "1").unwrap_or(true) {
            return;
        }
        match begin(dir, "bien moi truong") {
            Ok(p) => eprintln!("[deskway-trace] {}", p.display()),
            Err(e) => eprintln!("[deskway-trace] loi {e}"),
        }
    }

    /// Bắt đầu ghi ngay (gọi trên luồng giao diện, vì móc tin chỉ bắt tin của luồng gọi). Đang ghi thì
    /// dừng lần cũ và mở tệp mới. Trả về tệp đang ghi, hoặc lý do không ghi được.
    pub fn begin(dir: &std::path::Path, why: &str) -> Result<std::path::PathBuf, String> {
        stop();
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("trace-input-{stamp}.txt"));
        let f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
        let mut t = Trace { out: std::io::BufWriter::new(f), start: Instant::now(), bytes: 0, classes: HashMap::new(), last_tick: None, hooks: Vec::new(), timer: 0, done: false, path: path.clone() };
        let flags = std::env::var("DESKWAY_CHROMIUM_FLAGS").unwrap_or_default();
        // Chỉ ghi tên cờ, không ghi giá trị dài.
        let flags: Vec<&str> = flags.split_whitespace().map(|f| f.split('=').next().unwrap_or(f)).collect();
        write_line(&mut t, &format!("# Deskway {} trace input; bat tu: {why}; co: {}", crate::update::VERSION, flags.join(" ")));
        write_line(&mut t, "# cot: ms tu luc bat | post (qua hang doi) hay send (goi thang) | tin | cua so | lop | chi tiet");
        unsafe {
            let tid = GetCurrentThreadId();
            let a = SetWindowsHookExW(WH_GETMESSAGE, Some(get_msg), std::ptr::null_mut(), tid);
            let b = SetWindowsHookExW(WH_CALLWNDPROC, Some(call_wnd), std::ptr::null_mut(), tid);
            for h in [a, b] {
                if !h.is_null() {
                    t.hooks.push(h as isize);
                }
            }
            t.timer = SetTimer(std::ptr::null_mut(), 0, 50, Some(tick));
        }
        let n = t.hooks.len();
        write_line(&mut t, &format!("# hook: {n} / 2"));
        let _ = t.out.flush();
        if n == 0 {
            unsafe { KillTimer(std::ptr::null_mut(), t.timer) };
            return Err("Windows không cho móc tin".into());
        }
        *TRACE.lock().map_err(|_| "khoá hỏng".to_string())? = Some(t);
        Ok(path)
    }

    /// Dừng ghi (nếu đang ghi), gỡ móc tin và ghi hết ra tệp.
    pub fn stop() {
        let Ok(mut g) = TRACE.lock() else { return };
        if let Some(t) = g.as_mut() {
            if !t.done {
                let _ = t.out.write_all(b"# dung: nguoi dung bam dung hoac bat lai\n");
            }
            t.done = true;
            let _ = t.out.flush();
            unsafe {
                for h in t.hooks.drain(..) {
                    UnhookWindowsHookEx(h as HHOOK);
                }
                if t.timer != 0 {
                    KillTimer(std::ptr::null_mut(), t.timer);
                    t.timer = 0;
                }
            }
        }
    }

    /// Một dòng từ phía Deskway (đặt lại chỗ trang, gắn trang vào khung...), để đặt cạnh tin của Windows.
    pub fn note(line: &str) {
        let Ok(mut g) = TRACE.try_lock() else { return };
        let Some(t) = g.as_mut() else { return };
        if !t.done {
            write_line(t, &format!("app\t{line}"));
        }
    }

    /// Tệp của lần ghi gần nhất, đang ghi hay không, và còn bao nhiêu giây.
    pub fn status() -> Option<(std::path::PathBuf, bool, u64)> {
        let g = TRACE.lock().ok()?;
        let t = g.as_ref()?;
        let left = LIMIT_SECS.saturating_sub(t.start.elapsed().as_secs());
        Some((t.path.clone(), !t.done && left > 0, left))
    }

    pub fn on() -> bool {
        TRACE.lock().map(|g| g.as_ref().is_some_and(|t| !t.done)).unwrap_or(false)
    }
}

#[cfg(windows)]
pub use imp::{begin, note, on, snapshot, start, status, stop};

#[cfg(not(windows))]
pub fn start(_dir: &std::path::Path) {}
#[cfg(not(windows))]
pub fn on() -> bool {
    false
}
#[cfg(not(windows))]
pub fn begin(_dir: &std::path::Path, _why: &str) -> Result<std::path::PathBuf, String> {
    Err("chỉ có trên Windows".into())
}
#[cfg(not(windows))]
pub fn stop() {}
#[cfg(not(windows))]
pub fn status() -> Option<(std::path::PathBuf, bool, u64)> {
    None
}
#[cfg(not(windows))]
pub fn note(_line: &str) {}
