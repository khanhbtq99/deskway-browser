//! Quản lý mật khẩu: từng thao tác nhạy cảm cần Windows Hello, đúng trang và bản ghi.
use super::*;
use crate::protocol::PasswordAction;
use crate::vault::Vault;
use serde_json::{json, Value};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct PasswordSource {
    request: String,
    browser: i32,
    tab: Option<TabId>,
    win: u32,
    nav: u32,
    frame_url: String,
    frame_id: String,
    hwnd: isize,
    legacy: bool,
}

/// Lệnh cũ vẫn dùng được, nhưng chỉ khi có đúng trang gửi lệnh.
pub(super) enum LegacyPasswordAction {
    List,
    Remove { host: String, user: String },
    Clear,
}

// Giống điều kiện của trình quản lý: tab Cài đặt đang hiện trong đúng cửa sổ.
fn password_tab_allowed(tab: TabId, active: Option<TabId>, owner: Option<u32>, win: u32,
    internal_settings: bool, visible: bool, blocked: bool) -> bool {
    internal_settings && visible && !blocked && active == Some(tab) && owner == Some(win)
}

fn password_page_allowed(frame_url: &str, sidebar_url: &str, settings_url: &str,
    sidebar: bool, legacy: bool) -> bool {
    let Some(path) = frame_url.split(['?', '#']).next() else { return false };
    if sidebar { legacy && !sidebar_url.is_empty() && path == sidebar_url }
    else { !settings_url.is_empty() && path == settings_url }
}

fn password_browser_allowed(requested: i32, actual: i32, valid: bool) -> bool {
    requested >= 0 && requested == actual && valid
}

// Một lần xác nhận chỉ dùng cho đúng thao tác, không phải phiên mở kho.
pub(super) struct VerifiedPasswordAction {
    source: PasswordSource,
    action: PasswordAction,
    stamp: [u8; 32],
}

fn error(code: &str) -> Value {
    let msg = match code {
        "invalid" => tr("Nhập địa chỉ web hợp lệ và mật khẩu không trống."),
        "duplicate" => tr("Tài khoản này đã có. Mở chi tiết để sửa mật khẩu."),
        "invalid_csv" => tr("Không đọc được file CSV mật khẩu."),
        "save" => tr("Không lưu được thay đổi trong kho mật khẩu."),
        "missing" => tr("Tài khoản không còn hoặc đã thay đổi. Hãy mở lại danh sách."),
        "changed" => tr("Kho mật khẩu đã thay đổi trong lúc xác nhận. Hãy thử lại."),
        "busy" => tr("Đang có yêu cầu Windows Hello khác. Hãy chờ rồi thử lại."),
        "no_hello" => tr("Windows Hello chưa khả dụng. Hãy thiết lập mã PIN, vân tay hoặc khuôn mặt trong Windows."),
        "cancelled" => tr("Chưa xác nhận Windows Hello. Mật khẩu vẫn được bảo vệ."),
        "verify" => tr("Không xác nhận được Windows Hello. Mật khẩu vẫn được bảo vệ."),
        "clipboard" => tr("Không thể chép an toàn mà không lưu vào lịch sử clipboard."),
        _ => tr("Không thực hiện được yêu cầu mật khẩu."),
    };
    json!({"ok": false, "text": msg})
}

impl Shell {
    fn password_source(&self, browser: i32, request: String, legacy: bool) -> Option<PasswordSource> {
        let win = self.cur_win;
        let hwnd = self.window.as_ref().map(raw_hwnd).unwrap_or(0);
        let (tab, nav, frame) = if legacy && self.win_of_sidebar(browser) == Some(win) {
            let b = self.sidebar.as_ref()?.browser()?;
            if !password_browser_allowed(browser, b.identifier(), b.is_valid() != 0) { return None; }
            (None, 0, b.main_frame()?)
        } else {
            let tab = self.tab_of(browser)?;
            if !password_tab_allowed(tab, self.session.active_tab(), self.view_win.get(&tab).copied(), win,
                self.session.tabs.get(&tab)?.url == SETTINGS_URL,
                self.live.get(&tab).is_some_and(|v| v.is_visible() != 0),
                self.desk || self.center_bar || self.detached.contains_key(&tab)) { return None; }
            let b = self.browser(tab)?;
            if !password_browser_allowed(browser, b.identifier(), b.is_valid() != 0) { return None; }
            (Some(tab), self.nav_gen.get(&tab).copied().unwrap_or(0), b.main_frame()?)
        };
        if frame.is_main() == 0 || frame.is_valid() == 0 { return None; }
        let frame_url = crate::tasks::s(&frame.url());
        let frame_id = crate::tasks::s(&frame.identifier());
        if frame_id.is_empty() || !password_page_allowed(&frame_url, &ui_url(), &settings_page_url(), tab.is_none(), legacy) {
            return None;
        }
        Some(PasswordSource { request, browser, tab, win, nav, frame_url, frame_id, hwnd, legacy })
    }

