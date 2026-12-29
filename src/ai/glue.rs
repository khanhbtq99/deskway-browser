//! Nối phần AI với CEF: bảng AI (một BrowserView chỉ có khi đang mở), và `Host` cho `engine`.
//! Là module con của `shell` nên dùng được các trường riêng của `Shell`; `shell.rs` chỉ gọi vào vài chỗ.
//!
//! Lệnh tới trang đi qua giao diện DevTools ngay trong tiến trình (như `cold.rs`), không mở cổng gỡ lỗi nào.

use super::*;
use crate::ai::engine::{Engine, Host, TabInfo};
use crate::ai::{pack, policy, store};
use serde_json::{json, Value};
use std::cell::Cell;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

pub const AI_URL: &str = "deskway://ai";
/// Bề rộng bảng AI, và lề 8 px bên phải như lề của trang.
const WIDTH: i32 = 372;
const GAP: i32 = 8;

/// Bảng AI là một khung bình thường nằm cạnh khung nội dung trong bố cục cửa sổ, giống một ô chia màn hình.
/// Đừng đổi lại thành lớp nổi (overlay): bố cục khi đó không biết có bảng, nên mỗi lượt xếp trang bị kéo rộng hết
/// rồi mới thu lại (đo trên Windows: 752 và 372 px, lặp mãi), chữ nhảy dòng và cú bấm rơi nhầm chỗ.
pub struct AiPanel {
    view: BrowserView,
    holder: Panel,
    window: Window,
    /// Khung đang nằm bên trái (thanh bên ở bên phải).
    left: Cell<bool>,
    win: u32,
    engine: Arc<Engine>,
}

/// Trình duyệt của tab AI đang điều khiển (-1: không có), và lúc hết hạn được tải file (mili giây).
static DRIVING: AtomicI32 = AtomicI32::new(-1);
static DOWNLOAD_UNTIL: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    crate::START.get().map(|s| s.elapsed().as_millis() as u64).unwrap_or(0)
}

/// Tab AI đang điều khiển tự tải file mà người dùng chưa đồng ý: chặn. Gọi được từ mọi luồng.
pub fn blocks_download(browser: i32) -> bool {
    browser >= 0 && DRIVING.load(Ordering::SeqCst) == browser && now_ms() > DOWNLOAD_UNTIL.load(Ordering::SeqCst)
}

pub fn panel_url() -> String {
    ui_url().replace("ui/sidebar.html", "ai/pack/panel.html")
}

/// Trang bảng AI: chỉ có một đường ống lệnh riêng, không gửi được lệnh của thanh bên.
pub fn is_panel(url: &str, sidebar_url: &str) -> bool {
    !sidebar_url.is_empty() && url.split(['?', '#']).next().unwrap_or("") == sidebar_url.replace("ui/sidebar.html", "ai/pack/panel.html")
}

wrap_panel_delegate! {
    struct AiHolder {}

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: WIDTH + GAP, height: 100 }
        }
        fn minimum_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: WIDTH + GAP, height: 100 }
        }
        fn on_layout_changed(&self, _view: Option<&mut View>, _new_bounds: Option<&Rect>) {
            defer(|sh| sh.ai_layout());
        }
    }

    impl PanelDelegate {}
}

// ---------------- DevTools trong tiến trình ----------------

type Waiting = std::collections::HashMap<i32, mpsc::Sender<Result<Value, String>>>;
static NEXT_ID: AtomicI32 = AtomicI32::new(2_000_000);
static WAITING: Mutex<Option<Waiting>> = Mutex::new(None);

thread_local! {
    static OBSERVERS: RefCell<HashMap<i32, Registration>> = Default::default();
}

wrap_dev_tools_message_observer! {
    struct AiObserver;

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            let tx = WAITING.lock().unwrap().as_mut().and_then(|w| w.remove(&message_id));
            let Some(tx) = tx else { return };
            let v: Value = result.and_then(|r| serde_json::from_slice(r).ok()).unwrap_or(Value::Null);
            let _ = tx.send(if success != 0 { Ok(v) } else { Err(v.get("message").and_then(|m| m.as_str()).unwrap_or("lỗi").to_string()) });
        }
    }
}

