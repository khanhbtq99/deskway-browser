//! Trình duyệt ẩn độc lập cho mỗi lượt dịch. Không dùng sidebar, tab, hồ sơ
//! cookie hay cửa sổ của người dùng, và không có cầu lệnh Deskway chung.
use super::*;

pub(super) struct Host {
    pub generation: u64,
    pub token: String,
    context: RequestContext,
    pub browser: Option<Browser>,
    pub closing: bool,
    // Chỉ tin rằng JS đã bắt đầu khi trang nội bộ đã tải xong đúng địa chỉ.
    pub started: bool,
}

fn host_resource_url(file: &str) -> String {
    ui_url().strip_suffix("sidebar.html").map(|base| format!("{base}{file}")).unwrap_or_default()
}
fn host_url() -> String { host_resource_url("translate-host.html") }

// Không cho trình duyệt dịch tải bất cứ tài nguyên mạng / file nào khác.
// Blob của worker chứa mã đã nhúng trong Deskway; CSP chặn kết nối từ JS.
wrap_resource_request_handler! {
    struct HostResource;
    impl ResourceRequestHandler {
        fn on_before_resource_load(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            request: Option<&mut Request>, _callback: Option<&mut Callback>) -> ReturnValue {
            let url = request.map(|r| crate::tasks::s(&r.url())).unwrap_or_default();
            if is_host_url(&url, &ui_url()) || url == host_resource_url("translate-host.js")
                || url.starts_with("blob:") { ReturnValue::CONTINUE } else { ReturnValue::CANCEL }
        }
    }
}

wrap_request_context_handler! {
    struct HostContext { generation: u64 }
    impl RequestContextHandler {
        fn on_request_context_initialized(&self, _context: Option<&mut RequestContext>) {
            let generation = self.generation;
            post_ui(move || defer(move |sh| sh.translation_context_ready(generation)));
        }
        fn resource_request_handler(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            _request: Option<&mut Request>, _is_navigation: i32, _is_download: i32,
            _request_initiator: Option<&CefString>, _disable_default_handling: Option<&mut i32>) -> Option<ResourceRequestHandler> {
            Some(HostResource::new())
        }
    }
}

wrap_request_handler! {
    struct HostRequest { generation: u64 }
    impl RequestHandler {
        fn on_before_browse(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            request: Option<&mut Request>, _user_gesture: i32, is_redirect: i32) -> i32 {
            let url = request.map(|r| crate::tasks::s(&r.url())).unwrap_or_default();
            let main = frame.as_ref().is_some_and(|f| f.is_main() != 0);
            let initial_blank = url == "about:blank" && frame.as_ref().is_some_and(|f| {
                let current = crate::tasks::s(&f.url());
                current.is_empty() || current == "about:blank"
            });
            (!(is_redirect == 0 && main && (initial_blank || is_host_url(&url, &ui_url())))) as i32
        }
        fn on_open_urlfrom_tab(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            _target_url: Option<&CefString>, _target_disposition: WindowOpenDisposition, _user_gesture: i32) -> i32 { 1 }
        fn on_render_process_terminated(&self, _browser: Option<&mut Browser>, _status: TerminationStatus,
            _error_code: i32, _error_string: Option<&CefString>) {
            let generation = self.generation;
            post_ui(move || defer(move |sh| sh.translation_host_failed(generation)));
        }
    }
}

wrap_load_handler! {
    struct HostLoad { generation: u64 }
    impl LoadHandler {
        fn on_load_end(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, _status: i32) {
            let (Some(browser), Some(frame)) = (browser, frame) else { return };
            if frame.is_main() == 0 || crate::tasks::s(&frame.url()) == "about:blank" { return; }
            let generation = self.generation;
            let browser = browser.identifier();
            let ok = is_host_url(&crate::tasks::s(&frame.url()), &ui_url());
            post_ui(move || defer(move |sh| {
                if ok { sh.translation_host_ready(generation, browser); }
                else { sh.translation_host_failed(generation); }
            }));
        }
        fn on_load_error(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            error_code: Errorcode, _error_text: Option<&CefString>, _failed_url: Option<&CefString>) {
            if error_code != Errorcode::ABORTED && frame.is_some_and(|f| f.is_main() != 0) {
                let generation = self.generation;
                post_ui(move || defer(move |sh| sh.translation_host_failed(generation)));
            }
        }
    }
}