    fn password_frame(&self, source: &PasswordSource) -> Option<Frame> {
        if self.password_source(source.browser, source.request.clone(), source.legacy).as_ref() != Some(source) {
            return None;
        }
        let frame = match source.tab {
            Some(tab) => self.browser(tab)?.main_frame()?,
            None => self.sidebar.as_ref()?.browser()?.main_frame()?,
        };
        (frame.is_main() != 0 && frame.is_valid() != 0
            && crate::tasks::s(&frame.identifier()) == source.frame_id
            && crate::tasks::s(&frame.url()) == source.frame_url).then_some(frame)
    }

    fn password_reply(&mut self, source: &PasswordSource, mut reply: Value, changed: bool) {
        let Some(frame) = self.password_frame(source) else { return };
        if source.legacy {
            if reply.get("password").is_some() { return; }
            // Chỉ metadata tới đúng khung đã xin. Không phát qua ui_call, kể cả khi không có bí mật.
            let sum = self.vault().summary();
            let url = json!(&source.frame_url);
            let js = format!("if(location.href==={url})window.__dw.passwords({sum},{reply});");
            frame.execute_java_script(Some(&cs(&js)), Some(&cs("deskway://password-manager")), 0);
        } else {
            if changed { reply["summary"] = self.vault().summary(); }
            let id = json!(&source.request);
            let url = json!(&source.frame_url);
            // Không phát qua ui_call. Kiểm tra lại địa chỉ và nonce tài liệu tại renderer.
            let js = format!("if(location.href==={url} && window.__dwPasswordRequest==={id})window.__dw.passwordManager({id},{reply});");
            frame.execute_java_script(Some(&cs(&js)), Some(&cs("deskway://password-manager")), 0);
        }
    }

    pub(super) fn password_legacy(&mut self, browser: i32, action: LegacyPasswordAction) {
        let Some(source) = self.password_source(browser, String::new(), true) else { return };
        match action {
            LegacyPasswordAction::List => self.password_reply(&source, Value::Null, false),
            LegacyPasswordAction::Remove { host, user } => {
                if self.hello_busy { return self.password_reply(&source, error("busy"), false); }
                let result = self.vault().delete_login(&host, &user);
                self.password_reply(&source, result.map(|_| Value::Null).unwrap_or_else(error), result.is_ok());
            }
            LegacyPasswordAction::Clear => {
                if self.hello_busy { return self.password_reply(&source, error("busy"), false); }
                let result = self.vault().clear_logins();
                let reply = result.map(|_| json!({"ok": true, "text": tr("Đã xoá hết mật khẩu đã lưu")})).unwrap_or_else(error);
                self.password_reply(&source, reply, result.is_ok());
            }
        }
    }

    pub(super) fn password_legacy_import(&mut self, browser: i32, csv: String) {
        let Some(source) = self.password_source(browser, String::new(), true) else { return };
        self.password_import(source, csv);
    }

