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
    hwnd: isize,
    legacy: bool,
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
            (None, 0, self.sidebar.as_ref()?.browser()?.main_frame()?)
        } else {
            let tab = self.tab_of(browser)?;
            if self.session.tabs.get(&tab)?.url != SETTINGS_URL { return None; }
            if self.view_win.get(&tab) != Some(&win) || self.session.active_tab() != Some(tab)
                || self.desk || self.center_bar || self.detached.contains_key(&tab)
                || !self.live.get(&tab).is_some_and(|v| v.is_visible() != 0) { return None; }
            let b = self.browser(tab)?;
            if b.identifier() != browser || b.is_valid() == 0 { return None; }
            (Some(tab), self.nav_gen.get(&tab).copied().unwrap_or(0), b.main_frame()?)
        };
        let frame_url = crate::tasks::s(&frame.url());
        let path = frame_url.split(['?', '#']).next()?;
        if (tab.is_some() && path != settings_page_url()) || (tab.is_none() && path != ui_url()) { return None; }
        Some(PasswordSource { request, browser, tab, win, nav, frame_url, hwnd, legacy })
    }

    fn password_frame(&self, source: &PasswordSource) -> Option<Frame> {
        if self.password_source(source.browser, source.request.clone(), source.legacy).as_ref() != Some(source) {
            return None;
        }
        match source.tab {
            Some(tab) => self.browser(tab)?.main_frame(),
            None => self.sidebar.as_ref()?.browser()?.main_frame(),
        }
    }

    fn password_reply(&mut self, source: &PasswordSource, mut reply: Value, changed: bool) {
        let Some(frame) = self.password_frame(source) else { return };
        if source.legacy {
            if reply.get("password").is_some() { return; }
            // Chỉ metadata cho giao diện CSV cũ; không trả bí mật qua đường này.
            let sum = self.vault().summary();
            frame.execute_java_script(Some(&cs(&format!("__dw.passwords({sum},{reply})"))), Some(&cs("deskway://password-manager")), 0);
        } else {
            if changed { reply["summary"] = self.vault().summary(); }
            let id = json!(&source.request);
            let url = json!(&source.frame_url);
            // Không phát qua ui_call. Kiểm tra lại địa chỉ và nonce tài liệu tại renderer.
            let js = format!("if(location.href==={url} && window.__dwPasswordRequest==={id})window.__dw.passwordManager({id},{reply});");
            frame.execute_java_script(Some(&cs(&js)), Some(&cs("deskway://password-manager")), 0);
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
                        let reply = if copy_private(source.hwnd, &login.password) {
                            json!({"ok": true, "text": tr("Đã chép mật khẩu, không lưu vào lịch sử clipboard.")})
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
#[cfg(not(windows))]
fn copy_private(_hwnd: isize, _password: &str) -> bool { false }

#[cfg(windows)]
fn copy_private(hwnd: isize, password: &str) -> bool {
    // Win32: HGLOBAL di chuyển được; đặt định dạng loại trừ trước CF_UNICODETEXT.
    // Không thêm dependency và không fallback sang clipboard thường.
    use std::{ffi::c_void, ptr};
    type Handle = *mut c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd: Handle) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn RegisterClipboardFormatW(name: *const u16) -> u32;
        fn SetClipboardData(format: u32, memory: Handle) -> Handle;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, size: usize) -> Handle;
        fn GlobalLock(memory: Handle) -> Handle;
        fn GlobalUnlock(memory: Handle) -> i32;
        fn GlobalFree(memory: Handle) -> Handle;
    }
    struct Clipboard;
    impl Drop for Clipboard { fn drop(&mut self) { unsafe { CloseClipboard(); } } }
    unsafe fn register(name: &str) -> u32 {
        let n: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        unsafe { RegisterClipboardFormatW(n.as_ptr()) }
    }
    unsafe fn put(format: u32, bytes: &[u8]) -> bool {
        unsafe {
            let mem = GlobalAlloc(2 | 0x40, bytes.len()); // GMEM_MOVEABLE | GMEM_ZEROINIT
            if mem.is_null() { return false; }
            let dst = GlobalLock(mem);
            if dst.is_null() { GlobalFree(mem); return false; }
            ptr::copy_nonoverlapping(bytes.as_ptr(), dst.cast::<u8>(), bytes.len());
            GlobalUnlock(mem);
            if SetClipboardData(format, mem).is_null() { GlobalFree(mem); return false; }
            true
        }
    }
    if password.contains('\0') || hwnd == 0 { return false; }
    unsafe {
        let history = register("CanIncludeInClipboardHistory");
        let cloud = register("CanUploadToCloudClipboard");
        let exclude = register("ExcludeClipboardContentFromMonitorProcessing");
        if history == 0 || cloud == 0 || exclude == 0 || OpenClipboard(hwnd as Handle) == 0 { return false; }
        let _clip = Clipboard;
        if EmptyClipboard() == 0 { return false; }
        if !put(history, &0u32.to_ne_bytes()) || !put(cloud, &0u32.to_ne_bytes())
            || !put(exclude, &1u32.to_ne_bytes()) { return false; }
        let mut wide: Vec<u16> = password.encode_utf16().chain(Some(0)).collect();
        let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
        let ok = put(13, bytes); // CF_UNICODETEXT
        for word in &mut wide { ptr::write_volatile(word, 0); }
        ok
    }
}