/// Chạy `f` trên luồng giao diện rồi chờ kết quả. Chỉ gọi từ luồng của AI.
fn on_shell<T: Send + 'static>(f: impl FnOnce(&mut Shell) -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    defer(move |sh| {
        let _ = tx.send(f(sh));
    });
    rx.recv_timeout(Duration::from_secs(10)).ok()
}

struct CefHost;

impl Host for CefHost {
    fn tab(&self, id: TabId) -> Option<TabInfo> {
        on_shell(move |sh| sh.ai_tab(id)).flatten()
    }
    fn active(&self) -> Option<TabId> {
        on_shell(|sh| sh.session.active_tab()).flatten()
    }
    fn cdp(&self, id: TabId, method: &str, params: Value, wait: Duration) -> Result<Value, String> {
        let msg = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        WAITING.lock().unwrap().get_or_insert_with(Default::default).insert(msg, tx);
        let body = serde_json::to_vec(&json!({"id": msg, "method": method, "params": params})).unwrap_or_default();
        let sent = on_shell(move |sh| {
            let Some(b) = sh.browser(id) else { return false };
            let Some(h) = b.host() else { return false };
            let _ = OBSERVERS.try_with(|o| {
                let mut o = o.borrow_mut();
                if !o.contains_key(&b.identifier()) {
                    if let Some(r) = h.add_dev_tools_message_observer(Some(&mut AiObserver::new())) {
                        o.insert(b.identifier(), r);
                    }
                }
            });
            h.send_dev_tools_message(Some(&body)) != 0
        });
        let r = if sent == Some(true) { rx.recv_timeout(wait).unwrap_or_else(|_| Err("quá giờ".into())) } else { Err("tab không nhận lệnh".into()) };
        if let Some(w) = WAITING.lock().unwrap().as_mut() {
            w.remove(&msg);
        }
        r
    }
    fn open_tab(&self, url: &str) -> Option<TabId> {
        let u = url.to_string();
        on_shell(move |sh| {
            let id = sh.session.open_tab(&u, None, true);
            sh.show_active();
            id
        })
    }
    fn activate(&self, id: TabId) {
        on_shell(move |sh| sh.ai_show(id));
    }
    fn navigate(&self, id: TabId, url: &str) {
        let u = url.to_string();
        on_shell(move |sh| {
            if let Some(f) = sh.browser(id).and_then(|b| b.main_frame()) {
                f.load_url(Some(&cs(&u)));
            }
        });
        // Chờ trang mới bắt đầu tải, để không đọc nhầm trang cũ.
        std::thread::sleep(Duration::from_millis(300));
    }
    fn back(&self, id: TabId) {
        on_shell(move |sh| {
            if let Some(b) = sh.browser(id) {
                b.go_back();
            }
        });
    }
    fn emit(&self, v: Value) {
        defer(move |sh| sh.ai_emit(&v));
    }
    fn mark(&self, id: Option<TabId>) {
        defer(move |sh| sh.ai_mark(id));
    }
    fn allow_download(&self) {
        DOWNLOAD_UNTIL.store(now_ms() + 15_000, Ordering::SeqCst);
    }
}

impl Shell {
    fn ai_tab(&self, id: TabId) -> Option<TabInfo> {
        let t = self.session.tabs.get(&id)?;
        let space = self.session.space_of(id).and_then(|s| self.session.space(s));
        let hidden_space = self.session.profile_of(id) == "private" || space.map(|s| s.profile == "private" || (s.locked && !self.unlocked.contains(&s.id))).unwrap_or(false);
        // Địa chỉ lấy từ chính trình duyệt đang chạy; tab nội bộ giữ tên deskway://.
        let url = if t.url.starts_with("deskway://") { t.url.clone() } else { self.browser(id).and_then(|b| b.main_frame()).map(|f| crate::tasks::s(&f.url())).filter(|u| !u.is_empty()).unwrap_or_else(|| t.url.clone()) };
        Some(TabInfo { url, title: t.title.clone(), loading: t.loading, hidden_space, visible: self.live.contains_key(&id) && (self.visible_all().contains(&id) || self.detached.contains_key(&id)), opener: t.opener })
    }

    fn ai_show(&mut self, id: TabId) {
        if let Some(sp) = self.session.space_of(id) {
            if sp != self.session.active_space {
                self.handle(Command::SpaceSwitch { space: sp });
            }
        }
        self.handle(Command::Activate { tab: id });
    }

