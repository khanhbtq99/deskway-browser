//! Lệnh giữa thanh bên (HTML) và vỏ Rust.
//! Thanh bên gửi `deskway.send(JSON)`; vỏ trả lời bằng `window.__dw.update(trạng thái)`.

use crate::model::{IslandId, Item, Session, SpaceId, TabId, Target};
use crate::settings::Settings;
use serde::Deserialize;
use serde_json::{json, Value};

/// Lệnh riêng của trang quản lý mật khẩu. Debug không chứa thông tin tài khoản hay mật khẩu.
#[derive(Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum PasswordAction {
    List,
    Add { website: String, user: String, password: String },
    Reveal { host: String, user: String },
    Copy { host: String, user: String },
    Edit { host: String, user: String, password: String },
    Remove { host: String, user: String },
    Import { csv: String },
    Cancel,
    Finish,
}
impl std::fmt::Debug for PasswordAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PasswordAction([redacted])")
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    Ready,
    /// Tìm tab: chỉ xin tên, địa chỉ và trạng thái ngủ; không tải trang.
    TabSearch { request: u32 },
    /// Chọn kết quả, hoặc tab trống để trả bàn phím về trang khi huỷ.
    TabSearchPick { #[serde(default)] tab: Option<TabId> },
    /// Luồng tin worker nội bộ, không được chấp nhận từ nội dung trang.
    TranslateConsent { token: String, allow: bool },
    TranslateChunk { token: String, asset: usize, offset: usize },
    TranslateWorkerReady { token: String },
    TranslateResult { token: String, batch: u32, texts: Vec<String> },
    TranslateError { token: String, #[serde(default)] asset: Option<usize> },
    TranslateClear,
    Activate { tab: TabId },
    Close { tab: TabId },
    New { #[serde(default)] url: Option<String>, #[serde(default)] background: bool, #[serde(default)] island: Option<IslandId> },
    /// Chữ gõ ở thanh lệnh: mở ở tab hiện tại hoặc tab mới.
    Go { text: String, #[serde(default)] new_tab: bool },
    Back,
    Forward,
    Reload,
    Stop,
    Pin { tab: TabId, on: bool },
    /// Đưa tab ghim vào Essentials dùng chung mọi không gian (on) hoặc trả về không gian đang xem.
    Share { tab: TabId, on: bool },
    /// Mở bảng Chia sẻ của Windows cho trang của tab.
    SharePage { tab: TabId },
    /// Tab ghim: quay về trang đã ghim (reset) hoặc lấy trang đang xem làm trang ghim.
    PinUrl { tab: TabId, reset: bool },
    Move { tab: TabId, space: SpaceId, target: Target },
    Group { tabs: Vec<TabId>, #[serde(default)] name: String },
    Ungroup { island: IslandId },
    RenameIsland { island: IslandId, name: String },
    ColorIsland { island: IslandId, color: String },
    Collapse { island: IslandId, collapsed: bool },
    CloseIsland { island: IslandId },
    Split { tab: TabId },
    Unsplit,
    /// Chuyển mọi tab của không gian `from` sang không gian `to`.
    MoveAll { from: SpaceId, to: SpaceId },
    /// Thư mục sống: tạo đảo mới theo nguồn tin RSS/Atom.
    FeedNew { url: String },
    /// Cửa sổ mới (Ctrl+N), có thể với một không gian chọn sẵn.
    NewWindow { #[serde(default)] space: Option<SpaceId> },
    /// Đóng cửa sổ đang dùng (cửa sổ thêm: tab và không gian vẫn còn).
    CloseWindow { #[serde(default)] win: Option<u32> },
    /// Đưa cửa sổ `win` lên (bài thử tự động; người dùng thì bấm vào cửa sổ).
    FocusWindow { win: u32 },
    /// Lồng đảo vào đảo khác (một tầng) hoặc tách ra (`parent` trống); tạo đảo con mới có một tab.
    IslandParent { island: IslandId, #[serde(default)] parent: Option<IslandId> },
    IslandChild { island: IslandId },
    /// Xin ảnh nhỏ của tab ghim để xem trước.
    Thumb { tab: TabId },
    /// Cho đảo theo dõi nguồn tin (`url` rỗng là thôi theo dõi).
    FeedSet { island: IslandId, url: String },
    /// Tách tab ra cửa sổ riêng, hoặc đưa về cửa sổ chính.
    Detach { tab: TabId },
    Reattach { tab: TabId },
    /// Trang cài đặt đang chờ bấm tổ hợp phím mới: tạm gỡ phím tắt của cửa sổ.
    KeysCapture { on: bool },
    /// Kiểu chia: 0 cột, 1 hàng, 2 lưới (chưa chia thì chia luôn).
    SplitMode { mode: u8 },
    /// Bỏ một tab khỏi nhóm chia màn hình.
    SplitRemove { tab: TabId },
    /// Dời một trang trong màn hình chia sang trước (-1) hoặc sau (1).
    SplitMove { tab: TabId, by: i32 },
    /// Kéo vách giữa hai trang đang chia tới vị trí con trỏ (toạ độ màn hình).
    SplitRatio {
        x: i32,
        y: i32,
        #[serde(default)]
        done: bool,
    },
    /// Bấm đúp vào vách: hai trang bằng nhau.
    SplitEven,
    /// Giữ thanh bên đầy đủ trong lần chia này (đang tự thu vì trang hẹp).
    SplitKeepSidebar,
    /// Kéo tab `a` thả lên trang chia `b`: đổi chỗ, hoặc thay `b` nếu `a` chưa ở màn hình chia.
    SplitSwap { a: TabId, b: TabId },
    /// Thanh bên bắt đầu và kết thúc kéo một tab (kéo vào trang để chia màn hình).
    TabDragStart { tab: TabId },
    TabDragEnd {
        tab: TabId,
        #[serde(default)]
        inside: bool,
    },
    Sleep { tab: TabId },
    KeepAwake { tab: TabId, on: bool },
    Duplicate { tab: TabId },
    Mute { tab: TabId, on: bool },
    Zap { tab: TabId },
    UpdateCheck,
    UpdateRestart,
    Unzap { host: String },
    /// Bảng thông tin trang: quên quyền đã nhớ của một origin, xoá cookie của trang.
    SitePermForget { origin: String },
    SiteClearCookies { tab: TabId, url: String, profile: String },
    /// Boost cho một trang; `boost` trống là bỏ.
    Boost { host: String, #[serde(default)] boost: Option<crate::settings::Boost> },
    ReopenClosed,
    SpaceSwitch { space: SpaceId },
    /// Khoá (on) hoặc bỏ khoá không gian bằng Windows Hello.
    SpaceLock { space: SpaceId, on: bool },
    SpaceAdd { name: String, icon: String, color: String },
    SpaceEdit { space: SpaceId, name: String, icon: String, color: String },
    SpaceRemove { space: SpaceId },
    /// Đổi nơi giữ đăng nhập của không gian: "" dùng chung, "own" hồ sơ riêng trên đĩa.
    SpaceProfile { space: SpaceId, own: bool },
    /// Không gian riêng tư mới (không lưu lịch sử, cookie mất khi đóng).
    SpacePrivate,
    SiteAdblock { on: bool },
    Settings { patch: Value },
    FeatureHintSeen { feature: String },
    Window { action: String },
    Suggest { q: String },
    DevTools,
    Extensions,
    /// Liệt kê tiện ích đã cài trong hồ sơ Deskway.
    ExtensionList,
    /// Mở trang popup của tiện ích (thay cho biểu tượng trên thanh công cụ).
    ExtensionPopup { id: String },
    /// Ghim hoặc bỏ ghim tiện ích trên thanh.
    ExtPin { id: String, on: bool },
    /// Mở trang của một tiện ích trong chrome://extensions (bật, tắt, quyền).
    ExtPage { id: String },
    WebStore,
    Zoom { dir: i32 },
    /// Tìm trình duyệt khác trên máy để nhập dữ liệu.
    ImportScan,
    /// Nhập từ một trình duyệt (theo id trả về từ ImportScan).
    Import { source: String },
    /// Nội dung file CSV mật khẩu do trình duyệt khác xuất ra.
    PasswordsImport { csv: String },
    /// Kéo mép thanh bên: đổi độ rộng ngay, chưa lưu (lưu bằng Settings khi thả chuột).
    SidebarResize { px: i32 },
    OpenSettings,
    /// Bảng AI và trang cài đặt AI (xem ai/glue.rs).
    Ai { op: String, #[serde(default)] data: Value },
    /// Như nút Clear của Zen: đóng các tab lẻ của không gian đang xem (giữ tab ghim và đảo tab).
    ClearSpace,
    /// Hoàn tác lần Dọn vừa rồi: các tab về đúng chỗ cũ.
    ClearUndo,
    /// Màu nền thanh bên (rgb(...) theo CSS), để khung quanh trang web cùng màu.
    ChromeColor { color: String },
    /// Đăng ký Deskway với Windows và mở trang chọn trình duyệt mặc định.
    DefaultBrowser,
    /// Trang Thư viện: dấu trang, lịch sử, xoá dữ liệu duyệt. section: "bookmarks" | "history" | "clear".
    OpenLibrary { #[serde(default)] section: String },
    LibraryQuery { kind: String, #[serde(default)] q: String },
    /// Thêm hoặc bỏ dấu trang của tab (không có tab thì tab đang xem).
    BookmarkToggle { #[serde(default)] tab: Option<TabId> },
    BookmarkRemove { url: String },
    HistoryRemove { url: String },
    /// Xoá dữ liệu duyệt. hours = 0 là mọi lúc (chỉ áp cho lịch sử; cookie và bộ nhớ đệm xoá hết).
    ClearData { #[serde(default)] hours: u64, #[serde(default)] history: bool, #[serde(default)] cookies: bool, #[serde(default)] cache: bool, #[serde(default)] site_data: bool },
    Print,
    /// Trang cài đặt vừa mở: gửi lại trạng thái.
    Refresh,
    CloseOthers { tab: TabId },
    CloseBelow { tab: TabId },
    ReloadTab { tab: TabId },
    SleepIsland { island: IslandId },
    /// Đặt tên riêng cho tab; rỗng là về tiêu đề trang.
    TabLabel { tab: TabId, label: String },
    /// Emoji thay biểu tượng tab (chuỗi rỗng là bỏ).
    TabIcon { tab: TabId, icon: String },
    /// Chụp phần trang đang thấy của tab đang mở.
    Screenshot,
    /// Bật hoặc tắt chế độ đọc ở tab đang mở.
    Reader,
    /// Trả lời thẻ "Lưu mật khẩu?".
    LoginSave { id: u64, save: bool, #[serde(default)] never: bool },
    /// Bấm nút chìa khoá trên thanh địa chỉ: hỏi lưu lại mật khẩu vừa bấm "Không".
    LoginReoffer { id: u64 },
    /// Trả lời thẻ "Dùng mật khẩu mạnh?".
    GenPassword { id: u64, use_it: bool },
    /// Người dùng bấm Điền (hay Không) trên thẻ điền mật khẩu đã lưu.
    LoginFill { id: u64, fill: bool },
    /// Cho mọi tab của một không gian ngủ (Unload Space của Zen); others: các không gian khác.
    SleepSpace { space: SpaceId, #[serde(default)] others: bool },
    /// Không gian kế tiếp / trước đó (Ctrl+Alt+→/←, vuốt ngang).
    SpaceStep { dir: i32 },
    PasswordsList,
    PasswordManager { request: String, action: PasswordAction },
    PasswordRemove { host: String, user: String },
    PasswordsClear,
    /// Trả lời hỏi quyền (camera, micro, thông báo...).
    Permission { id: u64, allow: bool, remember: bool },
    DownloadChooseDirectory,
    /// Liquid Glass: ảnh nền của người dùng, từng khúc base64 (trang Cài đặt đã thu nhỏ và nén lại).
    GlassPicture { seq: u32, total: u32, data: String },
    GlassPictureRemove,
    DownloadResetDirectory,
    DownloadOpen { id: u32 },
    DownloadShow { id: u32 },
    DownloadCancel { id: u32 },
    DownloadsClear,
    /// File tải về đang bị hỏi: giữ hoặc bỏ.
    DownloadKeep { id: u32, #[serde(default)] card: bool },
    DownloadDiscard { id: u32, #[serde(default)] card: bool },
    /// Tải lại danh sách trang lừa đảo ngay.
    SafetyUpdate,
    PeekClose,
    /// Mở địa chỉ bằng Glance (xem nhanh).
    Glance { url: String },
    PeekToTab,
    Find { text: String, #[serde(default = "yes")] forward: bool, #[serde(default)] next: bool },
    FindStop,
    /// Bật/tắt bảng web bên phải (Zalo, Messenger...).
    Panel { index: usize },
    PanelPin { index: usize, on: bool },
    PanelToTab { index: usize },
    PanelClose { index: usize },
    PanelAdd { name: String, url: String },
    PanelRemove { index: usize },
    /// Mở lại tab đã lưu trữ.
    Unarchive { url: String },
    /// Thanh bên xin mở rộng tạm khi đang ở chế độ thu gọn (gõ ở thanh lệnh).
    Peek { on: bool, #[serde(default)] center: bool },
    /// Chiều cao nội dung của thanh lệnh nổi, để khung vừa khít ô lệnh và gợi ý.
    BarHeight { px: i32 },
    /// Mặt bàn: thanh bên phủ cả cửa sổ để vẽ mọi tab của không gian thành các tờ.
    Desk { on: bool },
    /// Cửa sổ con của thanh bên (thanh trên trang, bảng nổi): hiện, ẩn, đặt chỗ.
    /// `rel`: "top" tính từ góc thanh trên, còn lại tính từ góc thanh bên. Thanh trên ("dw-top") do vỏ tự đặt.
    Pop {
        name: String,
        #[serde(default)]
        show: bool,
        #[serde(default)]
        rel: String,
        #[serde(default)]
        x: i32,
        #[serde(default)]
        y: i32,
        #[serde(default)]
        w: i32,
        #[serde(default)]
        h: i32,
        #[serde(default)]
        focus: bool,
        /// Bàn phím đang ở thanh bên (đang gõ ở đó) hay ở trang, để trả về sau khi hiện bảng nổi.
        #[serde(default)]
        kb: bool,
    },
    PopClose { name: String },
    /// Thanh bên xin mở cửa sổ con ngoài lúc người dùng bấm: vỏ chạy __dw.popGo() như một cú bấm.
    PopGesture,
    /// Chỗ trống trong thanh địa chỉ trên trang (x, rộng) để kéo cửa sổ.
    TopDrag { gaps: Vec<(i32, i32)> },
    /// Thoát Deskway: đóng mọi cửa sổ, ghi phiên và cookie, rồi thoát hẳn mọi tiến trình.
    Quit,
    /// Cửa sổ con vừa mở: trả bàn phím về thanh bên (đang gõ ở đó) hay về trang.
    PopFocusBack { #[serde(default)] sidebar: bool },
    /// Thanh lệnh thực sự mở/đóng sau khi ô nhập đã đặt đúng document.
    BarEditing { on: bool, #[serde(default)] focused: bool },
    /// Dữ liệu cho trang tab mới (ô ghim, tab gần đây, sáng tối), do thanh bên gửi khi đổi.
    NewtabData { data: String },
    /// Chỉ khi chạy thử: thanh bên ghi lại một giá trị (vị trí một nút...) để bài thử bấm chuột thật.
    TestNote { key: String, value: String },
    /// Cài đặt > Chẩn đoán: ghi tin chuột, bánh xe và trackpad trong 3 phút, dừng, mở thư mục có tệp.
    TraceInputStart,
    TraceInputStop,
    TraceInputReveal,
    /// Rê chuột lên một tab đang ngủ: dậy sẵn ở chế độ ẩn để bấm vào là có trang ngay.
    Prewake { tab: TabId },
    /// Quản lý không gian: xin dữ liệu mọi không gian (trả về qua __dw.overview).
    Overview,
    SpaceMove { space: SpaceId, index: usize },
    IslandMove { island: IslandId, space: SpaceId },
    /// Xoá không gian: `into` khác 0 thì dời các tab sang đó (thành một đảo mang tên không gian), không thì đóng
    /// các tab. Hoàn tác được bằng SpaceRestore.
    SpaceDelete { space: SpaceId, #[serde(default)] into: SpaceId },
    SpaceRestore,
}

fn yes() -> bool {
    true
}

impl Command {
    /// Lệnh quản lý kho mật khẩu không được gọi từ iframe, kể cả trang nội bộ.
    pub fn password_vault_requires_main_frame(&self) -> bool {
        matches!(self, Command::PasswordManager { .. } | Command::PasswordsImport { .. }
            | Command::PasswordsList | Command::PasswordRemove { .. } | Command::PasswordsClear)
    }
}

pub fn parse(text: &str) -> Option<Command> {
    serde_json::from_str(text).ok()
}

pub struct Extra<'a> {
    pub downloads: Value,
    pub prompts: Value,
    pub peek: Option<String>,
    pub panel: Option<usize>,
    pub split: Option<Vec<TabId>>,
    pub detached: Vec<TabId>,
    pub split_mode: u8,
    /// Thanh bên đang tự thu vì hai trang chia cột quá hẹp.
    pub split_fold: bool,
    /// Đang hiện đúng hai trang: có vách kéo được ở giữa.
    pub split_div: bool,
    pub settings: &'a Settings,
    pub maximized: bool,
    pub adblock_total: u64,
    pub site_host: String,
    pub site_allowed: bool,
    pub live_count: usize,
    pub cold_count: usize,
    pub update: Value,
    pub default_browser: Value,
    /// Mức phóng to (phần trăm) của trang đang mở trước mặt; None với trang nội bộ.
    pub zoom: Option<u32>,
}

fn tab_json(s: &Session, id: TabId) -> Value {
    match s.tabs.get(&id) {
        Some(t) => json!({
            "id": t.id, "url": t.url, "title": t.title, "favicon": t.favicon,
            "sleeping": t.sleeping, "loading": t.loading, "blocked": t.blocked,
            "keepAwake": t.keep_awake, "muted": t.muted, "audible": t.audible,
            "pinUrl": t.pin_url, "lastActive": t.last_active,
            "icon": t.icon, "label": t.label,
            "savedMb": if t.sleeping { t.slept_mb } else { 0 },
        }),
        None => Value::Null,
    }
}

/// Không gian riêng tư chỉ hiện trong kết quả tìm khi đang đứng trong chính nó (người đứng cạnh không thấy
/// tên tab riêng tư khi mình đang ở không gian thường).
fn search_hides_space(s: &Session, unlocked: &std::collections::HashSet<SpaceId>, sp: &crate::model::Space) -> bool {
    let here = sp.id == s.active_space;
    (sp.locked && !(here && unlocked.contains(&sp.id))) || (sp.profile == "private" && !here)
}

/// Không để kết quả tìm tab lộ nội dung không gian khoá hay không gian riêng tư khác. Không gian đang xem
/// chỉ được tìm khi nó thực sự đã mở khoá, như thanh bên hiện tại.
pub fn tab_search_allowed(s: &Session, unlocked: &std::collections::HashSet<SpaceId>, tab: TabId) -> bool {
    s.tabs.contains_key(&tab) && s.space_of(tab).and_then(|id| s.space(id)).is_some_and(|sp| {
        s.is_shared(tab) || !search_hides_space(s, unlocked, sp)
    })
}

/// Không dùng snapshot/overview vì biểu tượng, ảnh và RAM không cần cho tìm kiếm.
/// Dữ liệu chỉ tạo khi có yêu cầu; tab dùng chung xuất hiện đúng một lần.
pub fn tab_search(s: &Session, unlocked: &std::collections::HashSet<SpaceId>) -> Value {
    let row = |id: TabId, space: Option<&str>| {
        let t = s.tabs.get(&id)?;
        Some(json!({
            "id": id, "title": t.title, "label": t.label, "url": t.url,
            "sleeping": t.sleeping, "lastActive": t.last_active, "space": space,
        }))
    };
    let mut tabs: Vec<Value> = s.shared.iter().filter_map(|id| row(*id, None)).collect();
    for sp in &s.spaces {
        if search_hides_space(s, unlocked, sp) { continue; }
        tabs.extend(s.own_order(sp.id).into_iter().filter_map(|id| row(id, Some(&sp.name))));
    }
    json!({"tabs": tabs, "locked": s.spaces.iter().any(|sp| sp.locked && (sp.id != s.active_space || !unlocked.contains(&sp.id)))})
}

/// Mọi không gian cho màn quản lý không gian: tab (kèm MB đang giữ), đảo, tab ghim. Không gian khoá chỉ có tên.
pub fn overview(s: &Session, mb: &std::collections::HashMap<TabId, u32>, other_windows: &[SpaceId]) -> Value {
    let tab = |id: TabId| {
        let mut v = tab_json(s, id);
        if let Some(m) = mb.get(&id) {
            v["mb"] = json!(m);
        }
        v
    };
    let spaces: Vec<Value> = s
        .spaces
        .iter()
        .map(|sp| {
            let locked = sp.locked;
            let items: Vec<Value> = if locked {
                vec![]
            } else {
                sp.items
                    .iter()
                    .map(|it| match it {
                        Item::Tab { id } => json!({"kind": "tab", "tab": tab(*id)}),
                        Item::Island(i) => json!({"kind": "island", "id": i.id, "name": i.name, "color": i.color, "parent": i.parent, "tabs": i.tabs.iter().map(|t| tab(*t)).collect::<Vec<_>>()}),
                    })
                    .collect()
            };
            let count = sp.pinned.len() + sp.items.iter().map(|it| match it { Item::Tab { .. } => 1, Item::Island(i) => i.tabs.len() }).sum::<usize>();
            let ram: u32 = s.order(sp.id).iter().chain(sp.pinned.iter()).filter_map(|t| mb.get(t)).sum();
            json!({
                "id": sp.id, "name": sp.name, "icon": sp.icon, "color": sp.color, "profile": sp.profile, "locked": locked,
                "pinned": if locked { vec![] } else { sp.pinned.iter().map(|t| tab(*t)).collect::<Vec<_>>() },
                "items": items, "count": count, "mb": ram, "elsewhere": other_windows.contains(&sp.id),
            })
        })
        .collect();
    json!({"active": s.active_space, "spaces": spaces})
}

/// Ảnh chụp trạng thái để thanh bên vẽ lại.
pub fn snapshot(s: &Session, x: &Extra) -> Value {
    let space = s.current();
    let items: Vec<Value> = space
        .items
        .iter()
        .map(|it| match it {
            Item::Tab { id } => json!({"kind": "tab", "tab": tab_json(s, *id)}),
            Item::Island(i) => json!({
                "kind": "island", "id": i.id, "name": i.name, "color": i.color,
                "collapsed": i.collapsed, "feed": i.feed, "parent": i.parent,
                "tabs": i.tabs.iter().map(|t| tab_json(s, *t)).collect::<Vec<_>>(),
            }),
        })
        .collect();
    let active = s.active_tab();
    let at = active.and_then(|a| s.tabs.get(&a));
    json!({
        "spaces": s.spaces.iter().map(|sp| json!({"id": sp.id, "name": sp.name, "icon": sp.icon, "color": sp.color, "profile": sp.profile, "locked": sp.locked})).collect::<Vec<_>>(),
        "space": {"id": space.id, "name": space.name, "icon": space.icon, "color": space.color, "profile": space.profile,
                  "pinned": s.shared.iter().map(|t| { let mut v = tab_json(s, *t); v["shared"] = json!(true); v })
                      .chain(space.pinned.iter().map(|t| tab_json(s, *t))).collect::<Vec<_>>(),
                  "items": items},
        "active": active,
        "activeUrl": at.map(|t| if t.loading && !t.pending_url.is_empty() { t.pending_url.clone() } else { t.url.clone() }).unwrap_or_default(),
        "activeProfile": active.map(|t| s.profile_of(t)).unwrap_or_default(),
        "bookmarked": at.map(|t| s.is_bookmarked(&t.url)).unwrap_or(false),
        // Nút Lùi sáng cả khi Lùi sẽ đóng tab về tab mẹ, để nút và Alt+← làm cùng một việc.
        "canBack": active.map(|t| s.tabs.get(&t).is_some_and(|x| x.can_back) || back_closes_tab(s, t, x.settings.close_on_back)).unwrap_or(false),
        "canForward": at.map(|t| t.can_forward).unwrap_or(false),
        "loading": at.map(|t| t.loading).unwrap_or(false),
        "split": x.split,
        "splitMode": x.split_mode,
        "splitFold": x.split_fold,
        "splitDiv": x.split_div,
        "detached": x.detached,
        "settings": x.settings,
        "paneFocusKey": crate::keys::pane_focus_combo(&x.settings.keys),
        "shortcuts": crate::keys::SHORTCUTS.iter().map(|(name, label, _, def)| json!({
            "name": name, "label": label, "default": def,
            "combo": x.settings.keys.get(*name).cloned().unwrap_or_else(|| def.to_string()),
        })).collect::<Vec<_>>(),
        "maximized": x.maximized,
        "zoom": x.zoom,
        "adblock": {"total": x.adblock_total, "site": x.site_host, "siteAllowed": x.site_allowed,
                     "page": at.map(|t| t.blocked).unwrap_or(0)},
        "stats": {"tabs": s.tabs.len(), "awake": x.live_count, "cold": x.cold_count},
        "update": x.update.clone(),
        "defaultBrowser": x.default_browser.clone(),
        "canReopen": !s.closed.is_empty(),
        "downloads": x.downloads,
        "systemDownloadDir": crate::handlers::system_download_dir().map(|p| p.to_string_lossy().into_owned()),
        "downloadDirUnavailable": crate::handlers::download_dir_unavailable(x.settings),
        "prompts": x.prompts,
        "peek": x.peek,
        "panel": x.panel,
        "archived": s.archived.len(),
        "danger": x.settings.safe_browsing && at.map(|t| crate::safety::verdict(&t.url).is_some()).unwrap_or(false),
        "safety": crate::safety::status(),
    })
}

/// "rgb(15, 15, 17)" hoặc "rgba(...)" thành màu ARGB cho CEF.
pub fn css_rgb(c: &str) -> Option<u32> {
    let inner = c.trim().strip_prefix("rgba(").or_else(|| c.trim().strip_prefix("rgb("))?.strip_suffix(')')?;
    let v: Vec<u32> = inner.split(',').take(3).filter_map(|x| x.trim().parse::<f32>().ok()).map(|x| x.clamp(0.0, 255.0) as u32).collect();
    if v.len() != 3 {
        return None;
    }
    Some(0xFF00_0000 | (v[0] << 16) | (v[1] << 8) | v[2])
}

/// Dữ liệu cho trang Thư viện. Lịch sử: mới nhất trước, tối đa 500 mục; dấu trang: theo thư mục.
pub fn library(s: &Session, kind: &str, q: &str) -> Value {
    let q = q.trim().to_lowercase();
    let hit = |title: &str, url: &str| q.is_empty() || title.to_lowercase().contains(&q) || url.to_lowercase().contains(&q);
    match kind {
        "history" => {
            let mut v: Vec<&crate::model::HistoryEntry> = s.history.iter().filter(|h| hit(&h.title, &h.url)).collect();
            v.sort_by_key(|h| std::cmp::Reverse(h.last));
            let total = v.len();
            json!({"kind": "history", "q": q, "total": total,
                   "items": v.iter().take(500).map(|h| json!({"url": h.url, "title": h.title, "last": h.last, "visits": h.visits})).collect::<Vec<_>>()})
        }
        _ => {
            let v: Vec<Value> = s.bookmarks.iter().filter(|b| hit(&b.title, &b.url))
                .map(|b| json!({"url": b.url, "title": b.title, "folder": b.folder})).collect();
            json!({"kind": "bookmarks", "q": q, "total": v.len(), "items": v})
        }
    }
}

/// Lùi trên tab này có đóng tab và quay về tab đã mở nó không (như Zen): tab mở từ liên kết, hết trang trước,
/// tab mẹ còn đó và cài đặt đang bật.
pub fn back_closes_tab(s: &Session, tab: TabId, enabled: bool) -> bool {
    enabled && s.tabs.get(&tab).is_some_and(|t| !t.can_back && t.opener.is_some_and(|op| op != tab && s.tabs.contains_key(&op)))
}

/// Gợi ý cho thanh lệnh: tab đang mở trước, rồi lịch sử. Tab của không gian riêng tư khác hay không gian
/// đang khoá không được hiện (cùng luật với tìm tab), kể cả gián tiếp qua việc ẩn một mục lịch sử trùng địa chỉ.
pub fn suggest(s: &Session, unlocked: &std::collections::HashSet<SpaceId>, q: &str) -> Value {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return json!([]);
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    let hit = |text: &str| {
        let t = text.to_lowercase();
        words.iter().all(|w| t.contains(w))
    };
    let mut out = vec![];
    let visible: Vec<_> = s.tabs.values().filter(|t| tab_search_allowed(s, unlocked, t.id)).collect();
    let mut tabs: Vec<_> = visible.iter().copied().filter(|t| hit(&format!("{} {}", t.title, t.url))).collect();
    tabs.sort_by_key(|t| std::cmp::Reverse(t.last_active));
    for t in tabs.into_iter().take(4) {
        out.push(json!({"type": "tab", "tab": t.id, "title": t.title, "url": t.url, "favicon": t.favicon}));
    }
    let mut hist: Vec<_> = s
        .history
        .iter()
        .filter(|h| hit(&format!("{} {}", h.title, h.url)) && !visible.iter().any(|t| t.url == h.url))
        .collect();
    hist.sort_by_key(|h| std::cmp::Reverse((h.visits, h.last)));
    for h in hist.into_iter().take(6) {
        out.push(json!({"type": "history", "title": h.title, "url": h.url}));
    }
    let mut bms: Vec<_> = s
        .bookmarks
        .iter()
        .filter(|b| hit(&format!("{} {} {}", b.title, b.url, b.folder)) && !out.iter().any(|o| o["url"] == b.url.as_str()))
        .collect();
    bms.truncate(4);
    // Dấu trang đứng trước lịch sử, sau tab đang mở.
    let tabs_n = out.iter().filter(|o| o["type"] == "tab").count();
    for (k, b) in bms.into_iter().enumerate() {
        out.insert(tabs_n + k, json!({"type": "bookmark", "title": b.title, "url": b.url}));
    }
    let tabs_n2 = out.len();
    for a in s.archived.iter().filter(|a| hit(&format!("{} {}", a.title, a.url))).take(3) {
        if !out.iter().any(|o| o["url"] == a.url.as_str()) {
            out.insert(tabs_n2.min(out.len()), json!({"type": "archived", "title": a.title, "url": a.url}));
        }
    }
    out.truncate(10);
    Value::Array(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_colors() {
        assert_eq!(css_rgb("rgb(15, 15, 17)"), Some(0xFF0F0F11));
        assert_eq!(css_rgb("rgba(244, 244, 245, 1)"), Some(0xFFF4F4F5));
        assert_eq!(css_rgb("red"), None);
    }

    #[test]
    fn legacy_password_commands_parse() {
        assert_eq!(parse(r#"{"cmd":"passwords_list"}"#), Some(Command::PasswordsList));
        assert_eq!(parse(r#"{"cmd":"password_remove","host":"example.test","user":"fixture-user"}"#),
            Some(Command::PasswordRemove { host: "example.test".into(), user: "fixture-user".into() }));
        assert_eq!(parse(r#"{"cmd":"passwords_clear"}"#), Some(Command::PasswordsClear));
        assert!(parse(r#"{"cmd":"password_remove","host":"example.test"}"#).is_none());
        for text in [r#"{"cmd":"passwords_list"}"#, r#"{"cmd":"password_remove","host":"example.test","user":"fixture-user"}"#,
            r#"{"cmd":"passwords_clear"}"#, r#"{"cmd":"passwords_import","csv":"fixture"}"#,
            r#"{"cmd":"password_manager","request":"00000000000000000000000000000000","action":{"op":"list"}}"#] {
            assert!(parse(text).unwrap().password_vault_requires_main_frame());
        }
        assert!(!parse(r#"{"cmd":"refresh"}"#).unwrap().password_vault_requires_main_frame());
    }

    #[test]
    fn password_command_debug_does_not_disclose() {
        let cmd = parse(r#"{"cmd":"password_manager","request":"00000000000000000000000000000000","action":{"op":"edit","host":"example.test","user":"fixture-user","password":"fixture-secret"}}"#).unwrap();
        assert!(matches!(&cmd, Command::PasswordManager { action: PasswordAction::Edit { .. }, .. }));
        let debug = format!("{cmd:?}");
        assert!(!debug.contains("fixture-secret") && !debug.contains("fixture-user"));
        assert!(matches!(parse(r#"{"cmd":"password_manager","request":"00000000000000000000000000000000","action":{"op":"finish"}}"#), Some(Command::PasswordManager { action: PasswordAction::Finish, .. })));
    }

    #[test]
    fn parse_commands() {
        assert_eq!(parse(r#"{"cmd":"activate","tab":3}"#), Some(Command::Activate { tab: 3 }));
        assert_eq!(
            parse(r#"{"cmd":"space_profile","space":2,"own":true}"#),
            Some(Command::SpaceProfile { space: 2, own: true })
        );
        assert_eq!(parse(r#"{"cmd":"space_private"}"#), Some(Command::SpacePrivate));
        assert_eq!(parse(r#"{"cmd":"tab_label","tab":4,"label":"Thư"}"#), Some(Command::TabLabel { tab: 4, label: "Thư".into() }));
        assert_eq!(
            parse(r#"{"cmd":"move","tab":3,"space":1,"target":{"to":"island","island":9,"index":0}}"#),
            Some(Command::Move { tab: 3, space: 1, target: Target::Island { island: 9, index: 0 } })
        );
        assert_eq!(parse(r#"{"cmd":"new"}"#), Some(Command::New { url: None, background: false, island: None }));
        assert_eq!(parse(r#"{"cmd":"login_reoffer","id":7}"#), Some(Command::LoginReoffer { id: 7 }));
        assert_eq!(parse(r#"{"cmd":"rm -rf"}"#), None);
    }

    #[test]
    fn tab_search_shows_private_tabs_only_inside_that_private_space() {
        let mut s = Session::new();
        let normal = s.active_space;
        s.open_tab("https://normal.test", None, true);
        let private = s.add_space("Riêng tư", "eye", "gray");
        s.space_mut(private).unwrap().profile = "private".into();
        s.active_space = private;
        let secret = s.open_tab("https://secret.test", None, true);
        let unlocked = std::collections::HashSet::new();
        s.active_space = normal;
        let r = tab_search(&s, &unlocked);
        assert!(!r["tabs"].as_array().unwrap().iter().any(|t| t["id"] == secret));
        assert!(!tab_search_allowed(&s, &unlocked, secret));
        s.active_space = private;
        let r = tab_search(&s, &unlocked);
        assert!(r["tabs"].as_array().unwrap().iter().any(|t| t["id"] == secret));
        assert!(tab_search_allowed(&s, &unlocked, secret));
    }

    #[test]
    fn tab_search_includes_sleeping_pinned_grouped_shared_and_other_spaces() {
        let mut s = Session::new();
        let first = s.active_space;
        let shared = s.open_tab("https://shared.test", None, true);
        s.share(shared, true);
        let a = s.open_tab("https://group.test/a", None, true);
        let b = s.open_tab("https://group.test/b", None, true);
        s.group(&[a, b], "Group").unwrap();
        let other = s.add_space("Work", "work", "blue");
        s.active_space = other;
        let pinned = s.open_tab("https://work.test/nap", None, true);
        s.pin(pinned, true);
        s.tabs.get_mut(&pinned).unwrap().label = "Important".into();
        s.tabs.get_mut(&pinned).unwrap().sleeping = true;
        let locked = s.add_space("Locked", "home", "blue");
        s.active_space = locked;
        let hidden = s.open_tab("https://hidden.test", None, true);
        s.space_mut(locked).unwrap().locked = true;
        s.active_space = first;
        let unlocked = std::collections::HashSet::new();
        let before = serde_json::to_value(&s).unwrap();
        let result = tab_search(&s, &unlocked);
        let tabs = result["tabs"].as_array().unwrap();
        assert_eq!(tabs.iter().filter(|t| t["id"] == shared).count(), 1);
        for id in [a, b, pinned] {
            assert!(tabs.iter().any(|t| t["id"] == id));
        }
        let t = tabs.iter().find(|t| t["id"] == pinned).unwrap();
        assert_eq!(t["sleeping"], true);
        assert_eq!(t["label"], "Important");
        assert_eq!(t["space"], "Work");
        assert!(t.get("favicon").is_none());
        assert!(tabs.iter().all(|t| t["id"] != hidden));
        assert_eq!(result["locked"], true);
        assert!(!tab_search_allowed(&s, &unlocked, hidden));
        assert!(tab_search_allowed(&s, &unlocked, pinned));
        assert!(!tab_search_allowed(&s, &unlocked, u64::MAX));
        assert_eq!(serde_json::to_value(&s).unwrap(), before);
        s.active_space = locked;
        let unlocked = std::collections::HashSet::from([locked]);
        assert!(tab_search_allowed(&s, &unlocked, hidden));
        assert!(tab_search(&s, &unlocked)["tabs"].as_array().unwrap().iter().any(|t| t["id"] == hidden));
        s.active_space = first;
        assert!(!tab_search_allowed(&s, &unlocked, hidden));
        s.close_tab(pinned);
        assert!(!tab_search_allowed(&s, &unlocked, pinned));
    }

    #[test]
    fn snapshot_and_suggest() {
        let mut s = Session::new();
        let a = s.open_tab("https://github.com/rust-lang", None, true);
        s.tabs.get_mut(&a).unwrap().title = "GitHub - rust-lang".into();
        s.record_visit("https://docs.rs/cef", "cef - Rust");
        let set = Settings::default();
        let x = Extra { downloads: json!([]), prompts: json!([]), peek: None, panel: None, split: None, split_mode: 0, split_fold: false, split_div: false, detached: vec![], settings: &set, maximized: false, adblock_total: 0, site_host: "github.com".into(), site_allowed: false, live_count: 1, cold_count: 0, update: json!({}), default_browser: json!({}), zoom: None };
        let v = snapshot(&s, &x);
        assert_eq!(v["active"], a);
        assert_eq!(v["space"]["items"][0]["tab"]["title"], "GitHub - rust-lang");
        let none = std::collections::HashSet::new();
        let sug = suggest(&s, &none, "git");
        assert_eq!(sug[0]["type"], "tab");
        let sug = suggest(&s, &none, "rust cef");
        assert_eq!(sug[0]["url"], "https://docs.rs/cef");
    }

    #[test]
    fn back_button_lights_when_back_closes_child_tab() {
        let mut s = Session::new();
        let mother = s.open_tab("https://iana.org/help/example-domains", None, true);
        let child = s.open_tab("https://iana.org/domains/reserved", None, true);
        s.tabs.get_mut(&child).unwrap().opener = Some(mother);
        assert!(back_closes_tab(&s, child, true));
        assert!(!back_closes_tab(&s, child, false));
        assert!(!back_closes_tab(&s, mother, true));
        let can_back = |s: &Session, on: bool| {
            let mut set = Settings::default();
            set.close_on_back = on;
            let x = Extra { downloads: json!([]), prompts: json!([]), peek: None, panel: None, split: None, split_mode: 0, split_fold: false, split_div: false, detached: vec![], settings: &set, maximized: false, adblock_total: 0, site_host: String::new(), site_allowed: false, live_count: 1, cold_count: 0, update: json!({}), default_browser: json!({}), zoom: None };
            snapshot(s, &x)["canBack"].clone()
        };
        assert_eq!(can_back(&s, true), true);
        assert_eq!(can_back(&s, false), false);
        // Tab mẹ đã đóng: Lùi không còn gì để làm.
        s.close_tab(mother);
        s.activate(child);
        assert_eq!(can_back(&s, true), false);
    }

    #[test]
    fn suggest_hides_private_and_locked_tabs_of_other_spaces() {
        let mut s = Session::new();
        let normal = s.active_space;
        s.record_visit("https://example.org/", "Example Domain");
        let private = s.add_space("Riêng tư", "private", "violet");
        s.space_mut(private).unwrap().profile = "private".into();
        s.active_space = private;
        let secret = s.open_tab("https://example.org/", None, true);
        s.tabs.get_mut(&secret).unwrap().title = "Example Domain".into();
        let locked = s.add_space("Khoá", "folder", "blue");
        s.space_mut(locked).unwrap().locked = true;
        s.active_space = locked;
        let hidden = s.open_tab("https://locked.example/", None, true);
        let none = std::collections::HashSet::new();
        s.active_space = normal;
        let sug = suggest(&s, &none, "example");
        let arr = sug.as_array().unwrap();
        assert!(!arr.iter().any(|o| o["type"] == "tab"), "{sug}");
        assert!(!arr.iter().any(|o| o["tab"] == secret || o["tab"] == hidden));
        // Mục lịch sử cùng địa chỉ vẫn hiện: không để lộ rằng có tab riêng tư đang mở trang đó.
        assert!(arr.iter().any(|o| o["type"] == "history" && o["url"] == "https://example.org/"));
        // Trong chính không gian riêng tư thì thấy tab của nó.
        s.active_space = private;
        let sug = suggest(&s, &none, "example");
        assert!(sug.as_array().unwrap().iter().any(|o| o["tab"] == secret));
    }
}
