//! Nút native của trang chia màn hình. Chỉ có một cụm nút ở cửa sổ đang dùng.
//! Không tạo/gỡ overlay trong callback xếp bố cục, hoặc trong callback bấm nút.
use super::*;

const W: i32 = 34;
const H: i32 = 30;
const MARGIN: i32 = 16; // xa góc bo 12px và viền 1px của Calm
const TOP: i32 = 6;
const HIT_HEIGHT: i32 = TOP + H + 6;
const INTERVAL: i64 = 75;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action { Swap, Return, Close }

fn actions(calm: bool) -> &'static [Action] {
    if calm { &[Action::Swap, Action::Return, Action::Close] } else { &[Action::Return] }
}

fn bar_rect(pane: &Rect, calm: bool) -> Option<Rect> {
    let count = actions(calm).len() as i32;
    let width = count * W;
    if pane.width < width + 2 * MARGIN || pane.height < HIT_HEIGHT + TOP {
        return None;
    }
    Some(Rect { x: pane.x + pane.width - MARGIN - width, y: pane.y + TOP, width, height: H })
}

fn hover_at(pane: &Rect, cursor: &Point, calm: bool) -> bool {
    bar_rect(pane, calm).is_some() &&
        cursor.x >= pane.x && cursor.x < pane.x + pane.width &&
        cursor.y >= pane.y && cursor.y < pane.y + HIT_HEIGHT
}

fn selection_after_close(tabs: &[TabId], active: Option<TabId>, tab: TabId) -> Option<TabId> {
    if active != Some(tab) { return active; }
    let i = tabs.iter().position(|t| *t == tab)?;
    tabs.get((i + 1) % tabs.len()).copied().filter(|t| *t != tab)
}

fn clamp_index(calm: bool, index: usize) -> usize { index.min(actions(calm).len() - 1) }

fn next_key(tabs: &[TabId], calm: bool, current: (TabId, usize), reverse: bool) -> Option<(TabId, usize)> {
    let n = actions(calm).len();
    let i = tabs.iter().position(|t| *t == current.0)?;
    let total = tabs.len() * n;
    if total == 0 { return None; }
    let index = i * n + clamp_index(calm, current.1);
    let next = if reverse { (index + total - 1) % total } else { (index + 1) % total };
    Some((tabs[next / n], next % n))
}

// Khớp cờ của cef_event_flags_t; không nuốt Ctrl+Tab, Alt+Tab hay phím hệ thống.
fn key_command(code: i32, flags: u32, system: bool) -> Option<i32> {
    use cef::sys::cef_event_flags_t as F;
    let modified = F::EVENTFLAG_CONTROL_DOWN.0 as u32 | F::EVENTFLAG_ALT_DOWN.0 as u32
        | F::EVENTFLAG_COMMAND_DOWN.0 as u32 | F::EVENTFLAG_ALTGR_DOWN.0 as u32;
    if system || flags & modified != 0 { return None; }
    let shift = flags & F::EVENTFLAG_SHIFT_DOWN.0 as u32 != 0;
    match (code, shift) {
        (0x09, false) => Some(acc::PANE_NEXT),
        (0x09, true) => Some(acc::PANE_PREV),
        (0x0D | 0x20, false) => Some(acc::PANE_PRESS),
        (0x1B, false) => Some(acc::PANE_ESCAPE),
        _ => None,
    }
}