wrap_render_handler! {
    struct HostRender;
    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            if let Some(rect) = rect { *rect = Rect { x: 0, y: 0, width: 1, height: 1 }; }
        }
    }
}

wrap_life_span_handler! {
    struct HostLife { generation: u64 }
    impl LifeSpanHandler {
        fn on_before_popup(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, _popup_id: i32,
            _target_url: Option<&CefString>, _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition, _user_gesture: i32, _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>, _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>, _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut i32>) -> i32 { 1 }
        fn on_after_created(&self, _browser: Option<&mut Browser>) { handlers::translation_host_opened(); }
        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            let generation = self.generation;
            // CEF hoàn tất callback rồi mới bỏ context và có thể tạo trình duyệt tiếp theo.
            post_ui(move || defer(move |sh| sh.translation_host_closed(generation)));
            handlers::browser_closed();
        }
    }
}

wrap_client! {
    struct HostClient {
        generation: u64,
        life: LifeSpanHandler,
        load: LoadHandler,
        request: RequestHandler,
        render: RenderHandler,
    }
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(self.life.clone()) }
        fn load_handler(&self) -> Option<LoadHandler> { Some(self.load.clone()) }
        fn request_handler(&self) -> Option<RequestHandler> { Some(self.request.clone()) }
        fn render_handler(&self) -> Option<RenderHandler> { Some(self.render.clone()) }
        fn on_process_message_received(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            source: ProcessId, message: Option<&mut ProcessMessage>) -> i32 {
            let (Some(browser), Some(frame), Some(msg)) = (browser, frame, message) else { return 0 };
            if source != ProcessId::RENDERER || crate::tasks::s(&msg.name()) != crate::app::MSG_CMD
                || frame.is_main() == 0 || !is_host_url(&crate::tasks::s(&frame.url()), &ui_url()) { return 0; }
            let text = msg.argument_list().map(|a| crate::tasks::s(&a.string(0))).unwrap_or_default();
            if text.len() > 64 * 1024 { return 1; }
            // Không bao giờ chuyển vào handle/handle_from: chỉ nhận bốn tin của worker.
            if let Some(cmd) = worker_command(&text) {
                let (generation, id) = (self.generation, browser.identifier());
                defer(move |sh| sh.translation_host_command(generation, id, cmd));
            }
            1
        }
    }
}

fn worker_command(text: &str) -> Option<Command> {
    crate::protocol::parse(text).filter(|cmd| matches!(cmd,
        Command::TranslateChunk { .. } | Command::TranslateWorkerReady { .. } |
        Command::TranslateResult { .. } | Command::TranslateError { .. }))
}

impl Shell {
    pub(super) fn translation_open_host(&mut self) {
        if self.translation.host.is_some() || self.translation.shutting_down { return; }
        let Some(j) = self.translation.job.as_ref().filter(|j| j.phase == Phase::Loading && j.pending.is_some()) else { return };
        let token = j.token.clone();
        self.translation.next_host = self.translation.next_host.wrapping_add(1);
        let generation = self.translation.next_host;
        // Khác RequestContext thì CEF không dùng chung tiến trình render; đường dẫn rỗng là context trong RAM.
        let settings = RequestContextSettings { cache_path: cs(""), persist_session_cookies: 0, ..Default::default() };
        let mut handler = HostContext::new(generation);
        let Some(context) = request_context_create_context(Some(&settings), Some(&mut handler)) else {
            self.translation_stop(false, tr("Không dịch được. Hãy thử lại.")); return;
        };
        self.translation.host = Some(Host { generation, token, context, browser: None, closing: false, started: false });
    }

    fn translation_context_ready(&mut self, generation: u64) {
        let Some(h) = self.translation.host.as_ref().filter(|h| h.generation == generation && !h.closing && h.browser.is_none()) else { return };
        if self.translation.shutting_down || !self.translation.job.as_ref().is_some_and(|j| j.token == h.token && j.phase == Phase::Loading) {
            self.translation_close_host(); return;
        }
        let mut context = h.context.clone();
        let window_info = WindowInfo { windowless_rendering_enabled: 1, runtime_style: RuntimeStyle::ALLOY,
            bounds: Rect { x: 0, y: 0, width: 1, height: 1 }, ..Default::default() };
        let settings = BrowserSettings { windowless_frame_rate: 1, ..Default::default() };
        let mut client = HostClient::new(generation, HostLife::new(generation), HostLoad::new(generation),
            HostRequest::new(generation), HostRender::new());
        let Some(browser) = browser_host_create_browser_sync(Some(&window_info), Some(&mut client),
            Some(&cs(&host_url())), Some(&settings), None, Some(&mut context)) else {
            self.translation.host = None;
            self.translation_stop(false, tr("Không dịch được. Hãy thử lại.")); return;
        };
        if let Some(h) = self.translation.host.as_mut() { h.browser = Some(browser); }
    }

