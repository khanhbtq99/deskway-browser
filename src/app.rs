//! Ứng dụng CEF: cấu hình dòng lệnh Chromium, khởi động vỏ, và cầu nối JS cho thanh bên.

use crate::tasks::{opt, s};
use cef::*;

/// Công tắc truyền địa chỉ giao diện cho tiến trình render,
/// để chỉ trang thanh bên của mình mới có đối tượng `deskway`.
pub const UI_SWITCH: &str = "deskway-ui";
pub const MSG_CMD: &str = "dw.cmd";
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

/// Đếm kết nối trực tiếp đang mở của trang, báo "[deskway-live]1" khi có và "0" khi hết.
/// Ý tưởng từ Ardia (đóng băng trang làm rớt WebSocket, nên trang đang giữ kết nối thì không đóng băng);
/// mã viết riêng cho Deskway.
const LIVE_JS: &str = "(()=>{if(window.__dwLive)return;window.__dwLive=1;let n=0,last=0;\
const rep=()=>{const on=n>0?1:0;if(on!==last){last=on;console.log('[deskway-live]'+on);}};\
const track=(name,hook)=>{const C=window[name];if(typeof C!=='function')return;\
window[name]=new Proxy(C,{construct(t,a,nt){const o=Reflect.construct(t,a,nt);let done=false;n++;rep();\
const end=()=>{if(!done){done=true;n--;rep();}};try{hook(o,end);}catch(e){}return o;}});};\
track('WebSocket',(o,end)=>{o.addEventListener('close',end);});\
track('RTCPeerConnection',(o,end)=>{const c=()=>{if(o.signalingState==='closed'||o.connectionState==='closed'||o.connectionState==='failed')end();};\
o.addEventListener('signalingstatechange',c);o.addEventListener('connectionstatechange',c);const cl=o.close.bind(o);o.close=()=>{cl();end();};});\
track('WebTransport',(o,end)=>{o.closed.then(end,end);});})();";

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
                let (ok, before, after) = crate::cold::LAST_TRIM.with(|c| c.get());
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

        fn on_context_created(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            let (Some(frame), Some(context)) = (frame, context) else { return };
            if frame.is_main() == 0 {
                return;
            }
            let cl = command_line_get_global();
            let ui = cl
                .as_ref()
                .map(|cl| s(&cl.switch_value(Some(&CefString::from(UI_SWITCH)))))
                .unwrap_or_default();
            let url = s(&frame.url());
            // Trang web thường: đếm kết nối trực tiếp (WebSocket, WebRTC, WebTransport) trước mọi mã
            // của trang, để tab lạnh không đóng băng trang đang giữ kết nối (Zalo, Messenger, gọi video).
            if url.starts_with("http") && !crate::shell::is_ui_page(&url, &ui) {
                let mut ret = None;
                let mut exc = None;
                context.eval(Some(&CefString::from(LIVE_JS)), Some(&CefString::from("deskway://live.js")), 1, Some(&mut ret), Some(&mut exc));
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
            // Chỉ trang thanh bên của mình (file cục bộ) mới được gửi lệnh.
            // Bảng AI cũng có `deskway.send`, nhưng tin của nó đi vào một ống riêng (handlers::AiClient), không phải lệnh của thanh bên.
            if !crate::shell::is_ui_page(&url, &ui) && !crate::shell::ai::is_panel(&url, &ui) {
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