/// CEF có thể gửi RAWKEYDOWN rồi KEYDOWN, CHAR, KEYUP hoặc phím giữ lặp.
/// Chỉ thực hiện một lần cho mỗi cú bấm, kể cả khi cú bấm đã kết thúc chế độ phím.
#[derive(Default)]
struct PaneKeyGate {
    held: HashMap<i32, KeyEventType>,
}
impl PaneKeyGate {
    fn route(&mut self, e: &KeyEvent, enabled: bool) -> (bool, Option<i32>) {
        let code = e.windows_key_code;
        if e.type_ == KeyEventType::KEYUP {
            return (self.held.remove(&code).is_some(), None);
        }
        if e.type_ == KeyEventType::CHAR {
            // CHAR có thể dùng mã ký tự thay cho VKEY (Tab, Enter và Space).
            return (self.held.contains_key(&code) || self.held.contains_key(&(e.character as i32)), None);
        }
        if e.type_ != KeyEventType::RAWKEYDOWN && e.type_ != KeyEventType::KEYDOWN { return (false, None); }
        let repeat = e.modifiers & cef::sys::cef_event_flags_t::EVENTFLAG_IS_REPEAT.0 as u32 != 0;
        if let Some(first) = self.held.get(&code) {
            if repeat || (*first == KeyEventType::RAWKEYDOWN && e.type_ == KeyEventType::KEYDOWN) {
                return (true, None);
            }
            // KEYUP có thể mất khi cửa sổ đổi focus; một RAWKEYDOWN mới không lặp là cú bấm mới.
            self.held.remove(&code);
        }
        let Some(command) = key_command(code, e.modifiers, e.is_system_key != 0).filter(|_| enabled) else { return (false, None) };
        self.held.insert(code, e.type_);
        (true, if repeat { None } else { Some(command) })
    }
}

// CEF gọi trên UI thread, cần trả lời đồng bộ để phím không đi vào renderer.
// Chỉ quyết định chặn phím ở đây; thao tác/xoá overlay ở lượt hẹn riêng.
pub(crate) fn pane_keyboard_event(browser: i32, event: &KeyEvent) -> bool {
    SHELL.try_with(|cell| {
        let Ok(mut shell) = cell.try_borrow_mut() else { return false };
        let Some(sh) = shell.as_mut() else { return false };
        if sh.pane_buttons.keyboard.is_none() && sh.pane_buttons.key_gate.held.is_empty() { return false; }
        let source = sh.win_of_sidebar(browser) == Some(sh.cur_win)
            || sh.tab_of(browser).is_some_and(|t| sh.visible_tabs().contains(&t)
                && sh.view_win.get(&t).copied().unwrap_or(sh.cur_win) == sh.cur_win);
        if !source { return false; }
        let active = sh.pane_buttons.keyboard.is_some() && sh.pane_controls_allowed()
            && sh.pane_buttons.key_host == sh.session.active_tab()
            && sh.pane_buttons.owner == Some(sh.cur_win);
        let (handled, command) = sh.pane_buttons.key_gate.route(event, active);
        if let Some(command) = command {
            let (win, epoch) = (sh.cur_win, sh.pane_buttons.key_epoch);
            post_ui_delayed(30, move || defer(move |sh| {
                if sh.cur_win == win && sh.pane_buttons.key_epoch == epoch {
                    sh.pane_accelerator(win, command);
                }
            }));
        }
        handled
    }).unwrap_or(false)
}

macro_rules! images {
    ($kind:literal, $theme:literal) => {[
        include_bytes!(concat!("../../assets/panes/", $kind, "-", $theme, "@1x.png")) as &[u8],
        include_bytes!(concat!("../../assets/panes/", $kind, "-", $theme, "@2x.png")) as &[u8],
        include_bytes!(concat!("../../assets/panes/", $kind, "-", $theme, "-hover@1x.png")) as &[u8],
        include_bytes!(concat!("../../assets/panes/", $kind, "-", $theme, "-hover@2x.png")) as &[u8],
        include_bytes!(concat!("../../assets/panes/", $kind, "-", $theme, "-press@1x.png")) as &[u8],
        include_bytes!(concat!("../../assets/panes/", $kind, "-", $theme, "-press@2x.png")) as &[u8],
        include_bytes!(concat!("../../assets/panes/", $kind, "-", $theme, "-focus@1x.png")) as &[u8],
        include_bytes!(concat!("../../assets/panes/", $kind, "-", $theme, "-focus@2x.png")) as &[u8],
    ]};
}
fn pngs(action: Action, calm: bool, dark: bool) -> [&'static [u8]; 8] {
    match (action, calm, dark) {
        (Action::Swap, _, false) => images!("swap", "light"),
        (Action::Swap, _, true) => images!("swap", "dark"),
        (Action::Close, _, false) => images!("close", "light"),
        (Action::Close, _, true) => images!("close", "dark"),
        (Action::Return, true, false) => images!("return", "light"),
        (Action::Return, true, true) => images!("return", "dark"),
        (Action::Return, false, false) => images!("return", "frost-light"),
        (Action::Return, false, true) => images!("return", "frost-dark"),
    }
}
fn img(a: &[u8], b: &[u8]) -> Option<cef::Image> {
    let i = image_create()?;
    i.add_png(1.0, Some(a));
    i.add_png(2.0, Some(b));
    Some(i)
}