    fn ai_mark(&mut self, id: Option<TabId>) {
        let b = id.and_then(|t| self.browser(t)).map(|b| b.identifier()).unwrap_or(-1);
        let old = DRIVING.swap(b, Ordering::SeqCst);
        if b < 0 {
            // Xong việc: bỏ hết liên lạc DevTools với các tab.
            let _ = OBSERVERS.try_with(|o| o.borrow_mut().clear());
        }
        if old != b {
            self.ui_call(&format!("window.__dwAi&&__dwAi.mark({})", id.map(|t| t.to_string()).unwrap_or("null".into())));
        }
    }

    fn ai_emit(&self, v: &Value) {
        if let Some(f) = self.ai.as_ref().and_then(|a| a.view.browser()).and_then(|b| b.main_frame()) {
            f.execute_java_script(Some(&cs(&format!("window.__ai&&__ai.recv({v})"))), Some(&cs("deskway://shell")), 0);
        }
    }

    /// Đặt bảng AI vào khung của nó, và khung ở phía đối diện thanh bên. Chỉ đụng tới khi có gì đổi.
    pub(super) fn ai_layout(&self) {
        let Some(a) = &self.ai else { return };
        let right = self.settings.sidebar_right;
        if a.left.get() != right {
            a.left.set(right);
            a.window.reorder_child_view(Some(&mut View::from(&a.holder)), if right { 0 } else { -1 });
            a.window.invalidate_layout();
            a.window.layout();
        }
        let b = a.holder.bounds();
        let want = Rect { x: if right { GAP } else { 0 }, y: top_inset(), width: (b.width - GAP).max(1), height: (b.height - top_inset() - GAP).max(1) };
        let v = View::from(&a.view);
        let cur = v.bounds();
        if (cur.x, cur.y, cur.width, cur.height) != (want.x, want.y, want.width, want.height) {
            v.set_bounds(Some(&want));
        }
    }

    pub(super) fn ai_theme(&self) {
        let c = self.chrome_rgb;
        let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
        if let Some(a) = &self.ai {
            a.holder.set_background_color(0xFF000000 | c);
        }
        self.ai_emit(&json!({"t": "theme", "dark": r * 299 + g * 587 + b * 114 < 128_000, "bg": format!("rgb({r},{g},{b})")}));
    }

    fn ai_relayout(&mut self, w: &Window) {
        w.invalidate_layout();
        w.layout();
        self.ai_layout();
        let v = self.visible_tabs();
        self.layout_split(&v);
        self.ui_call(&format!("window.__dwAi&&__dwAi.open({})", self.ai.is_some()));
    }

    /// Mở hoặc đóng bảng AI. Chưa cài gói AI thì mở trang cài đặt AI.
    pub(super) fn ai_toggle(&mut self) {
        if self.ai.is_some() {
            return self.ai_close();
        }
        if !pack::installed(&profile()) {
            return self.open_internal(AI_URL);
        }
        if let Err(e) = pack::ready(&profile()) {
            self.ui_call(&format!("__dw.toast({})", json!(e)));
            return self.open_internal(AI_URL);
        }
        let Some(w) = self.window.clone() else { return };
        let settings = BrowserSettings { background_color: 0xFF000000 | self.chrome_rgb, ..Default::default() };
        let mut delegate = TabViewDelegate::new(0);
        let mut client = handlers::ai_client();
        let Some(view) = browser_view_create(Some(&mut client), Some(&cs(&panel_url())), Some(&settings), None, None, Some(&mut delegate)) else { return };
        view.set_prefer_accelerators(1);
        let Some(holder) = panel_create(Some(&mut AiHolder::new())) else { return };
        holder.set_background_color(0xFF000000 | self.chrome_rgb);
        holder.add_child_view(Some(&mut View::from(&view)));
        w.add_child_view(Some(&mut View::from(&holder)));
        let engine = Engine::new(Arc::new(CefHost), profile());
        self.ai = Some(AiPanel { view: view.clone(), holder, window: w.clone(), left: Cell::new(false), win: self.cur_win, engine });
        self.ai_relayout(&w);
        view.request_focus();
    }