    pub(super) fn password_manager(&mut self, browser: i32, request: String, action: PasswordAction) {
        if request.len() != 32 || !request.bytes().all(|c| c.is_ascii_hexdigit()) { return; }
        if matches!(action, PasswordAction::Cancel) {
            // Cả khi tab vừa bị ẩn, chỉ huỷ đúng lượt từ đúng browser.
            if self.password_request.as_ref().is_some_and(|p| !p.legacy && p.browser == browser && p.request == request) {
                self.password_request = None;
            }
            if self.password_verified_request.as_ref().is_some_and(|p| p.source.browser == browser && p.source.request == request) {
                self.password_verified_request = None;
                self.hello_busy = false;
            }
            return;
        }
        if matches!(action, PasswordAction::Finish) {
            self.password_finish(browser, &request);
            return;
        }
        let Some(source) = self.password_source(browser, request, false) else { return };
        if self.hello_busy && !matches!(action, PasswordAction::List) {
            return self.password_reply(&source, error("busy"), false);
        }
        match action {
            PasswordAction::List => self.password_reply(&source, json!({"ok": true}), true),
            PasswordAction::Add { website, user, password } => {
                if website.len() > 8192 || user.len() > 8192 || password.len() > 65536 {
                    return self.password_reply(&source, error("invalid"), false);
                }
                let result = self.vault().add_login(&website, user, password);
                self.password_reply(&source, result.map(|_| json!({"ok": true, "text": tr("Đã thêm mật khẩu.")})).unwrap_or_else(error), result.is_ok());
            }
            PasswordAction::Remove { host, user } => {
                let result = self.vault().delete_login(&host, &user);
                self.password_reply(&source, result.map(|_| json!({"ok": true, "text": tr("Đã xoá mật khẩu.")})).unwrap_or_else(error), result.is_ok());
            }
            PasswordAction::Import { csv } => self.password_import(source, csv),
            PasswordAction::Reveal { ref host, ref user } | PasswordAction::Copy { ref host, ref user }
            | PasswordAction::Edit { ref host, ref user, .. } => {
                if let PasswordAction::Edit { password, .. } = &action {
                    if password.is_empty() || password.len() > 65536 || password.contains('\0') {
                        return self.password_reply(&source, error("invalid"), false);
                    }
                }
                let Some(stamp) = self.vault().managed_login(host, user).map(Vault::login_stamp) else {
                    return self.password_reply(&source, error("missing"), false);
                };
                self.password_verify(source, action, stamp);
            }
            PasswordAction::Cancel | PasswordAction::Finish => {}
        }
    }

    fn password_import(&mut self, source: PasswordSource, csv: String) {
        if self.hello_busy { return self.password_reply(&source, error("busy"), false); }
        if csv.len() > 5_000_000 { return self.password_reply(&source, error("invalid_csv"), false); }
        match self.vault().import_plan(&csv) {
            Ok((true, stamp)) => self.password_verify(source, PasswordAction::Import { csv }, stamp),
            Ok((false, _)) => self.password_import_save(&source, &csv),
            Err(_) => self.password_reply(&source, error("invalid_csv"), false),
        }
    }

    fn password_import_save(&mut self, source: &PasswordSource, csv: &str) {
        match self.vault().import_and_save(csv) {
            Ok((added, replaced, skipped)) => {
                let vals = [added.to_string(), replaced.to_string(), skipped.to_string()];
                let text = trf("Đã nhập {added} mật khẩu, cập nhật {replaced}, bỏ qua {skipped} dòng", &[
                    ("added", &vals[0]), ("replaced", &vals[1]), ("skipped", &vals[2]),
                ]);
                self.password_reply(source, json!({"ok": true, "imported": true, "text": text}), true);
            }
            Err(code) => self.password_reply(source, error(code), false),
        }
    }

