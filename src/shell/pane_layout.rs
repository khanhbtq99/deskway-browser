//! Một bên duy nhất (BoxLayout của CEF) xếp khung trang.
//! Panel ngang gốc có thêm hai Panel con dọc cố định. Trang đơn/chia cột nằm trực tiếp
//! ở gốc; chia hàng nằm trong cột trái, chia lưới dùng hai cột. Không đổi LayoutManager
//! hoặc thêm/gỡ View trong callback on_layout_changed.
use super::*;

wrap_panel_delegate! {
    struct PaneColumnDelegate {}
    impl ViewDelegate {
        // Không lấy tổng kích thước / preferred size của các trang bên trong làm flex
        // theo chiều ngang: hai cột lưới phải rộng bằng nhau dù một cột chỉ có một trang.
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: 1, height: 1 }
        }
    }
    impl PanelDelegate {}
}

#[derive(Clone)]
struct Column {
    panel: Panel,
    layout: BoxLayout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Parent {
    Root,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Assignment {
    tab: TabId,
    parent: Parent,
    flex: i32,
}

/// Trạng thái riêng mỗi cửa sổ. Hai Panel nhẹ, không tạo BrowserView hay tiến trình mới.
pub(super) struct NativePanes {
    columns: [Column; 2],
    plan: Vec<Assignment>,
    pending: bool,
}

impl NativePanes {
    pub(super) fn new(content: &Panel, root: &BoxLayout) -> Option<Self> {
        let create_column = || -> Option<Column> {
            let panel = panel_create(Some(&mut PaneColumnDelegate::new()))?;
            panel.set_visible(0);
            let layout = panel.set_to_box_layout(Some(&content_box(false)))?;
            Some(Column { panel, layout })
        };
        let columns = [create_column()?, create_column()?];
        for c in &columns {
            let mut v = View::from(&c.panel);
            c.panel.set_background_color(content.background_color());
            content.add_child_view(Some(&mut v));
            root.set_flex_for_view(Some(&mut v), 1);
        }
        Some(Self { columns, plan: Vec::new(), pending: false })
    }
}

fn parent_of(n: usize, mode: u8, index: usize) -> Parent {
    if n > 1 && mode == 1 {
        Parent::Left
    } else if n >= 3 && mode == 2 {
        // Lưới 3: một trang cao hết bên trái, hai bên phải. Lưới 4: thứ tự theo hàng.
        let left = if n == 3 { index == 0 } else { index % 2 == 0 };
        if left { Parent::Left } else { Parent::Right }
    } else {
        Parent::Root
    }
}

/// BoxLayout cho mỗi tab size ưu tiên 1px, rồi phân vùng còn lại theo flex.
/// Hai tab bằng nhau luôn có cùng flex; kéo vách thì giữ đúng tỉ lệ trong phần còn lại,
/// chặn MIN_PANE kể cả sau đổi kích thước. Ở cỡ quá nhỏ, cho chia đều như trước.
fn pair_weights(free: i32, ratio: f32) -> [i32; 2] {
    if free <= 2 || !ratio.is_finite() || ratio == 0.5 { return [1, 1]; }
    let lo = MIN_PANE.min(free / 2);
    let first = ((free as f32 * ratio).round() as i32).clamp(lo, free - lo);
    let second = free - first;
    if first == second { [1, 1] } else { [(first - 1).max(1), (second - 1).max(1)] }
}

fn same_view(a: &View, b: &View) -> bool {
    let mut b = b.clone();
    a.is_same(Some(&mut b)) != 0
}

/// Chỉ đổi cha/thứ tự khi thật sự cần. Chuyển focus giữa các ô đang chia không được
/// tháo tab, thay flex hay đổi HWND. Tab ẩn vẫn ở Panel cũ, BoxLayout bỏ qua View ẩn.
fn arrange_group(panel: &Panel, layout: &BoxLayout, target: &[(BrowserView, i32)], flex_changed: bool) -> Option<BrowserView> {
    let parent = View::from(panel);
    let mut focus = None;
    let mut weights_changed = false;
    for (browser, weight) in target {
        let mut v = View::from(browser);
        let moved = !v.parent_view().is_some_and(|p| same_view(&p, &parent));
        if moved {
            if v.has_focus() != 0 { focus = Some(browser.clone()); }
            unparent(browser);
            panel.add_child_view(Some(&mut v));
        }
        if moved || flex_changed {
            layout.set_flex_for_view(Some(&mut v), *weight);
            weights_changed = true;
        }
        if v.is_visible() == 0 { v.set_visible(1); }
    }
    if weights_changed {
        // CEF chỉ gán kBoxLayoutFlexKey; Chromium không tự vô hiệu hoá bộ nhớ đệm
        // ProposedLayout khi khoá flex đổi. Cùng kích thước cha, layout() vẫn có thể
        // dùng lại tỉ lệ cũ nếu không báo Panel này cần xếp lại. Chỉ làm một lần khi
        // thực sự đổi plan/cha, tuyệt đối không vô hiệu hoá trong callback layout.
        panel.invalidate_layout();
    }
    // Chỉ cần thứ tự tương đối của các trang hiện; tab ẩn/cột ẩn không ảnh hưởng.
    let want: Vec<View> = target.iter().map(|(b, _)| View::from(b)).collect();
    let order: Vec<usize> = (0..panel.child_view_count())
        .filter_map(|i| panel.child_view_at(i as i32))
        .filter_map(|v| want.iter().position(|w| same_view(&v, w)))
        .collect();
    if order.iter().copied().ne(0..want.len()) {
        for mut v in want { panel.reorder_child_view(Some(&mut v), -1); }
    }
    focus
}

impl Shell {
    pub(super) fn invalidate_native_panes(&mut self, tab: TabId) {
        if let Some(state) = &mut self.native_panes {
            state.plan.retain(|a| a.tab != tab);
        }
    }

    pub(super) fn native_pane_color(&self, rgb: u32) {
        if let Some(state) = &self.native_panes {
            for c in &state.columns {
                if c.panel.background_color() != rgb { c.panel.set_background_color(rgb); }
            }
        }
    }

    fn native_pane_plan(&self, visible: &[TabId]) -> Vec<Assignment> {
        let Some(ct) = self.content.as_ref() else { return vec![] };
        let b = ct.bounds();
        let n = visible.len();
        let free = if self.split_mode == 1 {
            b.height - top_inset() - 2 * CARD_GAP
        } else {
            b.width - self.panel_reserve() - 2 * CARD_GAP
        };
        let pair = if n == 2 { pair_weights(free, self.ratio_of(visible)) } else { [1, 1] };
        visible.iter().enumerate().filter_map(|(i, t)| {
            // Một hồ sơ có thể chưa khởi tạo xong BrowserView. Khi wake tạo được, plan sẽ đổi.
            if !self.live.contains_key(t) || self.view_win.get(t).copied() != Some(self.cur_win) || self.detached.contains_key(t) {
                return None;
            }
            Some(Assignment { tab: *t, parent: parent_of(n, self.split_mode, i), flex: if n == 2 { pair[i] } else { 1 } })
        }).collect()
    }

    /// Chỉ gọi ở layout_split, bên ngoài callback layout. Không thay LayoutManager.
    pub(super) fn sync_native_panes(&mut self, visible: &[TabId]) {
        let (Some(root), Some(root_layout)) = (self.content.clone(), self.content_layout.clone()) else { return };
        let plan = self.native_pane_plan(visible);
        let Some(state) = self.native_panes.as_mut() else { return };
        let flex_changed = state.plan != plan;
        state.plan = plan.clone();
        let columns = state.columns.clone();
        let mut focus = None;
        for parent in [Parent::Root, Parent::Left, Parent::Right] {
            let (panel, layout) = match parent {
                Parent::Root => (&root, &root_layout),
                Parent::Left => (&columns[0].panel, &columns[0].layout),
                Parent::Right => (&columns[1].panel, &columns[1].layout),
            };
            let target: Vec<(BrowserView, i32)> = plan.iter().filter(|a| a.parent == parent)
                .filter_map(|a| self.live.get(&a.tab).map(|v| (v.clone(), a.flex))).collect();
            if let Some(v) = arrange_group(panel, layout, &target, flex_changed) { focus = Some(v); }
            if parent != Parent::Root {
                let on = (!target.is_empty()) as i32;
                if panel.is_visible() != on { panel.set_visible(on); }
            }
        }
        // Không lấy bàn phím từ cửa sổ đang dùng khi cập nhật cửa sổ nền.
        if !self.temp_ctx { if let Some(v) = focus { v.request_focus(); } }
    }

    /// Có cỡ cửa sổ mới (hoặc bỏ tab khỏi nhóm chia): chỉ hẹn một lần cập nhật flex/
    /// cây View SAU callback layout. Với cùng bộ tham số, không chạy thêm lượt nào.
    pub(super) fn schedule_native_panes(&mut self, visible: &[TabId]) {
        let plan = self.native_pane_plan(visible);
        let Some(state) = self.native_panes.as_mut() else { return };
        if state.pending || state.plan == plan { return; }
        state.pending = true;
        let win = self.cur_win;
        post_ui(move || defer(move |sh| sh.with_win(win, |sh| {
            let Some(state) = sh.native_panes.as_mut() else { return };
            state.pending = false;
            let visible = sh.visible_tabs();
            if sh.native_panes.as_ref().is_some_and(|state| state.plan != sh.native_pane_plan(&visible)) {
                sh.layout_split(&visible);
            }
        })));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn columns_rows_and_grid_keep_order() {
        assert_eq!(parent_of(1, 1, 0), Parent::Root);
        assert_eq!((0..4).map(|i| parent_of(4, 0, i)).collect::<Vec<_>>(), vec![Parent::Root; 4]);
        assert_eq!((0..4).map(|i| parent_of(4, 1, i)).collect::<Vec<_>>(), vec![Parent::Left; 4]);
        assert_eq!((0..3).map(|i| parent_of(3, 2, i)).collect::<Vec<_>>(), vec![Parent::Left, Parent::Right, Parent::Right]);
        assert_eq!((0..4).map(|i| parent_of(4, 2, i)).collect::<Vec<_>>(), vec![Parent::Left, Parent::Right, Parent::Left, Parent::Right]);
    }

    #[test]
    fn flex_keeps_ratio_and_minimum_after_resize() {
        assert_eq!(pair_weights(744, 0.5), [1, 1]);
        assert_eq!(pair_weights(744, 0.4), [297, 445]);
        assert_eq!(pair_weights(744, 0.6), [445, 297]);
        assert_eq!(pair_weights(744, 0.02), [239, 503]);
        assert_eq!(pair_weights(600, 0.02), [239, 359]);
        assert_eq!(pair_weights(400, 0.02), [1, 1]);
        assert_eq!(pair_weights(1, 0.02), [1, 1]);
    }
}