struct NativeButton {
    ctrl: OverlayController,
    view: LabelButton,
    normal: Option<cef::Image>,
    hot: Option<cef::Image>,
    focus: Option<cef::Image>,
}
struct Bar {
    tab: TabId,
    calm: bool,
    dark: bool,
    buttons: Vec<NativeButton>,
    focused: Option<usize>,
}

#[derive(Default)]
pub(super) struct PaneButtons {
    owner: Option<u32>,
    pending: bool,
    f6: bool,
    key_gate: PaneKeyGate,
    key_epoch: u64,
    key_host: Option<TabId>,
    mouse_cancel: bool,
    keyboard: Option<(TabId, usize)>,
    bar: Option<Bar>,
}

wrap_button_delegate! {
    struct PaneButtonDelegate {
        win: u32,
        tab: TabId,
        action: Action,
    }
    impl ViewDelegate {}
    impl ButtonDelegate {
        fn on_button_pressed(&self, _button: Option<&mut Button>) {
            let (win, tab, action) = (self.win, self.tab, self.action);
            post_ui_delayed(30, move || defer(move |sh| sh.pane_action(win, tab, action)));
        }
    }
}

impl Shell {
    /// Chỉ cho bài thử: vùng nút của từng trang, cụm nút đang hiện và nút đang chọn bằng phím (toạ độ trong cửa sổ).
    pub(super) fn pane_probe(&self) -> serde_json::Value {
        let bar = self.pane_buttons.bar.as_ref().map(|bar| serde_json::json!({
            "tab": bar.tab,
            "focused": bar.focused,
            "buttons": bar.buttons.iter().map(|b| { let r = b.ctrl.bounds(); [r.x, r.y, r.width, r.height] }).collect::<Vec<_>>(),
        }));
        serde_json::json!({
            "bar": bar,
            "keyboard": self.pane_buttons.keyboard,
            "targets": self.pane_targets().into_iter().map(|(t, _, at)| serde_json::json!({"tab": t, "at": [at.x, at.y, at.width, at.height]})).collect::<Vec<_>>(),
        })
    }

    fn pane_controls_allowed(&self) -> bool {
        !self.temp_ctx && !self.keys_capture && !self.desk && !self.peek && !self.center_bar
            && self.peek_view.is_none() && self.tab_drag.is_none() && self.ai.is_none()
            && (self.panel_open.is_none() || self.panel_reserve() > 0)
            && self.window.as_ref().is_some_and(|w| w.is_valid() != 0 && w.is_fullscreen() == 0 && w.is_active() != 0)
    }