    fn password_verify(&mut self, source: PasswordSource, action: PasswordAction, stamp: [u8; 32]) {
        if cfg!(not(windows)) {
            return self.password_reply(&source, error("no_hello"), false);
        }
        if source.hwnd == 0 || !password_foreground(source.hwnd) {
            return self.password_reply(&source, error("verify"), false);
        }
        self.hello_busy = true;
        self.password_request = Some(source.clone());
        let message = match action {
            PasswordAction::Reveal { .. } => tr("Xác nhận để xem mật khẩu trong Deskway"),
            PasswordAction::Copy { .. } => tr("Xác nhận để chép mật khẩu trong Deskway"),
            PasswordAction::Edit { .. } => tr("Xác nhận để sửa mật khẩu trong Deskway"),
            PasswordAction::Import { .. } => tr("Xác nhận để thay mật khẩu đã lưu khi nhập file"),
            _ => tr("Xác nhận thao tác mật khẩu trong Deskway"),
        };
        let fallback = source.clone();
        let spawned = std::thread::Builder::new().spawn(move || {
            let verified = if !crate::hello::available() { Err("no_hello") } else {
                match crate::hello::verify(source.hwnd, message) {
                    Ok(true) => Ok(()),
                    Ok(false) => Err("cancelled"),
                    Err(_) => Err("verify"),
                }
            };
            defer(move |sh| {
                sh.hello_busy = false;
                if sh.password_request.take().as_ref() != Some(&source) || sh.password_frame(&source).is_none() { return; }
                if let Err(code) = verified { return sh.password_reply(&source, error(code), false); }
                if source.legacy {
                    if !password_foreground(source.hwnd) { return sh.password_reply(&source, error("verify"), false); }
                    return sh.password_verified(&source, action, stamp);
                }
                // UiClient có thể giữ browser và URL khi tải lại cùng tài liệu.
                // Hỏi nonce tài liệu sau Hello, không gửi bí mật/không sửa kho trước khi nhận Finish.
                let Some(frame) = sh.password_frame(&source) else { return };
                let id = json!(&source.request);
                let url = json!(&source.frame_url);
                let js = format!("if(location.href==={url} && window.__dwPasswordRequest==={id})window.__dw.passwordManagerVerified({id});");
                let browser = source.browser;
                let request = source.request.clone();
                sh.hello_busy = true;
                sh.password_verified_request = Some(VerifiedPasswordAction { source, action, stamp });
                frame.execute_java_script(Some(&cs(&js)), Some(&cs("deskway://password-manager")), 0);
                // Chỉ một lần dọn khi không có phản hồi, không có timer thường trực.
                post_ui_delayed(5000, move || defer(move |sh| {
                    if sh.password_verified_request.as_ref().is_some_and(|p| p.source.browser == browser && p.source.request == request) {
                        let pending = sh.password_verified_request.take();
                        sh.hello_busy = false;
                        if let Some(pending) = pending {
                            sh.password_reply(&pending.source, error("verify"), false);
                        }
                    }
                }));

            });
        });
        if spawned.is_err() {
            self.hello_busy = false;
            self.password_request = None;
            self.password_reply(&fallback, error("verify"), false);
        }
    }

    fn password_finish(&mut self, browser: i32, request: &str) {
        if !self.password_verified_request.as_ref().is_some_and(|p| p.source.browser == browser && p.source.request == request) { return; }
        let Some(pending) = self.password_verified_request.take() else { return };
        self.hello_busy = false;
        if self.password_frame(&pending.source).is_none() { return; }
        if !password_foreground(pending.source.hwnd) {
            return self.password_reply(&pending.source, error("verify"), false);
        }
        self.password_verified(&pending.source, pending.action, pending.stamp);
    }

