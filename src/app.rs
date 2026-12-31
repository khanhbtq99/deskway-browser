//! Ứng dụng CEF: cấu hình dòng lệnh Chromium, khởi động vỏ, và cầu nối JS cho thanh bên.

use crate::tasks::{opt, s};
use cef::*;

/// Công tắc truyền địa chỉ giao diện cho tiến trình render,
/// để chỉ trang thanh bên của mình mới có đối tượng `deskway`.
pub const UI_SWITCH: &str = "deskway-ui";
pub const MSG_CMD: &str = "dw.cmd";
/// Tin từ script Deskway tiêm vào trang web về tiến trình chính: hai đối số (loại tin, nội dung).
/// Chỉ hàm native tạo ở `on_context_created` (trước mọi mã của trang) mới gửi được tin này;
/// trang viết `console.log("[deskway-...]")` không còn tác dụng.
pub const MSG_PAGE: &str = "dw-page";
/// Tiến trình chính gửi cấu hình cho script trang (quét class/id ẩn quảng cáo, phím xem nhanh).
pub const MSG_CONFIG: &str = "dw-config";
/// Cấu hình mô-đun YouTube (JSON) truyền cho tiến trình render.
pub const YT_SWITCH: &str = "deskway-yt";
const YT_SCRIPT: &str = include_str!("../assets/youtube.js");

fn is_youtube(url: &str) -> bool {
    let host = crate::model::host_of(url);
    host == "youtube.com" || host.ends_with(".youtube.com") || host == "youtube-nocookie.com"
}

pub fn youtube_config() -> String {
    let s = crate::settings_global();
    let allowed = s.allow_sites.iter().any(|h| h == "youtube.com" || h == "m.youtube.com");
    serde_json::json!({
        "adblock": s.adblock && !allowed,
        "sponsorblock": s.sponsorblock,
        "categories": s.sponsorblock_categories,
        "selftest": std::env::var("DESKWAY_SELFTEST").is_ok(),
    })
    .to_string()
}

/// Đếm kết nối trực tiếp đang mở của trang, báo send("live","1") khi có và "0" khi hết.
/// Ý tưởng từ Ardia (đóng băng trang làm rớt WebSocket, nên trang đang giữ kết nối thì không đóng băng);
/// mã viết riêng cho Deskway.
const LIVE_JS: &str = "(()=>{let n=0,last=0;\
const rep=()=>{const on=n>0?1:0;if(on!==last){last=on;send('live',String(on));}};\
const track=(name,hook)=>{const C=window[name];if(typeof C!=='function')return;\
window[name]=new Proxy(C,{construct(t,a,nt){const o=Reflect.construct(t,a,nt);let done=false;n++;rep();\
const end=()=>{if(!done){done=true;n--;rep();}};try{hook(o,end);}catch(e){}return o;}});};\
track('WebSocket',(o,end)=>{o.addEventListener('close',end);});\
track('RTCPeerConnection',(o,end)=>{const c=()=>{if(o.signalingState==='closed'||o.connectionState==='closed'||o.connectionState==='failed')end();};\
o.addEventListener('signalingstatechange',c);o.addEventListener('connectionstatechange',c);const cl=o.close.bind(o);o.close=()=>{cl();end();};});\
track('WebTransport',(o,end)=>{o.closed.then(end,end);});})();";