    fn pane_targets(&self) -> Vec<(TabId, Rect, Rect)> {
        if !self.pane_controls_allowed() { return vec![]; }
        let visible = self.visible_tabs();
        if visible.len() < 2 { return vec![]; }
        let Some(w) = &self.window else { return vec![] };
        let calm = self.settings.look == "calm";
        visible.into_iter().filter_map(|t| {
            let v = View::from(self.live.get(&t)?);
            if v.is_visible() == 0 { return None; }
            let b = v.bounds_in_screen();
            let o = Self::view_origin_in_window(w, &v);
            let pane = Rect { x: o.x, y: o.y, width: b.width, height: b.height };
            let at = bar_rect(&pane, calm)?;
            // Không đè lên thẻ/hộp thoại native của thanh bên.
            if self.pops.iter().any(|p| p.shown && p.ctrl.is_visible() != 0 && overlaps(&p.ctrl.bounds(), &at)) {
                return None;
            }
            Some((t, b, at))
        }).collect()
    }

    // Gọi được cả khi CEF đang bố cục. Chỉ ẩn overlay cũ, hẹn một lượt riêng.
    pub(super) fn pane_buttons_layout(&mut self, visible: &[TabId]) {
        if self.temp_ctx { return; }
        // Giữ nguyên vị trí cả cụm trong cú bấm, cả khi layout được gọi xen giữa.
        if self.pane_buttons.bar.is_some() && mouse_held() {
            self.pane_schedule(INTERVAL);
            return;
        }
        if visible.len() < 2 || !self.pane_controls_allowed()
            || self.pane_buttons.bar.as_ref().is_some_and(|bar| bar.calm != (self.settings.look == "calm")) {
            self.pane_hide();
        } else if let Some(tab) = self.pane_buttons.bar.as_ref().map(|bar| bar.tab) {
            // Trong layout chỉ đổi bounds của nút đã có, không tạo/gỡ nút.
            let at = self.pane_targets().into_iter().find(|(t, _, _)| *t == tab).map(|(_, _, r)| r);
            if let Some(at) = at {
                if let Some(bar) = &self.pane_buttons.bar {
                    for (i, button) in bar.buttons.iter().enumerate() {
                        let r = Rect { x: at.x + i as i32 * W, y: at.y, width: W, height: H };
                        let old = button.ctrl.bounds();
                        if (old.x, old.y, old.width, old.height) != (r.x, r.y, r.width, r.height) {
                            button.ctrl.set_bounds(Some(&r));
                        }
                    }
                }
            } else {
                self.pane_hide();
            }
        }
        if visible.len() > 1 || self.pane_buttons.owner.is_some() {
            self.pane_schedule(0);
        }
    }

    pub(crate) fn pane_buttons_activation(&mut self, win: u32, on: bool) {
        if win != self.cur_win { return; }
        if !on { self.pane_hide(); }
        self.pane_schedule(0);
    }

    fn pane_schedule(&mut self, delay: i64) {
        if self.pane_buttons.pending { return; }
        self.pane_buttons.pending = true;
        post_ui_delayed(delay, || defer(|sh| sh.pane_tick()));
    }

    fn pane_hide(&mut self) {
        if let Some(bar) = &self.pane_buttons.bar {
            for b in &bar.buttons {
                if b.ctrl.is_valid() != 0 && b.ctrl.is_visible() != 0 { b.ctrl.set_visible(0); }
            }
        }
    }

    // Gọi từ tick hoặc phím/nút đã hẹn 30ms. Không chạy giữa lúc xếp bố cục.
    fn pane_drop_bar(&mut self) {
        if let Some(bar) = self.pane_buttons.bar.take() {
            for b in bar.buttons {
                if b.ctrl.is_valid() != 0 { b.ctrl.destroy(); }
            }
        }
    }

    fn pane_window(&self, id: u32) -> Option<Window> {
        let w = if self.cur_win == id { self.window.clone() }
        else { self.wins.iter().find(|(w, _)| *w == id).and_then(|(_, ctx)| ctx.window.clone()) };
        w.filter(|w| w.is_valid() != 0)
    }

    fn pane_end_keyboard(&mut self) {
        self.pane_buttons.key_epoch = self.pane_buttons.key_epoch.wrapping_add(1);
        self.pane_buttons.key_host = None;
        self.pane_buttons.keyboard = None;
        self.pane_buttons.mouse_cancel = false;
    }