    pub(super) fn ai_close(&mut self) {
        let Some(a) = self.ai.take() else { return };
        // Dừng việc đang làm; luồng phụ bỏ viền trên trang rồi hết.
        a.engine.handle(json!({"cmd": "stop"}));
        // Trả bàn phím về trang trước, rồi mới gỡ khung và huỷ trình duyệt của bảng theo đúng thứ tự như tab ngủ.
        if let Some(v) = self.session.active_tab().and_then(|t| self.live.get(&t)) {
            v.request_focus();
        }
        a.view.set_visible(0);
        a.holder.remove_child_view(Some(&mut View::from(&a.view)));
        a.window.remove_child_view(Some(&mut View::from(&a.holder)));
        self.ai_relayout(&a.window);
        match a.view.browser() {
            Some(_) => handlers::bury(a.view),
            None => drop(a.view), // trình duyệt chưa kịp tạo
        }
    }

    /// Cửa sổ `win` sắp đóng (hoặc đã đóng, `gone`): bảng AI nằm trong nó đóng theo.
    pub(super) fn ai_window_gone(&mut self, win: u32, gone: bool) {
        if self.ai.as_ref().map(|a| a.win == win).unwrap_or(false) {
            if gone {
                if let Some(a) = self.ai.take() {
                    a.engine.stop();
                }
                DRIVING.store(-1, Ordering::SeqCst);
            } else {
                self.ai_close();
            }
        }
    }

    /// Tin từ bảng AI (đã kiểm là đúng trang của gói).
    pub fn ai_message(&mut self, text: String) {
        let Ok(v) = serde_json::from_str::<Value>(&text) else { return };
        match v.get("cmd").and_then(|c| c.as_str()) {
            Some("close") => self.ai_close(),
            Some("settings") => self.open_internal(AI_URL),
            _ => {
                if v.get("cmd").and_then(|c| c.as_str()) == Some("state") {
                    self.ai_theme();
                }
                if let Some(a) = &self.ai {
                    a.engine.handle(v);
                }
            }
        }
    }

    /// Chỉ trong bài thử: chạy JS trên bảng AI như người dùng bấm.
    pub(super) fn ai_test(&self, js: &str) {
        if let Some(f) = self.ai.as_ref().and_then(|a| a.view.browser()).and_then(|b| b.main_frame()) {
            f.execute_java_script(Some(&cs(js)), Some(&cs("deskway://test")), 0);
        }
    }

    // ---------------- Trang cài đặt AI (deskway://ai) và nút trên thanh bên ----------------