// Cấu hình tiến trình chính gửi cho từng khung (theo mã khung), script trang đọc bằng send("config","").
thread_local! {
    static PAGE_CONFIG: std::cell::RefCell<std::collections::HashMap<String, String>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Ghép các script Deskway tiêm vào trang thành một hàm bao nhận `send` qua tham số.
/// `send` chỉ nằm trong closure này: không gắn vào `window`, trang không đọc hay gọi được.
/// Khung con chỉ báo âm thanh đang phát (media); khung chính báo thêm các loại còn lại.
fn page_bootstrap(main: bool, http: bool) -> String {
    // Mỗi script một khối try riêng: một script lỗi không làm mất các script còn lại.
    let mut js = String::from("(function(send){");
    let mut part = |code: &str| {
        js.push_str("try{");
        js.push_str(code);
        js.push_str("}catch(e){}");
    };
    part(crate::handlers::MEDIA_JS);
    if main {
        if http {
            part(LIVE_JS);
            part(crate::handlers::SCROLL_JS);
            // Alloy (khác Chrome) chưa hỗ trợ overscroll để lùi/tiến bằng trackpad.
            part(include_str!("../assets/history-swipe.js"));
        }
        part(crate::handlers::LOGIN_JS);
        part(crate::handlers::GLANCE_JS);
        part(crate::handlers::DCL_JS);
        part(crate::handlers::COSM_JS);
        let zap = format!(
            "const zapStart=({})(send);addEventListener('deskway-zap-start',()=>zapStart(),true);",
            include_str!("../assets/zap.js")
        );
        part(&zap);
    }
    js.push_str("})(window.__dwNativeSend);delete window.__dwNativeSend;");
    js
}

wrap_v8_handler! {
    struct PageHandler;

    impl V8Handler {
        fn execute(
            &self,
            _name: Option<&CefString>,
            _object: Option<&mut V8Value>,
            arguments: Option<&[Option<V8Value>]>,
            retval: Option<&mut Option<V8Value>>,
            _exception: Option<&mut CefString>,
        ) -> ::std::os::raw::c_int {
            let arg = |i: usize| {
                arguments
                    .and_then(|a| a.get(i).cloned().flatten())
                    .filter(|v| v.is_string() != 0)
                    .map(|v| s(&v.string_value()))
                    .unwrap_or_default()
            };
            let (kind, payload) = (arg(0), arg(1));
            // Giới hạn kích thước: tin lớn nhất là danh sách class/id (khoảng 4000 tên ngắn).
            if kind.is_empty() || kind.len() > 32 || payload.len() > 1024 * 1024 {
                return 1;
            }
            let Some(ctx) = v8_context_get_current_context() else { return 1 };
            let Some(frame) = ctx.frame() else { return 1 };
            if kind == "config" || kind == "history-swipe-state" {
                let cfg = PAGE_CONFIG.try_with(|c| c.borrow().get(&s(&frame.identifier())).cloned().unwrap_or_default()).unwrap_or_default();
                let value = if kind == "config" {
                    cfg
                } else {
                    // CEF cung cấp trạng thái lịch sử cả ở tiến trình render.
                    // Chỉ dùng cho phản hồi hình ảnh; tiến trình chính vẫn xác thực điều hướng.
                    let v = serde_json::from_str::<serde_json::Value>(&cfg).unwrap_or_default();
                    let mut bits = if v.get("history_swipe").and_then(|v| v.as_bool()).unwrap_or(true) { 1 } else { 0 };
                    if frame.is_main() != 0 {
                        if let Some(b) = ctx.browser() {
                            if b.can_go_back() != 0 { bits |= 2; }
                            if b.can_go_forward() != 0 { bits |= 4; }
                        }
                        if v.get("swipe_trace").and_then(|v| v.as_bool()).unwrap_or(false) { bits |= 8; }
                    } else {
                        bits = 0;
                    }
                    bits.to_string()
                };
                if let Some(ret) = retval {
                    *ret = v8_value_create_string(Some(&CefString::from(value.as_str())));
                }
                return 1;
            }
            if let Some(mut msg) = process_message_create(Some(&CefString::from(MSG_PAGE))) {
                if let Some(args) = msg.argument_list() {
                    args.set_string(0, Some(&CefString::from(kind.as_str())));
                    args.set_string(1, Some(&CefString::from(payload.as_str())));
                }
                frame.send_process_message(ProcessId::BROWSER, Some(&mut msg));
            }
            1
        }
    }
}

thread_local! {
    // Chỉ có entry khi người dùng thật sự mở dịch; hết context thì bỏ tham chiếu V8.
    static PAGE_TRANSLATORS: std::cell::RefCell<std::collections::HashMap<String, V8Value>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

fn translation_control(frame: &Frame, raw: &str) {
    if frame.is_main() == 0 || raw.len() > 128 * 1024 { return; }
    let url = s(&frame.url());
    if !(url.starts_with("http://") || url.starts_with("https://")) { return; }
    let Ok(m) = serde_json::from_str::<serde_json::Value>(raw) else { return };
    let Some(op) = m.get("op").and_then(|x| x.as_str()) else { return };
    let id = s(&frame.identifier());
    let Some(mut ctx) = frame.v8_context() else { return };
    if ctx.enter() == 0 { return; }
    // Mọi nhánh ra khỏi closure đều gọi exit phía dưới.
    (|| {
        if op == "start" {
            let old = PAGE_TRANSLATORS.try_with(|p| p.borrow_mut().remove(&id)).ok().flatten();
            if let Some(old) = old {
                let a = [v8_value_create_string(Some(&CefString::from(r#"{"op":"restore"}"#)))];
                old.execute_function_with_context(Some(&mut ctx), None, Some(&a));
            }
            let mut ret = None;
            let mut exc = None;
            let source = include_str!("../assets/translate/page.js");
            if ctx.eval(Some(&CefString::from(source)), Some(&CefString::from("deskway://translate-page.js")), 1, Some(&mut ret), Some(&mut exc)) == 0 { return; }
            let Some(factory) = ret.filter(|v| v.is_function() != 0) else { return };
            let mut handler = PageHandler::new();
            let args = [
                v8_value_create_function(Some(&CefString::from("send")), Some(&mut handler)),
                v8_value_create_string(Some(&CefString::from(raw))),
            ];
            if let Some(controller) = factory.execute_function_with_context(Some(&mut ctx), None, Some(&args)).filter(|v| v.is_function() != 0) {
                let _ = PAGE_TRANSLATORS.try_with(|p| p.borrow_mut().insert(id.clone(), controller));
            }
        } else {
            let f = PAGE_TRANSLATORS.try_with(|p| {
                if op == "restore" { p.borrow_mut().remove(&id) } else { p.borrow().get(&id).cloned() }
            }).ok().flatten();
            if let Some(f) = f {
                let args = [v8_value_create_string(Some(&CefString::from(raw)))];
                f.execute_function_with_context(Some(&mut ctx), None, Some(&args));
            }
        }
    })();
    ctx.exit();
}

wrap_app! {
    pub struct DeskwayApp;

    impl App {
        fn on_before_command_line_processing(
            &self,
            process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            let Some(cl) = command_line else { return };
            if !opt(process_type).is_empty() {
                return;
            }
            let add = |k: &str| cl.append_switch(Some(&CefString::from(k)));
            let addv = |k: &str, v: &str| {
                cl.append_switch_with_value(Some(&CefString::from(k)), Some(&CefString::from(v)))
            };
            // Không tự hiện hộp hỏi đặt làm trình duyệt mặc định, không kiểm tra cập nhật của Chrome.
            add("no-default-browser-check");
            add("no-first-run");
            add("disable-component-update");
            // Mượt hơn khi cuộn: bật cuộn mượt và rasterize bằng GPU (mặc định Chrome trên phần lớn máy).
            add("enable-smooth-scrolling");
            if crate::settings_global().memory_mode == "saver" {
                // Chế độ máy yếu của Chromium: bộ nhớ đệm nhỏ hơn. Đo trên máy ảo: 6 tab từ 1.286 còn 1.092 MB.
                add("enable-low-end-device-mode");
            }
            // Tắt FedCM (hộp "Đăng nhập bằng Google" kiểu mới của Chromium): nhân Alloy của CEF không có hộp này,
            // trang dùng FedCM gặp lỗi tài khoản thì Chromium gọi hộp báo lỗi rỗng và cả trình duyệt tắt ngang
            // (ngăn xếp: IdentityDialogController::ShowFailureDialog, bắt được trên máy Windows thử). Trang tự dùng
            // cách đăng nhập cũ (cửa sổ popup), vẫn đăng nhập Google được.
            // Tắt phần "trợ lý AI điều khiển tab" (Glic, actor) của Chromium: Deskway không dùng, và trong cửa sổ
            // kiểu Chrome của CEF nó đọc tab chưa có (ngăn xếp: ActorUiContentsContainerController::OnWebContentsAttached
            // → TabInterface::GetFromContents) làm Deskway tắt ngang mỗi lần mở Cửa hàng Chrome hay trang tiện ích.
            let mut disabled: Vec<String> = ["FedCm", "Glic", "GlicActor", "GlicActorUi", "GlicActorUiTabIndicator", "GlicActorUiOverlay", "GlicActorUiToast", "GlicActorUiHandoffButton"]
                .iter()
                .map(|x| x.to_string())
                .collect();
            if let Ok(extra) = std::env::var("DESKWAY_CHROMIUM_FLAGS") {
                for f in extra.split_whitespace() {
                    let f = f.trim_start_matches("--");
                    match f.split_once('=') {
                        Some(("disable-features", v)) => disabled.extend(v.split(',').map(|x| x.to_string())),
                        Some((k, v)) => addv(k, v),
                        None => add(f),
                    }
                }
            }
            addv("disable-features", &disabled.join(","));
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(DeskwayBrowserProcess::new())
        }

        fn render_process_handler(&self) -> Option<RenderProcessHandler> {
            Some(DeskwayRenderProcess::new())
        }
    }
}

wrap_browser_process_handler! {
    struct DeskwayBrowserProcess;

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            crate::shell::start();
        }

        fn on_before_child_process_launch(&self, command_line: Option<&mut CommandLine>) {
            if let Some(cl) = command_line {
                cl.append_switch_with_value(
                    Some(&CefString::from(UI_SWITCH)),
                    Some(&CefString::from(crate::shell::ui_url().as_str())),
                );
                cl.append_switch_with_value(
                    Some(&CefString::from(YT_SWITCH)),
                    Some(&CefString::from(youtube_config().as_str())),
                );
            }
        }

        fn on_already_running_app_relaunch(
            &self,
            command_line: Option<&mut CommandLine>,
            _current_directory: Option<&CefString>,
        ) -> ::std::os::raw::c_int {
            // Người dùng mở Deskway lần nữa (hoặc bấm liên kết khi Deskway là trình duyệt mặc định).
            let mut url = String::new();
            if let Some(cl) = command_line {
                let mut args = CefStringList::new();
                cl.arguments(Some(&mut args));
                url = args.into_iter().find(|a| !a.starts_with('-')).unwrap_or_default();
            }
            crate::shell::defer(move |sh| sh.relaunch(url));
            1
        }
    }
}

// ---------------- Tiến trình render ----------------

wrap_render_process_handler! {
    struct DeskwayRenderProcess;

    impl RenderProcessHandler {
        fn on_process_message_received(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            source_process: ProcessId,
            message: Option<&mut ProcessMessage>,
        ) -> ::std::os::raw::c_int {
            let Some(msg) = message else { return 0 };
            if source_process == ProcessId::BROWSER && s(&msg.name()) == crate::shell::translate::CONTROL {
                if let (Some(frame), Some(a)) = (frame, msg.argument_list()) {
                    translation_control(frame, &s(&a.string(0)));
                }
                return 1;
            }
            if source_process == ProcessId::BROWSER && s(&msg.name()) == MSG_CONFIG {
                if let (Some(frame), Some(a)) = (frame, msg.argument_list()) {
                    let _ = PAGE_CONFIG.try_with(|c| c.borrow_mut().insert(s(&frame.identifier()), s(&a.string(0))));
                }
                return 1;
            }
            if source_process == ProcessId::BROWSER && s(&msg.name()) == crate::cold::MSG_MEM {
                let Some(frame) = frame else { return 1 };
                if let Some(mut r) = process_message_create(Some(&CefString::from(crate::cold::MSG_MEM_REPLY))) {
                    if let Some(a) = r.argument_list() {
                        a.set_int(0, std::process::id() as i32);
                        a.set_int(1, crate::cold::private_mb() as i32);
                    }
                    frame.send_process_message(ProcessId::BROWSER, Some(&mut r));
                }
                return 1;
            }
            if source_process != ProcessId::BROWSER || s(&msg.name()) != crate::cold::MSG_TRIM {
                return 0;
            }
            let t = std::time::Instant::now();
            let bytes = crate::cold::trim_self();
            if std::env::var("DESKWAY_SELFTEST").is_ok() {
                eprintln!("[deskway-cold] trim pid {} {} MB vùng nhớ trong {} ms", std::process::id(), bytes >> 20, t.elapsed().as_millis());
            }
            // Tiến trình render trong sandbox không thấy biến môi trường chạy thử, nên luôn báo kết quả về;
            // tiến trình chính chỉ ghi ra file khi đang chạy thử.
            {
                let (ok, before, after) = crate::cold::LAST_TRIM.try_with(|c| c.get()).unwrap_or((false, 0, 0));
                if let (Some(frame), Some(mut r)) = (frame, process_message_create(Some(&CefString::from(crate::cold::MSG_TRIM_REPLY)))) {
                    if let Some(a) = r.argument_list() {
                        a.set_int(0, std::process::id() as i32);
                        a.set_int(1, ok as i32);
                        a.set_int(2, before as i32);
                        a.set_int(3, after as i32);
                    }
                    frame.send_process_message(ProcessId::BROWSER, Some(&mut r));
                }
            }
            1
        }

        fn on_context_released(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _context: Option<&mut V8Context>) {
            // Lúc tiến trình trang tắt, CEF còn gọi hàm này khi bộ nhớ riêng của luồng đã bị dọn:
            // dùng try_with để không làm tiến trình trang tắt ngang (lỗi 0xc0000409 lúc thoát Deskway).
            if let Some(frame) = frame {
                let id = s(&frame.identifier());
                let _ = PAGE_TRANSLATORS.try_with(|p| p.try_borrow_mut().map(|mut m| m.remove(&id)));
            }
        }

        fn on_context_created(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            let (Some(frame), Some(context)) = (frame, context) else { return };
            let main = frame.is_main() != 0;
            let cl = command_line_get_global();
            let ui = cl
                .as_ref()
                .map(|cl| s(&cl.switch_value(Some(&CefString::from(UI_SWITCH)))))
                .unwrap_or_default();
            let url = s(&frame.url());
            // Trình duyệt dịch ẩn chỉ có đường gửi tin worker. Client riêng kiểm tra
            // mã trình duyệt, lượt khởi tạo, token và đúng loại lệnh ở tiến trình chính.
            if main && crate::shell::translate::is_host_url(&url, &ui) {
                if let Some(global) = context.global() {
                    let mut handler = BridgeHandler::new();
                    if let Some(mut send) = v8_value_create_function(Some(&CefString::from("translateSend")), Some(&mut handler)) {
                        global.set_value_bykey(Some(&CefString::from("__dwTranslateSend")), Some(&mut send), Default::default());
                    }
                }
                return;
            }
            // Chỉ trang thanh bên của mình (file cục bộ) mới được gửi lệnh.
            // Bảng AI cũng có `deskway.send`, nhưng tin của nó đi vào một ống riêng (handlers::AiClient), không phải lệnh của thanh bên.
            let own_ui = main && (crate::shell::is_ui_page(&url, &ui) || crate::shell::ai::is_panel(&url, &ui));
            if !own_ui {
                // Script của Deskway trên trang web, chạy trước mọi mã của trang: hàm native `send`
                // được đặt tạm lên global, script khởi đầu nhận nó qua tham số rồi xoá khỏi global
                // ngay trong cùng lượt chạy đồng bộ này, nên trang không bao giờ đọc được nó.
                // Đếm kết nối trực tiếp cũng ở đây, để tab lạnh không đóng băng trang đang giữ
                // kết nối (Zalo, Messenger, gọi video).
                if let Some(global) = context.global() {
                    let mut handler = PageHandler::new();
                    if let Some(mut send) = v8_value_create_function(Some(&CefString::from("send")), Some(&mut handler)) {
                        global.set_value_bykey(Some(&CefString::from("__dwNativeSend")), Some(&mut send), Default::default());
                        let code = page_bootstrap(main, url.starts_with("http"));
                        let mut ret = None;
                        let mut exc = None;
                        context.eval(Some(&CefString::from(code.as_str())), Some(&CefString::from("deskway://page.js")), 1, Some(&mut ret), Some(&mut exc));
                        // Xoá cả khi script khởi đầu lỗi cú pháp (lúc đó dòng delete trong script không chạy).
                        let mut ret = None;
                        let mut exc = None;
                        context.eval(Some(&CefString::from("delete window.__dwNativeSend;")), Some(&CefString::from("deskway://page.js")), 1, Some(&mut ret), Some(&mut exc));
                    }
                }
            }
            if !main {
                return;
            }
            // YouTube: chạy mô-đun chặn quảng cáo + SponsorBlock trước mọi mã của trang.
            if is_youtube(&url) {
                let cfg = cl
                    .as_ref()
                    .map(|cl| s(&cl.switch_value(Some(&CefString::from(YT_SWITCH)))))
                    .filter(|c| c.starts_with('{'))
                    .unwrap_or_else(|| "{}".into());
                let code = format!("(function(){{var __DW_CFG={cfg};\n{YT_SCRIPT}\n}})();");
                let mut ret = None;
                let mut exc = None;
                context.eval(
                    Some(&CefString::from(code.as_str())),
                    Some(&CefString::from("deskway://youtube.js")),
                    1,
                    Some(&mut ret),
                    Some(&mut exc),
                );
                return;
            }
            if !own_ui {
                return;
            }
            let Some(global) = context.global() else { return };
            let mut handler = BridgeHandler::new();
            let Some(mut send) = v8_value_create_function(Some(&CefString::from("send")), Some(&mut handler)) else {
                return;
            };
            let Some(mut obj) = v8_value_create_object(None, None) else { return };
            obj.set_value_bykey(Some(&CefString::from("send")), Some(&mut send), Default::default());
            global.set_value_bykey(Some(&CefString::from("deskway")), Some(&mut obj), Default::default());
        }
    }
}

fn ui_switch() -> String {
    command_line_get_global().map(|cl| s(&cl.switch_value(Some(&CefString::from(UI_SWITCH))))).unwrap_or_default()
}

/// Địa chỉ trang đang gọi cầu nối.
fn here() -> String {
    v8_context_get_current_context().and_then(|c| c.frame()).map(|f| s(&f.url())).unwrap_or_default()
}

wrap_v8_handler! {
    struct BridgeHandler;

    impl V8Handler {
        fn execute(
            &self,
            _name: Option<&CefString>,
            _object: Option<&mut V8Value>,
            arguments: Option<&[Option<V8Value>]>,
            _retval: Option<&mut Option<V8Value>>,
            _exception: Option<&mut CefString>,
        ) -> ::std::os::raw::c_int {
            let text = arguments
                .and_then(|a| a.first().cloned().flatten())
                .filter(|v| v.is_string() != 0)
                .map(|v| s(&v.string_value()))
                .unwrap_or_default();
            if text.is_empty() || text.len() > if crate::shell::ai::is_panel(&here(), &ui_switch()) { 9 << 20 } else { 64 * 1024 } {
                return 1;
            }
            let Some(ctx) = v8_context_get_current_context() else { return 1 };
            let Some(frame) = ctx.frame() else { return 1 };
            if let Some(mut msg) = process_message_create(Some(&CefString::from(MSG_CMD))) {
                if let Some(args) = msg.argument_list() {
                    args.set_string(0, Some(&CefString::from(text.as_str())));
                }
                frame.send_process_message(ProcessId::BROWSER, Some(&mut msg));
            }
            1
        }
    }
}