    fn translation_host_ready(&mut self, generation: u64, browser: i32) {
        let Some(h) = self.translation.host.as_mut().filter(|h| h.generation == generation && !h.closing && !h.started
            && h.browser.as_ref().is_some_and(|b| b.identifier() == browser)) else { return };
        h.started = true;
        let Some(j) = self.translation.job.as_ref().filter(|j| j.token == h.token && j.phase == Phase::Loading) else {
            self.translation_close_host(); return;
        };
        let Some(p) = &j.plan else { self.translation_host_failed(generation); return };
        if !self.translation_host_call(j, "start", serde_json::json!([j.token, p.assets, p.legs, GLUE, WORKER])) {
            self.translation_host_failed(generation);
        } else {
            self.translation_touch();
        }
    }

    pub(super) fn translation_close_host(&mut self) {
        let Some(h) = self.translation.host.as_mut() else { return };
        if h.closing { return; }
        let Some(browser) = h.browser.as_ref() else {
            // Context chưa tạo browser; callback đến muộn bị bỏ qua theo generation.
            self.translation.host = None; return;
        };
        h.closing = true;
        let generation = h.generation;
        if browser.is_valid() != 0 {
            if let Some(host) = browser.host() { host.close_browser(1); }
        }
        // Một lượt thử lại nếu CEF đóng chậm, không giữ bộ hẹn giờ lặp lúc nghỉ.
        post_ui_delayed(5_000, move || defer(move |sh| {
            if let Some(b) = sh.translation.host.as_ref().filter(|h| h.generation == generation && h.closing)
                .and_then(|h| h.browser.as_ref()).filter(|b| b.is_valid() != 0) {
                if let Some(host) = b.host() { host.close_browser(1); }
            }
        }));
    }

    fn translation_host_failed(&mut self, generation: u64) {
        if self.translation.host.as_ref().is_some_and(|h| h.generation == generation && !h.closing) {
            self.translation_stop(false, tr("Không dịch được. Hãy thử lại."));
        }
    }

    fn translation_host_closed(&mut self, generation: u64) {
        if !self.translation.host.as_ref().is_some_and(|h| h.generation == generation) { return; }
        let Some(h) = self.translation.host.take() else { return };
        let unexpected = !h.closing && self.translation.job.as_ref().is_some_and(|j| j.token == h.token);
        drop(h); // bỏ browser và RequestContext, không giữ lại process/pool dịch
        if unexpected { self.translation_stop(false, tr("Không dịch được. Hãy thử lại.")); }
        else { self.translation_open_host(); } // lô mới có thể đã tới trong khi host cũ đóng
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_worker_messages_enter_hidden_client() {
        let token = "0123456789abcdef0123456789abcdef";
        assert!(worker_command(&format!(r#"{{"cmd":"translate_worker_ready","token":"{token}"}}"#)).is_some());
        assert!(worker_command(&format!(r#"{{"cmd":"translate_consent","token":"{token}","allow":true}}"#)).is_none());
        assert!(worker_command(r#"{"cmd":"translate_clear"}"#).is_none());
        assert!(worker_command(r#"{"cmd":"go","text":"https://example.test"}"#).is_none());
    }
    #[test]
    fn exact_host_file_not_sidebar_or_web() {
        let ui = "file:///C:/Deskway/ui/sidebar.html";
        assert!(is_host_url("file:///C:/Deskway/ui/translate-host.html", ui));
        for other in [ui, "https://example.test/translate-host.html", "file:///C:/other/ui/translate-host.html",
            "file:///C:/Deskway/ui/translate-host.html#x"] {
            assert!(!is_host_url(other, ui));
            assert!(!is_host_url(other, ""));
        }
        assert!(!crate::shell::is_ui_page("file:///C:/Deskway/ui/translate-host.html", ui));
    }
}