    fn pane_release(&mut self) {
        self.pane_end_keyboard();
        if self.pane_buttons.f6 {
            if let Some(w) = self.pane_buttons.owner.and_then(|id| self.pane_window(id)) {
                w.remove_accelerator(acc::PANE_FOCUS);
            }
        }
        self.pane_buttons.f6 = false;
        self.pane_buttons.owner = None;
        self.pane_drop_bar();
    }

    // Trước khi chuyển cửa sổ hoặc đặt lại phím: không giữ bàn phím/overlay của cửa sổ cũ.
    // Không huỷ ở đây vì có thể gọi từ callback CEF; tick sẽ huỷ.
    pub(super) fn pane_controls_reset(&mut self) {
        self.pane_hide();
        self.pane_end_keyboard();
        self.pane_buttons.key_gate.held.clear();
        if self.pane_buttons.f6 {
            if let Some(w) = self.pane_buttons.owner.and_then(|id| self.pane_window(id)) {
                w.remove_accelerator(acc::PANE_FOCUS);
            }
            self.pane_buttons.f6 = false;
        }
        self.pane_schedule(0);
    }

    pub(super) fn pane_window_gone(&mut self, id: u32) {
        if self.pane_buttons.owner == Some(id) {
            // CEF đã huỷ overlay của cửa sổ này: chỉ bỏ tham chiếu.
            self.pane_buttons.owner = None;
            self.pane_buttons.bar = None;
            self.pane_buttons.f6 = false;
            self.pane_end_keyboard();
            self.pane_buttons.key_gate.held.clear();
        }
    }

    fn pane_tick(&mut self) {
        self.pane_buttons.pending = false;
        if self.pane_buttons.owner.is_some_and(|id| id != self.cur_win) {
            self.pane_release();
        }
        // Đặc biệt khi đang điều hướng bằng phím rồi bấm một nút khác: giữ nguyên
        // overlay, không kiểm/đổi focus, không dựng lại giữa mouse-down và mouse-up.
        if mouse_held() && self.pane_buttons.bar.is_some() {
            if self.pane_buttons.keyboard.is_some() {
                if let Some(p) = cursor_dip() {
                    if let Some(bar) = &self.pane_buttons.bar {
                        let inside = bar.buttons.iter().any(|b| {
                            let r = b.ctrl.bounds_in_screen();
                            p.x >= r.x && p.x < r.x + r.width && p.y >= r.y && p.y < r.y + r.height
                        });
                        self.pane_buttons.mouse_cancel |= !inside;
                    }
                }
            }
            self.pane_schedule(INTERVAL);
            return;
        }
        if self.pane_buttons.mouse_cancel { self.pane_end_keyboard(); }
        let targets = self.pane_targets();
        if targets.is_empty() {
            self.pane_release();
            // Khi đang chia mà menu hay cửa sổ phụ che trang, kiểm tra lại sau;
            // khi hết chia hoặc cửa sổ không hoạt động thì dừng hẳn.
            if !self.temp_ctx && self.visible_tabs().len() > 1 &&
                self.window.as_ref().is_some_and(|w| w.is_active() != 0) {
                self.pane_schedule(250);
            }
            return;
        }
        self.pane_buttons.owner = Some(self.cur_win);
        if !self.pane_buttons.f6 {
            // Cùng nguồn với dòng chỉ đọc trong Cài đặt > Phím tắt.
            if let Some((key, shift, ctrl, alt)) = crate::keys::pane_focus_combo(&self.settings.keys).and_then(crate::keys::parse) {
                if let Some(w) = &self.window {
                    w.set_accelerator(acc::PANE_FOCUS, key, shift, ctrl, alt, 1);
                    self.pane_buttons.f6 = true;
                }
            }
        }
        let calm = self.settings.look == "calm";
        if let Some((tab, index)) = self.pane_buttons.keyboard {
            // Focus thật vẫn ở trang đã mở chế độ phím. Đổi tab bằng lệnh khác thì thôi;
            // đổi theme thì kẹp chỉ số về nút thật (Frost chỉ có nút thu về).
            if self.pane_buttons.key_host == self.session.active_tab() {
                if let Some((_, _, rect)) = targets.iter().find(|(t, _, _)| *t == tab) {
                    let index = clamp_index(calm, index);
                    self.pane_buttons.keyboard = Some((tab, index));
                    self.pane_show(tab, rect.clone(), Some(index));
                    self.pane_schedule(INTERVAL);
                    return;
                }
            }
            self.pane_end_keyboard();
        }
        // Không tạo nút dưới con trỏ khi đang kéo chọn chữ/bấm trên trang.
        // Nếu đã bấm một nút thì giữ nguyên nó đến lúc nhả chuột.
        if mouse_held() {
            if self.pane_buttons.bar.as_ref().is_some_and(|b| !targets.iter().any(|(t, _, _)| *t == b.tab)) {
                self.pane_hide();
            }
            self.pane_schedule(INTERVAL);
            return;
        }
        let hovered = cursor_dip().and_then(|p| targets.iter().find(|(_, pane, _)| hover_at(pane, &p, calm)));
        if let Some((tab, _, rect)) = hovered {
            self.pane_show(*tab, rect.clone(), None);
        } else {
            self.pane_drop_bar();
        }
        self.pane_schedule(INTERVAL);
    }