    pub(super) fn ai_command(&mut self, op: String, data: Value) {
        let p = profile();
        let feed = crate::update::addon_feed(&self.settings.update_url, &self.settings.update_channel);
        let text = |k: &str| data.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        match op.as_str() {
            "toggle" => return self.ai_toggle(),
            "button" => {
                return self.ui_call(&format!("window.__dwAi&&__dwAi.button({},{})", pack::installed(&p), self.ai.is_some()));
            }
            "settings" => return self.open_internal(AI_URL),
            "state" => {}
            "install" => {
                self.ai_push(json!({"busy": "install"}));
                std::thread::spawn(move || {
                    let r = pack::install(&p, &feed);
                    defer(move |sh| {
                        match r {
                            Ok(_) => sh.ai_push(json!({"busy": "", "ok": "Đã bật. Bấm nút AI ở chân thanh bên, hoặc Ctrl+Shift+A."})),
                            Err(e) => sh.ai_push(json!({"busy": "", "error": e})),
                        }
                        sh.ai_command("button".into(), Value::Null);
                    });
                });
                return;
            }
            "remove" => {
                self.ai_close();
                pack::remove(&p);
                if data.get("key") == Some(&Value::Bool(true)) {
                    store::forget_key(&p);
                    let _ = std::fs::remove_dir_all(store::dir(&p));
                }
                self.ai_command("button".into(), Value::Null);
            }
            "save" => {
                let mut c = store::Config::load(&p);
                let old = c.base_url();
                let provider = text("provider");
                if matches!(provider.as_str(), "openai" | "anthropic" | "gemini") {
                    c.provider = provider;
                }
                c.base = match text("base").trim() {
                    "" => String::new(),
                    b => match store::check_base(b) {
                        Ok(b) => b,
                        Err(e) => return self.ai_push(json!({"error": e})),
                    },
                };
                c.model = text("model").trim().to_string();
                let num = |k: &str, d: u64, lo: u64, hi: u64| data.get(k).and_then(|x| x.as_u64()).unwrap_or(d).clamp(lo, hi);
                c.max_steps = num("max_steps", 40, 1, 500) as u32;
                c.max_tokens = num("max_tokens", 400_000, 5_000, 20_000_000);
                c.allow_gov = data.get("allow_gov") == Some(&Value::Bool(true));
                if let Some(l) = data.get("blocked").and_then(|b| b.as_array()) {
                    c.blocked = l.iter().filter_map(|x| x.as_str()).filter_map(policy::clean_site).collect();
                    c.blocked.sort();
                    c.blocked.dedup();
                }
                // Đổi địa chỉ: khoá cũ không đi theo, và phải đồng ý lại nơi nhận dữ liệu.
                if c.base_url() != old {
                    store::forget_key(&p);
                    c.consent = String::new();
                }
                if let Err(e) = c.save(&p) {
                    return self.ai_push(json!({"error": e}));
                }
                self.ai_emit(&json!({"t": "tab"}));
            }
            "key" => {
                let c = store::Config::load(&p);
                match store::save_key(&p, &c.base_url(), &text("key")) {
                    Ok(()) => self.ai_push(json!({"ok": if text("key").trim().is_empty() { "Đã xoá khoá." } else { "Đã lưu khoá, mã hoá trên máy này." }})),
                    Err(e) => self.ai_push(json!({"error": e})),
                }
                self.ai_emit(&json!({"t": "tab"}));
                return;
            }
            "models" => {
                self.ai_push(json!({"busy": "models"}));
                std::thread::spawn(move || {
                    let c = store::Config::load(&p);
                    let key = store::load_key(&p, &c.base_url());
                    let r = crate::ai::net::models(&c, key.as_deref());
                    defer(move |sh| match r {
                        Ok(l) if l.is_empty() => sh.ai_push(json!({"busy": "", "error": "Nối được nhưng địa chỉ này không có danh sách mô hình. Bạn gõ tên mô hình vào ô."})),
                        Ok(l) => sh.ai_push(json!({"busy": "", "models": l, "ok": "Nối được."})),
                        Err(e) => sh.ai_push(json!({"busy": "", "error": e})),
                    });
                });
                return;
            }
            _ => return,
        }
        self.ai_push(json!({}));
    }

    /// Gửi trạng thái sang trang cài đặt AI. Khoá không bao giờ gửi, chỉ báo có hay chưa.
    fn ai_push(&self, mut extra: Value) {
        let p = profile();
        let c = store::Config::load(&p);
        extra["installed"] = pack::installed(&p).into();
        extra["has_key"] = store::load_key(&p, &c.base_url()).is_some().into();
        extra["config"] = serde_json::to_value(&c).unwrap_or_default();
        extra["base_default"] = json!({"openai": store::default_base("openai"), "anthropic": store::default_base("anthropic"), "gemini": store::default_base("gemini")});
        extra["never"] = json!(policy::NEVER.len());
        self.ui_call(&format!("window.__dw&&__dw.ai&&__dw.ai({extra})"));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn panel_page() {
        let sb = "file:///C:/Users/k/AppData/Local/Deskway/ui/sidebar.html";
        assert!(super::is_panel("file:///C:/Users/k/AppData/Local/Deskway/ai/pack/panel.html", sb));
        assert!(super::is_panel("file:///C:/Users/k/AppData/Local/Deskway/ai/pack/panel.html#x", sb));
        for u in ["file:///C:/Users/k/AppData/Local/Deskway/ai/pack/panel.html/x", "file:///C:/x/ai/pack/panel.html", "https://a.vn/ai/pack/panel.html", sb] {
            assert!(!super::is_panel(u, sb), "{u}");
        }
        assert!(!super::is_panel("", ""));
        // Bảng AI không được coi là trang giao diện (nên không gửi được lệnh của thanh bên).
        assert!(!super::is_ui_page("file:///C:/Users/k/AppData/Local/Deskway/ai/pack/panel.html", sb));
        assert!(super::is_ui_page("file:///C:/Users/k/AppData/Local/Deskway/ui/ai.html", sb));
    }
}