    fn password_verified(&mut self, source: &PasswordSource, action: PasswordAction, stamp: [u8; 32]) {
        match action {
            PasswordAction::Import { csv } => {
                if self.vault().import_plan(&csv).ok().map(|(_, s)| s) != Some(stamp) {
                    return self.password_reply(source, error("changed"), false);
                }
                self.password_import_save(source, &csv);
            }
            PasswordAction::Reveal { ref host, ref user } | PasswordAction::Copy { ref host, ref user }
            | PasswordAction::Edit { ref host, ref user, .. } => {
                let Some(login) = self.vault().managed_login(host, user).filter(|l| Vault::login_stamp(l) == stamp) else {
                    return self.password_reply(source, error("changed"), false);
                };
                match action {
                    PasswordAction::Reveal { .. } => {
                        let reply = json!({"ok": true, "password": login.password});
                        self.password_reply(source, reply, false);
                    }
                    PasswordAction::Copy { .. } => {
                        let reply = if let Some(ticket) = copy_private(source.hwnd, &login.password) {
                            // Chỉ giữ dấu băm có salt và số thứ tự, không giữ mật khẩu cho bộ hẹn giờ.
                            post_ui_delayed(30_000, move || clear_private_clipboard(ticket));
                            json!({"ok": true, "text": tr("Đã chép mật khẩu, không lưu lịch sử. Tự xoá khỏi clipboard sau 30 giây nếu chưa chép nội dung khác.")})
                        } else { error("clipboard") };
                        self.password_reply(source, reply, false);
                    }
                    PasswordAction::Edit { host, user, password } => {
                        let result = if password.len() > 65536 { Err("invalid") } else { self.vault().edit_login(&host, &user, password) };
                        self.password_reply(source, result.map(|_| json!({"ok": true, "text": tr("Đã sửa mật khẩu.")})).unwrap_or_else(error), result.is_ok());
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

#[cfg(windows)]
fn password_foreground(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    hwnd != 0 && unsafe { GetForegroundWindow() as isize == hwnd }
}
#[cfg(not(windows))]
fn password_foreground(_hwnd: isize) -> bool { true }
// Giới hạn cả lúc chép và đọc lại; CF_UNICODETEXT kết thúc bằng một mã U+0000.
const MAX_CLIPBOARD_UNITS: usize = 65_537;

// Không giữ mật khẩu, chỉ salt + dấu băm UTF-16 chuẩn little-endian và số thứ tự clipboard.
struct ClipboardStamp {
    sequence: u32,
    salt: [u8; 32],
    digest: [u8; 32],
    units: usize,
}

impl ClipboardStamp {
    fn valid_units(wide: &[u16]) -> bool {
        wide.len() > 1 && wide.len() <= MAX_CLIPBOARD_UNITS
            && wide.last() == Some(&0) && !wide[..wide.len()-1].contains(&0)
    }

    fn digest(salt: &[u8; 32], wide: &[u16]) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        hash.update(salt);
        hash.update((wide.len() as u64).to_le_bytes());
        for word in wide { hash.update(word.to_le_bytes()); }
        hash.finalize().into()
    }

    fn new(sequence: u32, salt: [u8; 32], wide: &[u16]) -> Option<Self> {
        if sequence == 0 || !Self::valid_units(wide) { return None; }
        Some(Self { sequence, salt, digest: Self::digest(&salt, wide), units: wide.len() })
    }

    fn matches(&self, sequence: u32, wide: &[u16]) -> bool {
        sequence != 0 && self.sequence == sequence && self.units == wide.len()
            && Self::valid_units(wide) && Self::digest(&self.salt, wide) == self.digest
    }
}

#[cfg(not(windows))]
fn copy_private(_hwnd: isize, _password: &str) -> Option<ClipboardStamp> { None }

#[cfg(not(windows))]
fn clear_private_clipboard(_stamp: ClipboardStamp) {}

#[cfg(windows)]
use private_clipboard::{copy_private, clear_private_clipboard};

#[cfg(windows)]
mod private_clipboard {
    use super::{ClipboardStamp, MAX_CLIPBOARD_UNITS};
    use rand_core::RngCore;
    use std::{ffi::c_void, ptr};
    type Handle = *mut c_void;
    const CF_UNICODETEXT: u32 = 13;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd: Handle) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn RegisterClipboardFormatW(name: *const u16) -> u32;
        fn SetClipboardData(format: u32, memory: Handle) -> Handle;
        fn GetClipboardData(format: u32) -> Handle;
        fn GetClipboardSequenceNumber() -> u32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, size: usize) -> Handle;
        fn GlobalLock(memory: Handle) -> Handle;
        fn GlobalUnlock(memory: Handle) -> i32;
        fn GlobalSize(memory: Handle) -> usize;
        fn GlobalFree(memory: Handle) -> Handle;
        fn GetLastError() -> u32;
        fn SetLastError(error: u32);
    }

    struct Clipboard;
    impl Drop for Clipboard { fn drop(&mut self) { unsafe { CloseClipboard(); } } }

    unsafe fn register(name: &str) -> u32 {
        let n: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        unsafe { RegisterClipboardFormatW(n.as_ptr()) }
    }

    // GlobalUnlock có thể trả 0 khi đã mở khoá thành công; kiểm tra GetLastError.
    unsafe fn unlock(memory: Handle) -> bool {
        unsafe {
            SetLastError(0);
            GlobalUnlock(memory) != 0 || GetLastError() == 0
        }
    }

    unsafe fn put(format: u32, bytes: &[u8]) -> bool {
        unsafe {
            let mem = GlobalAlloc(2 | 0x40, bytes.len()); // GMEM_MOVEABLE | GMEM_ZEROINIT
            if mem.is_null() { return false; }
            let dst = GlobalLock(mem);
            if dst.is_null() { GlobalFree(mem); return false; }
            ptr::copy_nonoverlapping(bytes.as_ptr(), dst.cast::<u8>(), bytes.len());
            if !unlock(mem) { GlobalFree(mem); return false; }
            if SetClipboardData(format, mem).is_null() { GlobalFree(mem); return false; }
            true // clipboard sở hữu HGLOBAL
        }
    }

    pub(super) fn copy_private(hwnd: isize, password: &str) -> Option<ClipboardStamp> {
        // Không thêm dependency, không fallback sang clipboard thường hoặc bí mật quá lớn.
        if password.is_empty() || password.len() >= MAX_CLIPBOARD_UNITS || password.contains('\0') || hwnd == 0 {
            return None;
        }
        let mut salt = [0u8; 32];
        rand_core::OsRng.try_fill_bytes(&mut salt).ok()?;
        unsafe {
            let history = register("CanIncludeInClipboardHistory");
            let cloud = register("CanUploadToCloudClipboard");
            let exclude = register("ExcludeClipboardContentFromMonitorProcessing");
            if history == 0 || cloud == 0 || exclude == 0 || GetClipboardSequenceNumber() == 0
                || OpenClipboard(hwnd as Handle) == 0 { return None; }
            let _clip = Clipboard;
            if GetClipboardSequenceNumber() == 0 || EmptyClipboard() == 0 { return None; }
            if !put(history, &0u32.to_ne_bytes()) || !put(cloud, &0u32.to_ne_bytes())
                || !put(exclude, &1u32.to_ne_bytes()) { return None; }
            let mut wide: Vec<u16> = password.encode_utf16().chain(Some(0)).collect();
            let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
            let ticket = if put(CF_UNICODETEXT, bytes) {
                // Đọc số thứ tự khi còn giữ độc quyền clipboard để không lấy nhầm lượt chép khác.
                let ticket = ClipboardStamp::new(GetClipboardSequenceNumber(), salt, &wide);
                if ticket.is_none() {
                    // Chỉ ở lượt chép này, khi vừa đặt bí mật và vẫn đang giữ clipboard.
                    // Không để mật khẩu mới chép nếu không lấy được dấu để dọn an toàn.
                    EmptyClipboard();
                }
                ticket
            } else { None };
            for word in &mut wide { ptr::write_volatile(word, 0); }
            ticket
        }
    }

    pub(super) fn clear_private_clipboard(ticket: ClipboardStamp) {
        // Giữ clipboard mở từ lúc kiểm lại sequence đến khi xoá. Một lần thử, không retry.
        // NULL để chỉ đọc/xoá kể cả cửa sổ nguồn đã đóng; không ghi nội dung mới.
        unsafe {
            if GetClipboardSequenceNumber() != ticket.sequence || ticket.sequence == 0
                || OpenClipboard(ptr::null_mut()) == 0 { return; }
            let _clip = Clipboard;
            if GetClipboardSequenceNumber() != ticket.sequence { return; }
            let mem = GetClipboardData(CF_UNICODETEXT);
            if mem.is_null() || ticket.units > MAX_CLIPBOARD_UNITS || ticket.units <= 1
                || GlobalSize(mem) < ticket.units * 2 { return; }
            let src = GlobalLock(mem);
            if src.is_null() { return; }
            // Đọc đúng số mã đã ghi, không giữ bản sao plaintext, không quét clipboard vô hạn.
            let matches = ticket.matches(GetClipboardSequenceNumber(),
                std::slice::from_raw_parts(src.cast::<u16>(), ticket.units));
            if !unlock(mem) || !matches || GetClipboardSequenceNumber() != ticket.sequence { return; }
            // Nếu sequence hay nội dung đổi, format lỗi, hoặc không mở được clipboard thì không xoá.
            EmptyClipboard();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_sources_reject_wrong_frame_and_tab() {
        let side = "file:///deskway/ui/sidebar.html";
        let settings = "file:///deskway/ui/settings.html";
        assert!(password_page_allowed("file:///deskway/ui/settings.html#passwords", side, settings, false, false));
        assert!(password_page_allowed(settings, side, settings, false, true));
        assert!(password_page_allowed(side, side, settings, true, true));
        assert!(!password_page_allowed(side, side, settings, true, false));
        for wrong in ["file:///deskway/ui/library.html", "file:///deskway/ui/ai.html",
            "https://example.test/settings.html", "file:///fake/settings.html", "deskway://settings", ""] {
            assert!(!password_page_allowed(wrong, side, settings, false, true));
            assert!(!password_page_allowed(wrong, side, settings, true, true));
        }
        assert!(!password_page_allowed("", "", "", false, true));
        assert!(!password_page_allowed(settings, side, settings, true, true));
        assert!(!password_page_allowed(side, side, settings, false, true));
        assert!(password_tab_allowed(8, Some(8), Some(1), 1, true, true, false));
        assert!(!password_tab_allowed(8, Some(9), Some(1), 1, true, true, false));
        assert!(!password_tab_allowed(8, Some(8), Some(2), 1, true, true, false));
        assert!(!password_tab_allowed(8, Some(8), None, 1, true, true, false));
        assert!(!password_tab_allowed(8, Some(8), Some(1), 1, false, true, false));
        assert!(!password_tab_allowed(8, Some(8), Some(1), 1, true, false, false));
        assert!(!password_tab_allowed(8, Some(8), Some(1), 1, true, true, true));
        assert!(password_browser_allowed(7, 7, true));
        assert!(!password_browser_allowed(7, 8, true));
        assert!(!password_browser_allowed(7, 7, false));
        assert!(!password_browser_allowed(-1, -1, true));
    }

    #[test]
    fn password_reply_source_identity_is_exact() {
        let source = PasswordSource { request: "fixture-request".into(), browser: 7, tab: Some(8),
            win: 1, nav: 2, frame_url: "file:///deskway/ui/settings.html".into(),
            frame_id: "fixture-main".into(), hwnd: 100, legacy: true };
        assert!(source == source.clone());
        let mut other = source.clone(); other.browser = 8; assert!(source != other);
        let mut other = source.clone(); other.tab = Some(9); assert!(source != other);
        let mut other = source.clone(); other.win = 2; assert!(source != other);
        let mut other = source.clone(); other.nav = 3; assert!(source != other);
        let mut other = source.clone(); other.frame_id = "fixture-other".into(); assert!(source != other);
        let mut other = source.clone(); other.frame_url.push_str("#other"); assert!(source != other);
        let mut other = source.clone(); other.hwnd = 101; assert!(source != other);
    }

    #[test]
    fn clipboard_stamp_never_clears_changed_clipboard() {
        let sample: Vec<u16> = "fixture-\u{1f510}-mẫu".encode_utf16().chain(Some(0)).collect();
        let stamp = ClipboardStamp::new(41, [7; 32], &sample).unwrap();
        assert!(stamp.matches(41, &sample));
        assert!(!stamp.matches(42, &sample)); // người dùng chép lại cùng chữ: lượt mới, không xoá
        assert!(!stamp.matches(0, &sample)); // API lỗi
        let mut changed = sample.clone(); changed[0] ^= 1;
        assert!(!stamp.matches(41, &changed));
        assert!(!stamp.matches(41, &sample[..sample.len()-1]));
        let mut extended = sample.clone(); extended.insert(1, 65);
        assert!(!stamp.matches(41, &extended));
        let mut embedded_nul = sample.clone(); embedded_nul[0] = 0;
        assert!(!stamp.matches(41, &embedded_nul));
        assert!(ClipboardStamp::new(0, [7; 32], &sample).is_none());
        assert!(ClipboardStamp::new(41, [7; 32], &[0]).is_none());
        let oversized = vec![65; MAX_CLIPBOARD_UNITS + 1];
        assert!(ClipboardStamp::new(41, [7; 32], &oversized).is_none());
        let different_salt = ClipboardStamp::new(41, [8; 32], &sample).unwrap();
        assert_ne!(stamp.digest, different_salt.digest);
    }
}