    fn pane_show(&mut self, tab: TabId, at: Rect, focus: Option<usize>) {
        let calm = self.settings.look == "calm";
        let dark = is_dark(self.chrome_rgb);
        let rebuild = !self.pane_buttons.bar.as_ref().is_some_and(|b| b.tab == tab && b.calm == calm && b.dark == dark);
        if rebuild {
            self.pane_drop_bar();
            let Some(w) = self.window.clone() else { return };
            let mut buttons = Vec::new();
            for &action in actions(calm) {
                let tip = match action {
                    Action::Swap => tr("Đổi chỗ trang"),
                    Action::Return => tr("Thu về một trang"),
                    Action::Close => tr("Bỏ trang khỏi màn hình chia"),
                };
                let Some(view) = label_button_create(Some(&mut PaneButtonDelegate::new(self.cur_win, tab, action)), Some(&cs(""))) else { break };
                let png = pngs(action, calm, dark);
                let (mut normal, mut hot, mut down, focused) = (img(png[0], png[1]), img(png[2], png[3]), img(png[4], png[5]), img(png[6], png[7]));
                view.set_image(ButtonState::NORMAL, normal.as_mut());
                view.set_image(ButtonState::HOVERED, hot.as_mut());
                view.set_image(ButtonState::PRESSED, down.as_mut());
                view.set_horizontal_alignment(HorizontalAlignment::CENTER);
                view.set_insets(Some(&Insets { top: 0, left: 0, bottom: 0, right: 0 }));
                view.set_minimum_size(Some(&Size { width: W, height: H }));
                view.set_maximum_size(Some(&Size { width: W, height: H }));
                view.set_ink_drop_enabled(0);
                view.set_background_color(0x00000000);
                view.set_tooltip_text(Some(&cs(tip)));
                view.set_accessible_name(Some(&cs(tip)));
                view.set_focusable(0);
                let mut v = View::from(&view);
                let Some(ctrl) = w.add_overlay_view(Some(&mut v), DockingMode::CUSTOM, 0) else { break };
                buttons.push(NativeButton { ctrl, view, normal, hot, focus: focused });
            }
            if buttons.len() != actions(calm).len() {
                for b in buttons { b.ctrl.destroy(); }
                return;
            }
            self.pane_buttons.bar = Some(Bar { tab, calm, dark, buttons, focused: None });
        }
        let Some(bar) = self.pane_buttons.bar.as_mut() else { return };
        let focus_changed = rebuild || bar.focused != focus;
        for (i, b) in bar.buttons.iter_mut().enumerate() {
            let selected = focus == Some(i);
            let bounds = Rect { x: at.x + i as i32 * W, y: at.y, width: W, height: H };
            let old = b.ctrl.bounds();
            if (old.x, old.y, old.width, old.height) != (bounds.x, bounds.y, W, H) {
                b.ctrl.set_bounds(Some(&bounds));
            }
            if b.ctrl.is_visible() == 0 { b.ctrl.set_visible(1); }
            if focus_changed {
                let image = if selected { &mut b.focus } else { &mut b.normal };
                b.view.set_image(ButtonState::NORMAL, image.as_mut());
                let hover = if selected { &mut b.focus } else { &mut b.hot };
                b.view.set_image(ButtonState::HOVERED, hover.as_mut());
            }
        }
        bar.focused = focus;
    }

    pub(super) fn pane_accelerator(&mut self, win: u32, key: i32) {
        if self.cur_win != win || self.pane_buttons.owner != Some(win) { return; }
        let targets = self.pane_targets();
        if targets.is_empty() { self.pane_release(); return; }
        let calm = self.settings.look == "calm";
        let tabs: Vec<_> = targets.iter().map(|(tab, _, _)| *tab).collect();
        let current = self.pane_buttons.keyboard;
        match key {
            acc::PANE_ESCAPE => {
                self.pane_end_keyboard();
                self.pane_drop_bar();
                if let Some((tab, _)) = current.filter(|(tab, _)| tabs.contains(tab)) {
                    self.session.activate(tab);
                    self.show_active();
                }
                self.focus_back(false);
                return;
            }
            acc::PANE_PRESS => {
                if let Some((tab, i)) = current {
                    if let Some(&a) = actions(calm).get(clamp_index(calm, i)) { self.pane_action(win, tab, a); }
                }
                return;
            }
            _ => {}
        }
        let target = match key {
            acc::PANE_FOCUS => {
                let tab = self.session.active_tab().filter(|t| tabs.contains(t)).unwrap_or(tabs[0]);
                Some((tab, 0))
            }
            acc::PANE_NEXT | acc::PANE_PREV => current.and_then(|cur| next_key(&tabs, calm, cur, key == acc::PANE_PREV)),
            _ => None,
        };
        if let Some((tab, i)) = target {
            if let Some((_, _, at)) = targets.iter().find(|(t, _, _)| *t == tab) {
                if key == acc::PANE_FOCUS {
                    self.pane_end_keyboard();
                    self.pane_buttons.key_host = self.session.active_tab();
                    self.focus_back(false);
                }
                let i = clamp_index(calm, i);
                self.pane_buttons.keyboard = Some((tab, i));
                self.pane_show(tab, at.clone(), Some(i));
            }
        }
    }

    fn pane_action(&mut self, win: u32, tab: TabId, action: Action) {
        if self.temp_ctx || self.cur_win != win || !self.pane_controls_allowed() { return; }
        let visible = self.visible_tabs();
        if visible.len() < 2 || !visible.contains(&tab) || !actions(self.settings.look == "calm").contains(&action) { return; }
        self.pane_end_keyboard();
        self.pane_drop_bar();
        match action {
            Action::Return => {
                self.session.activate(tab);
                self.handle(Command::Unsplit);
            }
            Action::Close => {
                if let Some(next) = selection_after_close(&visible, self.session.active_tab(), tab) {
                    self.session.activate(next);
                }
                self.handle(Command::SplitRemove { tab });
            }
            Action::Swap => {
                self.session.activate(tab);
                self.handle(Command::SplitMove { tab, by: 1 });
            }
        }
        self.focus_back(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buttons_fit_inside_each_pane_and_outside_corners() {
        let p = Rect { x: 83, y: 43, width: 210, height: 180 };
        let calm = bar_rect(&p, true).unwrap();
        assert_eq!((calm.x, calm.y, calm.width, calm.height), (175, 49, 102, 30));
        let frost = bar_rect(&p, false).unwrap();
        assert_eq!(frost.width, 34);
        assert!(hover_at(&p, &Point { x: 90, y: 44 }, true));
        assert!(!hover_at(&p, &Point { x: 90, y: 120 }, true));
        assert!(!hover_at(&p, &Point { x: 293, y: 44 }, true));
        assert!(bar_rect(&Rect { width: 100, ..p }, true).is_none());
    }
    #[test]
    fn close_selects_next_only_for_active_page() {
        let tabs = [11, 12, 13, 14];
        assert_eq!(selection_after_close(&tabs, Some(12), 12), Some(13));
        assert_eq!(selection_after_close(&tabs, Some(14), 14), Some(11));
        assert_eq!(selection_after_close(&tabs, Some(11), 13), Some(11));
    }
    #[test]
    fn pane_key_route_and_one_press_only() {
        use cef::sys::cef_event_flags_t as F;
        assert_eq!(key_command(9, 0, false), Some(acc::PANE_NEXT));
        assert_eq!(key_command(9, F::EVENTFLAG_SHIFT_DOWN.0 as u32, false), Some(acc::PANE_PREV));
        assert_eq!(key_command(9, F::EVENTFLAG_CONTROL_DOWN.0 as u32, false), None);
        assert_eq!(key_command(9, F::EVENTFLAG_ALT_DOWN.0 as u32, true), None);
        assert_eq!(key_command(13, 0, false), Some(acc::PANE_PRESS));
        assert_eq!(key_command(32, 0, false), Some(acc::PANE_PRESS));
        assert_eq!(key_command(27, 0, false), Some(acc::PANE_ESCAPE));
        let mut gate = PaneKeyGate::default();
        let mut e = KeyEvent { type_: KeyEventType::RAWKEYDOWN, windows_key_code: 13, ..Default::default() };
        assert_eq!(gate.route(&e, true), (true, Some(acc::PANE_PRESS)));
        e.type_ = KeyEventType::KEYDOWN;
        assert_eq!(gate.route(&e, true), (true, None));
        e.type_ = KeyEventType::CHAR;
        assert_eq!(gate.route(&e, false), (true, None));
        e.type_ = KeyEventType::RAWKEYDOWN;
        e.modifiers = F::EVENTFLAG_IS_REPEAT.0 as u32;
        assert_eq!(gate.route(&e, false), (true, None));
        e.type_ = KeyEventType::KEYUP;
        assert_eq!(gate.route(&e, false), (true, None));
        e.type_ = KeyEventType::RAWKEYDOWN;
        e.modifiers = 0;
        assert_eq!(gate.route(&e, false), (false, None));
        assert_eq!(gate.route(&e, true), (true, Some(acc::PANE_PRESS)));
    }

    #[test]
    fn theme_change_clamps_focused_index_and_keeps_navigation() {
        assert_eq!(clamp_index(true, 2), 2);
        for i in [0, 1, 2, 99] { assert_eq!(clamp_index(false, i), 0); }
        assert_eq!(next_key(&[11, 12], false, (11, 2), false), Some((12, 0)));
        assert_eq!(next_key(&[11, 12], false, (11, 2), true), Some((12, 0)));
    }

    #[test]
    fn tab_cycles_actions_and_pages_frost_only_return() {
        let tabs = [1, 2, 3, 4];
        assert_eq!(actions(false), &[Action::Return]);
        assert_eq!(next_key(&tabs, true, (1, 0), false), Some((1, 1)));
        assert_eq!(next_key(&tabs, true, (1, 2), false), Some((2, 0)));
        assert_eq!(next_key(&tabs, true, (1, 0), true), Some((4, 2)));
        assert_eq!(next_key(&tabs, false, (1, 0), false), Some((2, 0)));
    }
}
