//! Mô hình dữ liệu tab: không gian (space), đảo tab (island), tab ghim (essentials).
//! Phần này không phụ thuộc CEF nên kiểm thử được độc lập.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub type TabId = u64;
pub type IslandId = u64;
pub type SpaceId = u64;

/// Màu cho đảo tab và không gian, giống bảng màu của Opera/Arc.
pub const ISLAND_COLORS: [&str; 8] = [
    "violet", "blue", "cyan", "green", "yellow", "orange", "red", "pink",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Tab {
    pub id: TabId,
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub favicon: String,
    /// Thời điểm dùng gần nhất (giây UNIX), để quyết định cho tab ngủ.
    #[serde(default)]
    pub last_active: u64,
    /// Tab đang ngủ: không có tiến trình Chromium nào, chỉ giữ địa chỉ và tiêu đề.
    #[serde(default = "yes")]
    pub sleeping: bool,
    #[serde(skip)]
    pub loading: bool,
    /// Địa chỉ người dùng vừa gõ mà trang chưa chuyển tới (máy chủ chậm). Thanh địa chỉ hiện địa chỉ này
    /// trong lúc tải, như Chrome; liên kết bấm trên trang thì không, để trang không giả được địa chỉ.
    #[serde(skip)]
    pub pending_url: String,
    #[serde(skip)]
    pub blocked: u32,
    #[serde(skip)]
    pub can_back: bool,
    #[serde(skip)]
    pub can_forward: bool,
    /// Không cho tab này ngủ (ví dụ trang nghe nhạc).
    #[serde(default)]
    pub keep_awake: bool,
    /// Tên người dùng tự đặt cho tab (Change Label của Zen); rỗng thì dùng tiêu đề trang.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Emoji người dùng chọn thay cho biểu tượng trang (như Zen).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// Trang lúc ghim (Zen): tab ghim đi sang trang khác vẫn quay về được.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pin_url: String,
    /// Tab mở ra tab này (Ctrl+bấm, liên kết mở tab mới): bấm Lùi khi hết trang thì đóng và quay về đó.
    #[serde(skip)]
    pub opener: Option<TabId>,
    #[serde(default)]
    pub muted: bool,
    /// Đang phát âm thanh (không lưu).
    #[serde(skip)]
    pub audible: bool,
    /// RAM tab giữ ngay trước khi được cho ngủ (MB, 0 là chưa đo): con số "đã đỡ" ở dải RAM.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub slept_mb: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// Những gì một lần "Dọn" vừa đóng, đủ để đưa mọi tab về đúng chỗ cũ.
#[derive(Debug, Clone, PartialEq)]
pub struct Cleared {
    pub space: SpaceId,
    /// Thứ tự danh sách của không gian ngay trước khi dọn (cả đảo tab).
    before: Vec<Item>,
    active: Option<TabId>,
    pub tabs: Vec<Tab>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Island {
    pub id: IslandId,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub collapsed: bool,
    pub tabs: Vec<TabId>,
    /// Thư mục sống: địa chỉ nguồn tin RSS/Atom (rỗng là đảo thường).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub feed: String,
    /// Bài đã thêm (để bài đã đóng không quay lại).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feed_seen: Vec<String>,
    /// Đảo cha (đảo con lồng một tầng, như thư mục con của Zen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<IslandId>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Item {
    Tab { id: TabId },
    Island(Island),
}

impl Item {
    fn contains(&self, tab: TabId) -> bool {
        match self {
            Item::Tab { id } => *id == tab,
            Item::Island(i) => i.tabs.contains(&tab),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Space {
    pub id: SpaceId,
    pub name: String,
    pub icon: String,
    pub color: String,
    /// Tab ghim dạng ô vuông ở đầu thanh bên (Essentials của Arc/Zen).
    #[serde(default)]
    pub pinned: Vec<TabId>,
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default)]
    pub active: Option<TabId>,
    /// Nơi giữ cookie và đăng nhập: "" dùng chung, "private" riêng tư (chỉ trong bộ nhớ, đóng là mất),
    /// tên khác là một hồ sơ riêng trên đĩa (như container của Zen: đăng nhập tài khoản khác ở không gian khác).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub profile: String,
    /// Khoá bằng Windows Hello: vào không gian phải xác nhận (một lần mỗi lần mở Deskway).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

/// Nơi đặt một tab khi kéo thả.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(tag = "to", rename_all = "lowercase")]
pub enum Target {
    /// Vị trí `index` trong danh sách chính của không gian.
    List { index: usize },
    /// Vị trí `index` trong một đảo.
    Island { island: IslandId, index: usize },
    /// Vào khu tab ghim.
    Pinned { index: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Session {
    pub spaces: Vec<Space>,
    pub active_space: SpaceId,
    pub tabs: HashMap<TabId, Tab>,
    pub next_id: u64,
    /// Tab vừa đóng, để mở lại bằng Ctrl+Shift+T.
    #[serde(default)]
    pub closed: Vec<Tab>,
    /// Lịch sử địa chỉ đã mở, dùng cho gợi ý ở thanh lệnh.
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
    /// Dấu trang (nhập từ trình duyệt khác), tìm được ở thanh lệnh.
    #[serde(default)]
    pub bookmarks: Vec<crate::import::Bookmark>,
    /// Tab tự lưu trữ (Arc): đã đóng vì lâu không dùng, tìm lại được ở thanh lệnh.
    #[serde(default)]
    pub archived: Vec<Tab>,
    /// Essentials dùng chung (Zen): tab ghim hiện ở mọi không gian, luôn dùng đăng nhập chung.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<TabId>,
    /// Thứ tự dùng gần nhất trong lần mở này (số tăng dần), cho Ctrl+Tab: giây UNIX trùng nhau khi đổi tab nhanh.
    #[serde(skip)]
    pub used_seq: HashMap<TabId, u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub visits: u32,
    pub last: u64,
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        let mut s = Session {
            spaces: vec![],
            active_space: 0,
            tabs: HashMap::new(),
            next_id: 1,
            closed: vec![],
            history: vec![],
            bookmarks: vec![],
            archived: vec![],
            shared: vec![],
            used_seq: HashMap::new(),
        };
        let id = s.add_space("Cá nhân", "home", "orange");
        s.add_space("Công việc", "work", "blue");
        s.active_space = id;
        s
    }

    fn alloc(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    // ---------- Không gian ----------

    pub fn add_space(&mut self, name: &str, icon: &str, color: &str) -> SpaceId {
        let id = self.alloc();
        self.spaces.push(Space {
            id,
            name: name.into(),
            icon: icon.into(),
            color: color.into(),
            pinned: vec![],
            items: vec![],
            active: None,
            profile: String::new(),
            locked: false,
        });
        id
    }

    /// Hồ sơ cookie của không gian chứa tab.
    pub fn profile_of(&self, tab: TabId) -> String {
        if self.shared.contains(&tab) {
            return String::new();
        }
        self.space_of(tab).and_then(|sp| self.space(sp)).map(|s| s.profile.clone()).unwrap_or_default()
    }

    /// Bản để lưu ra đĩa: bỏ không gian riêng tư và các tab của nó.
    pub fn without_private(&self) -> Session {
        let mut c = self.clone();
        let private: Vec<SpaceId> = c.spaces.iter().filter(|s| s.profile == "private").map(|s| s.id).collect();
        if !private.is_empty() && private.len() < c.spaces.len() {
            for id in private {
                c.remove_space(id);
            }
        }
        c
    }

    pub fn space(&self, id: SpaceId) -> Option<&Space> {
        self.spaces.iter().find(|s| s.id == id)
    }

    pub fn space_mut(&mut self, id: SpaceId) -> Option<&mut Space> {
        self.spaces.iter_mut().find(|s| s.id == id)
    }

    pub fn current(&self) -> &Space {
        self.space(self.active_space)
            .or(self.spaces.first())
            .expect("session has at least one space")
    }

    fn current_mut(&mut self) -> &mut Space {
        let id = self.active_space;
        let idx = self.spaces.iter().position(|s| s.id == id).unwrap_or(0);
        &mut self.spaces[idx]
    }

    pub fn remove_space(&mut self, id: SpaceId) -> Vec<TabId> {
        if self.spaces.len() <= 1 {
            return vec![];
        }
        let Some(pos) = self.spaces.iter().position(|s| s.id == id) else {
            return vec![];
        };
        let space = self.spaces.remove(pos);
        let mut removed = space.pinned.clone();
        for item in &space.items {
            match item {
                Item::Tab { id } => removed.push(*id),
                Item::Island(i) => removed.extend(i.tabs.iter().copied()),
            }
        }
        for t in &removed {
            self.tabs.remove(t);
        }
        if self.active_space == id {
            self.active_space = self.spaces[pos.min(self.spaces.len() - 1)].id;
        }
        removed
    }

    /// Đưa không gian tới vị trí `index` trong danh sách (quản lý không gian: kéo để xếp lại).
    pub fn move_space(&mut self, id: SpaceId, index: usize) {
        let Some(pos) = self.spaces.iter().position(|s| s.id == id) else { return };
        let sp = self.spaces.remove(pos);
        let idx = index.min(self.spaces.len());
        self.spaces.insert(idx, sp);
    }

    /// Chuyển cả một đảo (cùng các đảo con) sang không gian khác, đặt cuối danh sách.
    pub fn move_island(&mut self, island: IslandId, to: SpaceId) -> Vec<TabId> {
        if self.space(to).is_none() {
            return vec![];
        }
        let Some(from) = self.spaces.iter().position(|s| s.items.iter().any(|it| matches!(it, Item::Island(i) if i.id == island))) else { return vec![] };
        if self.spaces[from].id == to {
            return vec![];
        }
        // Đảo và mọi đảo con (theo `parent`, nhiều tầng).
        let mut ids = vec![island];
        loop {
            let more: Vec<IslandId> = self.spaces[from]
                .items
                .iter()
                .filter_map(|it| match it {
                    Item::Island(i) if i.parent.map(|p| ids.contains(&p)).unwrap_or(false) && !ids.contains(&i.id) => Some(i.id),
                    _ => None,
                })
                .collect();
            if more.is_empty() {
                break;
            }
            ids.extend(more);
        }
        let mut moved = Vec::new();
        let mut taken = Vec::new();
        self.spaces[from].items.retain(|it| match it {
            Item::Island(i) if ids.contains(&i.id) => {
                taken.push(it.clone());
                false
            }
            _ => true,
        });
        for it in &taken {
            if let Item::Island(i) = it {
                moved.extend(i.tabs.iter().copied());
            }
        }
        if let Some(a) = self.spaces[from].active {
            if moved.contains(&a) {
                self.spaces[from].active = None;
            }
        }
        if let Some(t) = self.spaces.iter_mut().find(|s| s.id == to) {
            t.items.extend(taken);
        }
        moved
    }

    /// Gỡ hẳn một không gian, giữ lại dữ liệu để hoàn tác (quản lý không gian: Xoá rồi Hoàn tác).
    pub fn take_space(&mut self, id: SpaceId) -> Option<(usize, Space, Vec<Tab>)> {
        if self.spaces.len() <= 1 {
            return None;
        }
        let pos = self.spaces.iter().position(|s| s.id == id)?;
        let mut ids = self.order(id);
        for t in self.spaces[pos].pinned.clone() {
            if !ids.contains(&t) {
                ids.push(t);
            }
        }
        let tabs: Vec<Tab> = ids.into_iter().filter_map(|t| self.tabs.get(&t).cloned()).collect();
        let sp = self.spaces[pos].clone();
        self.remove_space(id);
        Some((pos, sp, tabs))
    }

    pub fn restore_space(&mut self, pos: usize, sp: Space, tabs: Vec<Tab>) {
        if self.space(sp.id).is_some() {
            return;
        }
        for mut t in tabs {
            t.sleeping = true;
            self.tabs.insert(t.id, t);
        }
        let idx = pos.min(self.spaces.len());
        self.spaces.insert(idx, sp);
    }

    // ---------- Tìm tab ----------

    /// Không gian chứa tab.
    pub fn space_of(&self, tab: TabId) -> Option<SpaceId> {
        if self.shared.contains(&tab) {
            return Some(self.active_space);
        }
        self.spaces
            .iter()
            .find(|s| s.pinned.contains(&tab) || s.items.iter().any(|i| i.contains(tab)))
            .map(|s| s.id)
    }

    pub fn island_of(&self, tab: TabId) -> Option<IslandId> {
        for s in &self.spaces {
            for item in &s.items {
                if let Item::Island(i) = item {
                    if i.tabs.contains(&tab) {
                        return Some(i.id);
                    }
                }
            }
        }
        None
    }

    pub fn is_pinned(&self, tab: TabId) -> bool {
        self.shared.contains(&tab) || self.spaces.iter().any(|s| s.pinned.contains(&tab))
    }

    pub fn is_shared(&self, tab: TabId) -> bool {
        self.shared.contains(&tab)
    }

    /// Thứ tự hiển thị của các tab trong một không gian (Essentials dùng chung, ghim, rồi danh sách).
    pub fn order(&self, space: SpaceId) -> Vec<TabId> {
        if self.space(space).is_none() {
            return vec![];
        }
        let mut v = self.shared.clone();
        v.extend(self.own_order(space));
        v
    }

    /// Như `order` nhưng chỉ tab của riêng không gian đó.
    pub fn own_order(&self, space: SpaceId) -> Vec<TabId> {
        let Some(s) = self.space(space) else {
            return vec![];
        };
        let mut v = s.pinned.clone();
        for item in &s.items {
            match item {
                Item::Tab { id } => v.push(*id),
                Item::Island(i) => v.extend(i.tabs.iter().copied()),
            }
        }
        v
    }

    // ---------- Tạo, đóng, kích hoạt ----------

    fn new_tab(&mut self, url: &str, opener: Option<TabId>) -> TabId {
        let id = self.alloc();
        self.tabs.insert(
            id,
            Tab {
                id,
                url: url.into(),
                title: title_from_url(url),
                favicon: String::new(),
                last_active: now(),
                sleeping: false,
                loading: true,
                pending_url: String::new(),
                blocked: 0,
                can_back: false,
                can_forward: false,
                keep_awake: false,
                muted: false,
                audible: false,
                label: String::new(),
                pin_url: String::new(),
                icon: String::new(),
                opener,
                slept_mb: 0,
            },
        );

        id
    }

    /// Mở tab mới. Nếu có `opener` (tab mở ra nó, như Ctrl+bấm vào liên kết)
    /// thì tab mới vào cùng đảo với opener, giống "tab islands" của Opera One.
    pub fn open_tab(&mut self, url: &str, opener: Option<TabId>, activate: bool) -> TabId {
        let id = self.new_tab(url, opener);
        let opener_space = opener.and_then(|o| self.space_of(o));
        let placed = match (opener, opener_space) {
            (Some(o), Some(sp)) if !self.is_pinned(o) => {
                self.place_near_opener(sp, o, id);
                true
            }
            _ => false,
        };
        if !placed {
            let space = self.current_mut();
            space.items.push(Item::Tab { id });
        }
        if activate {
            self.activate(id);
        }
        id
    }

    /// Nhân bản ngay sau tab gốc, cùng không gian và cùng khu (ghim, đảo hay tab lẻ).
    /// Không coi tab gốc là opener của một liên kết mới, nên không tự tạo đảo.
    pub fn duplicate_tab(&mut self, tab: TabId) -> Option<TabId> {
        let source = self.tabs.get(&tab)?;
        let url = source.url.clone();
        let space = self.space_of(tab)?;
        let pin_url = if self.is_pinned(tab) { url.clone() } else { String::new() };
        let shared_index = self.shared.iter().position(|t| *t == tab);
        let target = if shared_index.is_some() {
            None
        } else {
            let sp = self.space(space)?;
            Some(if let Some(index) = sp.pinned.iter().position(|t| *t == tab) {
                Target::Pinned { index: index + 1 }
            } else {
                let (index, item) = sp.items.iter().enumerate().find(|(_, i)| i.contains(tab))?;
                match item {
                    Item::Tab { .. } => Target::List { index: index + 1 },
                    Item::Island(i) => Target::Island {
                        island: i.id,
                        index: i.tabs.iter().position(|t| *t == tab)? + 1,
                    },
                }
            })
        };
        let id = self.new_tab(&url, None);
        if let Some(index) = shared_index {
            self.shared.insert(index + 1, id);
        } else if let Some(target) = target {
            self.move_tab(id, space, target);
        }
        if let Some(t) = self.tabs.get_mut(&id) {
            t.pin_url = pin_url;
        }
        self.activate(id);
        Some(id)
    }

    fn place_near_opener(&mut self, space: SpaceId, opener: TabId, tab: TabId) {
        let island_id = self.alloc();
        let color = ISLAND_COLORS[(island_id as usize) % ISLAND_COLORS.len()].to_string();
        let opener_title = self.tabs.get(&opener).map(|t| island_name(&t.url)).unwrap_or_default();
        let s = self.space_mut(space).unwrap();
        for idx in 0..s.items.len() {
            match &mut s.items[idx] {
                Item::Island(i) if i.tabs.contains(&opener) => {
                    // Chèn ngay sau các tab cùng opener cho dễ nhìn.
                    let pos = i.tabs.iter().position(|t| *t == opener).unwrap() + 1;
                    i.tabs.insert(pos.min(i.tabs.len()), tab);
                    return;
                }
                Item::Tab { id } if *id == opener => {
                    s.items[idx] = Item::Island(Island {
                        id: island_id,
                        name: opener_title,
                        color,
                        collapsed: false,
                        tabs: vec![opener, tab],
                        feed: String::new(),
                        feed_seen: vec![],
                        parent: None,
                    });
                    return;
                }
                _ => {}
            }
        }
        s.items.push(Item::Tab { id: tab });
    }

    pub fn activate(&mut self, tab: TabId) {
        let Some(space) = self.space_of(tab) else { return };
        self.active_space = space;
        if let Some(s) = self.space_mut(space) {
            s.active = Some(tab);
        }
        if let Some(t) = self.tabs.get_mut(&tab) {
            t.last_active = now();
        }
        let seq = self.used_seq.values().max().copied().unwrap_or(0) + 1;
        self.used_seq.insert(tab, seq);
        // Mở đảo nếu đang thu gọn, để thấy tab đang xem.
        if let Some(isl) = self.island_of(tab) {
            if let Some(i) = self.island_mut(isl) {
                i.collapsed = false;
            }
        }
    }

    pub fn active_tab(&self) -> Option<TabId> {
        self.current().active.filter(|t| self.tabs.contains_key(t))
    }

    /// Gỡ tab khỏi mọi chỗ trong cây, trả về true nếu tìm thấy.
    fn detach(&mut self, tab: TabId) -> bool {
        let before = self.shared.len();
        self.shared.retain(|t| *t != tab);
        let mut found = before != self.shared.len();
        for s in &mut self.spaces {
            let before = s.pinned.len();
            s.pinned.retain(|t| *t != tab);
            found |= before != s.pinned.len();
            let mut i = 0;
            while i < s.items.len() {
                match &mut s.items[i] {
                    Item::Tab { id } if *id == tab => {
                        s.items.remove(i);
                        found = true;
                        continue;
                    }
                    Item::Island(isl) => {
                        let before = isl.tabs.len();
                        isl.tabs.retain(|t| *t != tab);
                        if before != isl.tabs.len() {
                            found = true;
                            // Đảo chỉ còn 1 tab thì tan đảo, như Opera.
                            if isl.tabs.len() == 1 {
                                let last = isl.tabs[0];
                                s.items[i] = Item::Tab { id: last };
                            } else if isl.tabs.is_empty() {
                                s.items.remove(i);
                                continue;
                            }
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
        }
        found
    }

    /// Đóng tab. Trả về tab nên được kích hoạt tiếp theo (nếu tab đóng đang mở).
    pub fn close_tab(&mut self, tab: TabId) -> Option<TabId> {
        let space = self.space_of(tab)?;
        let order = self.order(space);
        let pos = order.iter().position(|t| *t == tab)?;
        let was_active = self.space(space).and_then(|s| s.active) == Some(tab);
        let private = self.space(space).map(|s| s.profile == "private").unwrap_or(false) && !self.shared.contains(&tab);
        self.detach(tab);
        if let Some(t) = self.tabs.remove(&tab) {
            // Tab riêng tư đóng là mất: không vào danh sách mở lại (danh sách này được lưu xuống đĩa).
            if !private {
                self.closed.push(t);
                if self.closed.len() > 25 {
                    self.closed.remove(0);
                }
            }
        }
        if !was_active {
            return None;
        }
        let order = self.order(space);
        // Ưu tiên tab dùng gần nhất, như Arc.
        let next = order
            .iter()
            .copied()
            .max_by_key(|t| self.tabs.get(t).map(|x| x.last_active).unwrap_or(0))
            .or_else(|| order.get(pos.saturating_sub(1)).copied());
        if let Some(s) = self.space_mut(space) {
            s.active = next;
        }
        if let Some(n) = next {
            self.activate(n);
        }
        next
    }

    /// Các tab lẻ (không ghim, không trong đảo) của không gian: đúng những tab nút Dọn sẽ đóng.
    pub fn loose_tabs(&self, space: SpaceId) -> Vec<TabId> {
        let Some(s) = self.space(space) else { return vec![] };
        s.items.iter().filter_map(|i| if let Item::Tab { id } = i { Some(*id) } else { None }).collect()
    }

    /// Dọn không gian đang mở: đóng mọi tab lẻ. Trả về thứ cần giữ để hoàn tác.
    pub fn clear_loose(&mut self) -> Option<Cleared> {
        let space = self.current().id;
        let loose = self.loose_tabs(space);
        if loose.is_empty() {
            return None;
        }
        let (before, active) = self.space(space).map(|s| (s.items.clone(), s.active))?;
        let tabs = loose.iter().filter_map(|t| self.tabs.get(t).cloned()).collect();
        for t in loose {
            self.close_tab(t);
        }
        Some(Cleared { space, before, active, tabs })
    }

    /// Hoàn tác lần Dọn: từng tab về ngay sau món đứng trước nó lúc chưa dọn (tab lẻ hay đảo) mà giờ vẫn còn,
    /// nên đảo tab và những gì mở thêm sau đó giữ nguyên. Trả về false nếu không gian đã bị xoá.
    pub fn undo_clear(&mut self, c: Cleared) -> bool {
        if self.space(c.space).is_none() {
            return false;
        }
        let ids: Vec<TabId> = c.tabs.iter().map(|t| t.id).collect();
        self.closed.retain(|t| !ids.contains(&t.id));
        for mut t in c.tabs {
            t.sleeping = true;
            t.loading = false;
            t.audible = false;
            self.tabs.insert(t.id, t);
        }
        let same = |a: &Item, b: &Item| match (a, b) {
            (Item::Tab { id: x }, Item::Tab { id: y }) => x == y,
            (Item::Island(x), Item::Island(y)) => x.id == y.id,
            _ => false,
        };
        let sp = self.space_mut(c.space).unwrap();
        for (i, it) in c.before.iter().enumerate() {
            let Item::Tab { id } = it else { continue };
            if !ids.contains(id) {
                continue;
            }
            let at = c.before[..i].iter().rev().find_map(|p| sp.items.iter().position(|x| same(x, p))).map(|p| p + 1).unwrap_or(0);
            sp.items.insert(at, Item::Tab { id: *id });
        }
        if let Some(a) = c.active.filter(|a| ids.contains(a)) {
            sp.active = Some(a);
        }
        true
    }

    pub fn reopen_closed(&mut self) -> Option<TabId> {
        let t = self.closed.pop()?;
        Some(self.open_tab(&t.url, None, true))
    }

    // ---------- Ghim, đảo, kéo thả ----------

    /// Chuyển mọi tab (ghim, đảo, tab lẻ) của một không gian sang không gian khác, giữ nguyên đảo.
    pub fn move_all(&mut self, from: SpaceId, to: SpaceId) -> Vec<TabId> {
        if from == to || self.space(to).is_none() {
            return vec![];
        }
        let Some(src) = self.space_mut(from) else { return vec![] };
        let pinned = std::mem::take(&mut src.pinned);
        let items = std::mem::take(&mut src.items);
        src.active = None;
        let moved: Vec<TabId> = pinned
            .iter()
            .copied()
            .chain(items.iter().flat_map(|i| match i {
                Item::Tab { id } => vec![*id],
                Item::Island(isl) => isl.tabs.clone(),
            }))
            .collect();
        let dst = self.space_mut(to).unwrap();
        dst.pinned.extend(pinned);
        dst.items.extend(items);
        moved
    }

    /// Đưa tab vào Essentials dùng chung mọi không gian, hoặc trả về ô ghim của không gian đang xem.
    pub fn share(&mut self, tab: TabId, on: bool) {
        if !self.tabs.contains_key(&tab) || self.is_shared(tab) == on {
            return;
        }
        let space = self.active_space;
        self.detach(tab);
        if on {
            self.shared.push(tab);
        } else if let Some(s) = self.space_mut(space) {
            s.pinned.push(tab);
        }
    }

    pub fn pin(&mut self, tab: TabId, pinned: bool) {
        let Some(space) = self.space_of(tab) else { return };
        if self.is_pinned(tab) == pinned {
            return;
        }
        self.detach(tab);
        let s = self.space_mut(space).unwrap();
        if pinned {
            s.pinned.push(tab);
        } else {
            s.items.insert(0, Item::Tab { id: tab });
        }
        if let Some(t) = self.tabs.get_mut(&tab) {
            t.pin_url = if pinned { t.url.clone() } else { String::new() };
        }
    }

    pub fn island_mut(&mut self, id: IslandId) -> Option<&mut Island> {
        for s in &mut self.spaces {
            for item in &mut s.items {
                if let Item::Island(i) = item {
                    if i.id == id {
                        return Some(i);
                    }
                }
            }
        }
        None
    }

    /// Tạo đảo mới từ các tab (thứ tự giữ nguyên), đặt ở vị trí tab đầu tiên.
    pub fn group(&mut self, tabs: &[TabId], name: &str) -> Option<IslandId> {
        let first = *tabs.first()?;
        let space = self.space_of(first)?;
        let tabs: Vec<TabId> = tabs
            .iter()
            .copied()
            .filter(|t| self.space_of(*t) == Some(space) && !self.is_pinned(*t))
            .collect();
        if tabs.is_empty() {
            return None;
        }
        // Vị trí chèn: chỗ của tab đầu tiên trong danh sách chính.
        let index = self
            .space(space)?
            .items
            .iter()
            .position(|i| i.contains(tabs[0]))
            .unwrap_or(0);
        for t in &tabs {
            self.detach(*t);
        }
        let id = self.alloc();
        let color = ISLAND_COLORS[(id as usize) % ISLAND_COLORS.len()].to_string();
        let s = self.space_mut(space)?;
        let index = index.min(s.items.len());
        s.items.insert(
            index,
            Item::Island(Island {
                id,
                name: if name.is_empty() { "Đảo mới".into() } else { name.into() },
                color,
                collapsed: false,
                tabs,
                feed: String::new(),
                feed_seen: vec![],
                parent: None,
            }),
        );
        Some(id)
    }

    /// Bỏ nhóm: các tab trong đảo trở lại danh sách chính.
    pub fn ungroup(&mut self, island: IslandId) {
        for s in &mut self.spaces {
            if let Some(idx) = s
                .items
                .iter()
                .position(|i| matches!(i, Item::Island(x) if x.id == island))
            {
                if let Item::Island(isl) = s.items.remove(idx) {
                    for (k, t) in isl.tabs.into_iter().enumerate() {
                        s.items.insert(idx + k, Item::Tab { id: t });
                    }
                }
                self.fix_island_parents();
                return;
            }
        }
    }

    /// Lồng đảo `island` vào đảo `parent` (một tầng), hoặc tách ra khi `parent` là None.
    /// Đảo con có đảo cha đã mất (bỏ nhóm, đóng, chuyển không gian) thì thành đảo thường.
    pub fn fix_island_parents(&mut self) {
        for sp in &mut self.spaces {
            let ids: HashSet<IslandId> = sp.items.iter().filter_map(|i| match i { Item::Island(x) => Some(x.id), _ => None }).collect();
            for it in &mut sp.items {
                if let Item::Island(x) = it {
                    if x.parent.map(|p| !ids.contains(&p) || p == x.id).unwrap_or(false) {
                        x.parent = None;
                    }
                }
            }
        }
    }

    pub fn set_island_parent(&mut self, island: IslandId, parent: Option<IslandId>) -> bool {
        self.fix_island_parents();
        let Some((space, _)) = self.island_info(island) else { return false };
        if let Some(p) = parent {
            if p == island || self.island_info(p).map(|x| x.0) != Some(space) {
                return false;
            }
            let Some(sp) = self.space(space) else { return false };
            let isl = |id: IslandId| sp.items.iter().find_map(|i| match i { Item::Island(x) if x.id == id => Some(x), _ => None });
            // Chỉ một tầng: đảo cha không được là đảo con, đảo được lồng không được có đảo con.
            if isl(p).and_then(|x| x.parent).is_some() {
                return false;
            }
            if sp.items.iter().any(|i| matches!(i, Item::Island(x) if x.parent == Some(island))) {
                return false;
            }
        }
        if let Some(i) = self.island_mut(island) {
            i.parent = parent;
            return true;
        }
        false
    }

    /// Các thư mục sống: (đảo, địa chỉ nguồn tin).
    pub fn feeds(&self) -> Vec<(IslandId, String)> {
        let mut v = vec![];
        for s in &self.spaces {
            for item in &s.items {
                if let Item::Island(i) = item {
                    if !i.feed.is_empty() {
                        v.push((i.id, i.feed.clone()));
                    }
                }
            }
        }
        v
    }

    /// Thêm bài mới của nguồn tin vào đầu đảo, thành tab đang ngủ; giữ đảo không quá `cap` tab
    /// (bỏ bớt tab cũ nhất chưa từng mở). Trả về số bài mới.
    pub fn feed_add(&mut self, island: IslandId, entries: &[(String, String)], cap: usize, keep: &dyn Fn(TabId) -> bool) -> usize {
        let Some((space, _)) = self.island_info(island) else { return 0 };
        let seen: Vec<String> = self.island_mut(island).map(|i| i.feed_seen.clone()).unwrap_or_default();
        let open_urls: Vec<String> = self.island_tabs(island).iter().filter_map(|t| self.tabs.get(t).map(|x| x.url.clone())).collect();
        let mut added = 0;
        // Bài mới nhất đứng đầu nguồn tin: thêm từ cuối lên để thứ tự giữ đúng.
        for (title, link) in entries.iter().take(cap).rev() {
            if seen.contains(link) || open_urls.contains(link) {
                continue;
            }
            let id = self.open_tab(link, None, false);
            if let Some(t) = self.tabs.get_mut(&id) {
                t.title = title.clone();
                t.last_active = 0;
            }
            self.move_tab(id, space, Target::Island { island, index: 0 });
            if let Some(i) = self.island_mut(island) {
                i.feed_seen.push(link.clone());
            }
            added += 1;
        }
        if let Some(i) = self.island_mut(island) {
            let n = i.feed_seen.len();
            if n > 300 {
                i.feed_seen.drain(..n - 300);
            }
        }
        let tabs = self.island_tabs(island);
        if tabs.len() > cap {
            let extra: Vec<TabId> = tabs.iter().rev().copied()
                .filter(|t| self.tabs.get(t).map(|x| x.last_active == 0).unwrap_or(false) && !keep(*t))
                .take(tabs.len() - cap)
                .collect();
            for t in extra {
                self.close_tab(t);
            }
        }
        added
    }

    pub fn island_tabs(&self, island: IslandId) -> Vec<TabId> {
        for s in &self.spaces {
            for item in &s.items {
                if let Item::Island(i) = item {
                    if i.id == island {
                        return i.tabs.clone();
                    }
                }
            }
        }
        vec![]
    }

    /// Kéo tab tới vị trí mới trong không gian hiện tại (hoặc không gian `space`).
    /// Không gian và số tab của một đảo.
    pub fn island_info(&self, island: IslandId) -> Option<(SpaceId, usize)> {
        self.spaces.iter().find_map(|s| {
            s.items.iter().find_map(|i| match i {
                Item::Island(is) if is.id == island => Some((s.id, is.tabs.len())),
                _ => None,
            })
        })
    }

    /// Mở tab mới ở cuối một đảo (nút + trên đảo).
    pub fn open_in_island(&mut self, url: &str, island: IslandId, activate: bool) -> Option<TabId> {
        let (space, len) = self.island_info(island)?;
        let id = self.open_tab(url, None, activate);
        self.move_tab(id, space, Target::Island { island, index: len });
        if activate {
            self.activate(id);
        }
        Some(id)
    }

    pub fn move_tab(&mut self, tab: TabId, space: SpaceId, target: Target) {
        if !self.tabs.contains_key(&tab) || self.space(space).is_none() {
            return;
        }
        if let (true, Target::Pinned { index }) = (self.is_shared(tab), target) {
            // Kéo trong hàng Essentials dùng chung: chỉ xếp lại thứ tự, vẫn dùng chung.
            if let Some(old) = self.shared.iter().position(|t| *t == tab) {
                self.shared.remove(old);
                let idx = if index > old { index - 1 } else { index };
                self.shared.insert(idx.min(self.shared.len()), tab);
            }
            return;
        }
        let was_active_in = self.space_of(tab);
        // Nếu kéo vào chính đảo đang chứa nó, tính lại chỉ số sau khi gỡ ra.
        let old_pos_in_target_island = match target {
            Target::Island { island, .. } => {
                self.island_tabs(island).iter().position(|t| *t == tab)
            }
            _ => None,
        };
        let old_pos_in_list = match target {
            Target::List { .. } => self
                .space(space)
                .and_then(|s| s.items.iter().position(|i| matches!(i, Item::Tab { id } if *id == tab))),
            _ => None,
        };
        // Nếu tab là 1 trong 2 tab cuối của đảo đích, gỡ ra sẽ làm đảo tan:
        // giữ đảo bằng cách chỉ xếp lại thứ tự.
        if let Target::Island { island, index } = target {
            if let Some(old) = old_pos_in_target_island {
                if let Some(i) = self.island_mut(island) {
                    i.tabs.remove(old);
                    let idx = if index > old { index - 1 } else { index };
                    i.tabs.insert(idx.min(i.tabs.len()), tab);
                }
                return;
            }
        }
        self.detach(tab);
        if was_active_in != Some(space) {
            if let Some(old) = was_active_in.and_then(|sp| self.space_mut(sp)) {
                if old.active == Some(tab) {
                    old.active = None;
                }
            }
        }
        let Some(s) = self.space_mut(space) else { return };
        match target {
            Target::List { index } => {
                let idx = match old_pos_in_list {
                    Some(old) if index > old => index - 1,
                    _ => index,
                };
                s.items.insert(idx.min(s.items.len()), Item::Tab { id: tab });
            }
            Target::Pinned { index } => s.pinned.insert(index.min(s.pinned.len()), tab),
            Target::Island { island, index } => {
                let mut done = false;
                for item in &mut s.items {
                    if let Item::Island(i) = item {
                        if i.id == island {
                            i.tabs.insert(index.min(i.tabs.len()), tab);
                            done = true;
                            break;
                        }
                    }
                }
                if !done {
                    s.items.push(Item::Tab { id: tab });
                }
            }
        }
    }

    /// Tab có thể cho ngủ: không mở, không ghim, không giữ thức, quá thời gian chờ.
    pub fn sleep_candidates(&self, idle_secs: u64, visible: &[TabId], now: u64) -> Vec<TabId> {
        let mut v: Vec<TabId> = self
            .tabs
            .values()
            .filter(|t| {
                !t.sleeping
                    && !t.keep_awake
                    && !visible.contains(&t.id)
                    && now.saturating_sub(t.last_active) >= idle_secs
            })
            .map(|t| t.id)
            .collect();
        v.sort();
        v
    }

    /// Giữ tối đa `max_awake` tab thức: trả về các tab thức lâu không dùng nhất vượt quá giới hạn.
    pub fn over_cap(&self, max_awake: usize, visible: &[TabId]) -> Vec<TabId> {
        if max_awake == 0 {
            return vec![];
        }
        let mut awake: Vec<&Tab> = self
            .tabs
            .values()
            .filter(|t| !t.sleeping && !t.keep_awake && !t.audible && !visible.contains(&t.id))
            .collect();
        let room = max_awake.saturating_sub(visible.len());
        if awake.len() <= room {
            return vec![];
        }
        awake.sort_by_key(|t| std::cmp::Reverse(t.last_active));
        let mut v: Vec<TabId> = awake[room..].iter().map(|t| t.id).collect();
        v.sort();
        v
    }

    /// Tab không ghim, không mở, lâu không dùng: đưa vào kho lưu trữ.
    pub fn archive_idle(&mut self, idle_secs: u64, visible: &[TabId], now: u64) -> Vec<TabId> {
        let ids: Vec<TabId> = self
            .tabs
            .values()
            .filter(|t| !visible.contains(&t.id) && !t.keep_awake && t.last_active > 0 && now.saturating_sub(t.last_active) >= idle_secs)
            .map(|t| t.id)
            .filter(|id| !self.is_pinned(*id))
            // Tab riêng tư không vào kho lưu trữ: kho được ghi xuống đĩa cùng phiên.
            .filter(|id| self.profile_of(*id) != "private")
            .collect();
        for id in &ids {
            self.detach(*id);
            if let Some(t) = self.tabs.remove(id) {
                self.archived.insert(0, t);
            }
        }
        self.archived.truncate(500);
        for s in &mut self.spaces {
            if s.active.map(|a| ids.contains(&a)).unwrap_or(false) {
                s.active = None;
            }
        }
        ids
    }

    pub fn record_visit(&mut self, url: &str, title: &str) {
        if url.is_empty() || url.starts_with("chrome") || url.starts_with("file:") || url.starts_with("about:") || url.starts_with("deskway:") {
            return;
        }
        let t = now();
        if let Some(h) = self.history.iter_mut().find(|h| h.url == url) {
            h.visits += 1;
            h.last = t;
            if !title.is_empty() {
                h.title = title.into();
            }
            return;
        }
        self.history.push(HistoryEntry { url: url.into(), title: title.into(), visits: 1, last: t });
        if self.history.len() > 3000 {
            self.history.sort_by_key(|h| std::cmp::Reverse((h.visits, h.last)));
            self.history.truncate(2000);
        }
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        !url.is_empty() && self.bookmarks.iter().any(|b| b.url == url)
    }

    /// Ctrl+D: thêm dấu trang, có rồi thì bỏ. Trả về true nếu vừa thêm.
    pub fn toggle_bookmark(&mut self, url: &str, title: &str) -> bool {
        if url.is_empty() || url.starts_with("deskway:") || url.starts_with("file:") {
            return false;
        }
        if self.is_bookmarked(url) {
            self.bookmarks.retain(|b| b.url != url);
            return false;
        }
        let title = if title.is_empty() { url } else { title };
        self.bookmarks.push(crate::import::Bookmark { title: title.into(), url: url.into(), folder: String::new() });
        true
    }

    pub fn remove_bookmark(&mut self, url: &str) {
        self.bookmarks.retain(|b| b.url != url);
    }

    pub fn remove_history(&mut self, url: &str) {
        self.history.retain(|h| h.url != url);
    }

    /// Xoá lịch sử từ `since` (giây Unix) tới giờ; 0 là xoá hết.
    pub fn clear_history_since(&mut self, since: u64) -> usize {
        let before = self.history.len();
        self.history.retain(|h| since > 0 && h.last < since);
        self.closed.clear();
        before - self.history.len()
    }

    /// Thêm một tab ngủ vào cuối không gian (dùng khi nhập dữ liệu).
    fn add_sleeping(&mut self, space: SpaceId, title: &str, url: &str, pinned: bool) -> TabId {
        let id = self.alloc();
        self.tabs.insert(id, Tab {
            id, url: url.into(), title: title.into(), favicon: String::new(), last_active: 0,
            sleeping: true, loading: false, pending_url: String::new(), blocked: 0, can_back: false, can_forward: false, keep_awake: false, muted: false, audible: false, label: String::new(), icon: String::new(), pin_url: if pinned { url.into() } else { String::new() }, opener: None, slept_mb: 0,
        });
        let s = self.space_mut(space).expect("space");
        if pinned { s.pinned.push(id) } else { s.items.push(Item::Tab { id }) }
        id
    }

    /// Đưa dữ liệu nhập vào phiên: mỗi không gian nguồn thành một không gian mới (tab đều ngủ,
    /// không tốn RAM), thư mục thành đảo tab, Essentials/Favorites thành tab ghim.
    pub fn apply_import(&mut self, imp: &crate::import::Imported) -> ImportSummary {
        use crate::import::IItem;
        let mut sum = ImportSummary::default();
        for (n, sp) in imp.spaces.iter().enumerate() {
            let color = ISLAND_COLORS[(n * 3 + 1) % ISLAND_COLORS.len()];
            let name = format!("{} · {}", imp.source, sp.name);
            // Nhập lại lần nữa: không tạo trùng không gian đã có.
            if self.spaces.iter().any(|s| s.name == name) {
                continue;
            }
            let id = self.add_space(&name, &sp.icon, color);
            sum.spaces += 1;
            for l in &sp.pinned {
                self.add_sleeping(id, &l.title, &l.url, true);
                sum.tabs += 1;
            }
            for it in &sp.items {
                match it {
                    IItem::Tab(l) => {
                        self.add_sleeping(id, &l.title, &l.url, false);
                        sum.tabs += 1;
                    }
                    IItem::Folder { name, tabs } => {
                        let ids: Vec<TabId> = tabs.iter().map(|l| self.add_sleeping(id, &l.title, &l.url, false)).collect();
                        sum.tabs += ids.len();
                        if ids.len() >= 2 && self.group(&ids, name).is_some() {
                            sum.islands += 1;
                        }
                    }
                }
            }
        }
        for b in &imp.bookmarks {
            if !self.bookmarks.iter().any(|x| x.url == b.url) {
                self.bookmarks.push(b.clone());
                sum.bookmarks += 1;
            }
        }
        for h in &imp.history {
            match self.history.iter_mut().find(|x| x.url == h.url) {
                Some(x) => {
                    x.visits = x.visits.max(h.visits);
                    x.last = x.last.max(h.last);
                }
                None => {
                    self.history.push(h.clone());
                    sum.history += 1;
                }
            }
        }
        if self.history.len() > 5000 {
            self.history.sort_by_key(|h| std::cmp::Reverse((h.visits, h.last)));
            self.history.truncate(5000);
        }
        sum
    }

    /// Kiểm tra tính nhất quán: mỗi tab xuất hiện đúng một lần trong cây.
    pub fn check(&self) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        for t in &self.shared {
            if !seen.insert(*t) || !self.tabs.contains_key(t) {
                return Err(format!("shared tab {t} broken"));
            }
        }
        for s in &self.spaces {
            for t in self.own_order(s.id) {
                if !seen.insert(t) {
                    return Err(format!("tab {t} appears twice"));
                }
                if !self.tabs.contains_key(&t) {
                    return Err(format!("tab {t} missing metadata"));
                }
            }
            for item in &s.items {
                if let Item::Island(i) = item {
                    if i.tabs.is_empty() {
                        return Err(format!("island {} has {} tabs", i.id, i.tabs.len()));
                    }
                }
            }
        }
        if seen.len() != self.tabs.len() {
            return Err(format!("{} tabs in tree, {} in map", seen.len(), self.tabs.len()));
        }
        Ok(())
    }

    /// Khi khôi phục phiên: mọi tab đều ngủ, chỉ tab đang mở được tạo trình duyệt.
    /// Đây là chỗ tiết kiệm RAM lớn nhất lúc khởi động.
    pub fn prepare_restore(&mut self) {
        for t in self.tabs.values_mut() {
            t.sleeping = true;
            t.loading = false;
        }
        // Tab ghim từ bản cũ chưa có trang ghim: lấy trang đang mở.
        let pinned: Vec<TabId> = self.shared.iter().chain(self.spaces.iter().flat_map(|s| s.pinned.iter())).copied().collect();
        for id in pinned {
            if let Some(t) = self.tabs.get_mut(&id) {
                if t.pin_url.is_empty() {
                    t.pin_url = t.url.clone();
                }
            }
        }
        // Dọn tab mồ côi nếu file phiên bị sửa tay.
        let ids: std::collections::HashSet<TabId> =
            self.spaces.iter().flat_map(|s| self.order(s.id)).collect();
        self.tabs.retain(|k, _| ids.contains(k));
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize)]
pub struct ImportSummary {
    pub spaces: usize,
    pub tabs: usize,
    pub islands: usize,
    pub bookmarks: usize,
    pub history: usize,
}

pub fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
        .unwrap_or_default()
}

/// Tên của trang trống (đồng hồ, ô tìm kiếm). Khác chữ trên nút "Tab mới" để hai dòng cạnh nhau không trùng tên.
pub const BLANK_TITLE: &str = "Trang bắt đầu";

fn title_from_url(url: &str) -> String {
    let h = host_of(url);
    if h.is_empty() {
        BLANK_TITLE.into()
    } else {
        h
    }
}

fn island_name(url: &str) -> String {
    let h = host_of(url);
    let base = h.split('.').next().unwrap_or("").to_string();
    let mut c = base.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => "Đảo".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_active_tab_into_another_spaces_island() {
        let mut s = Session::new();
        let from = s.active_space;
        let tab = s.open_tab("https://a.example/", None, true);
        let to = s.add_space("Đích", "work", "blue");
        s.active_space = to;
        let other = s.open_tab("https://b.example/", None, true);
        let island = s.group(&[other], "Đích").unwrap();

        s.move_tab(tab, to, Target::Island { island, index: 0 });
        assert!(s.order(from).is_empty());
        assert_eq!(s.space(from).unwrap().active, None);
        assert_eq!(s.active_tab(), Some(other));
        assert_eq!(s.island_tabs(island), vec![tab, other]);
        s.check().unwrap();
    }

    #[test]
    fn moving_parent_island_keeps_child_and_leaves_unrelated_tab() {
        let mut s = Session::new();
        let from = s.active_space;
        let to = s.add_space("Đích", "work", "blue");
        let a = s.open_tab("https://a.example/", None, true);
        let b = s.open_tab("https://b.example/", None, true);
        let c = s.open_tab("https://c.example/", None, true);
        let d = s.open_tab("https://d.example/", None, false);
        let e = s.open_tab("https://e.example/", None, false);
        let parent = s.group(&[a, d], "Cha").unwrap();
        let child = s.group(&[b, e], "Con").unwrap();
        assert!(s.set_island_parent(child, Some(parent)));

        s.move_island(parent, to);
        assert_eq!(s.order(from), vec![c]);
        assert_eq!(s.space_of(a), Some(to));
        assert_eq!(s.space_of(b), Some(to));
        assert_eq!(s.island_tabs(parent), vec![a, d]);
        assert_eq!(s.island_tabs(child), vec![b, e]);
        assert_eq!(s.island_mut(child).unwrap().parent, Some(parent));
        s.check().unwrap();
    }

    #[test]
    fn pinned_tab_survives_clear_and_unpins_once() {
        let mut s = Session::new();
        let tab = s.open_tab("https://a.example/", None, true);
        s.pin(tab, true);
        s.pin(tab, true);
        s.open_tab("https://b.example/", None, true);
        s.clear_loose().unwrap();
        assert_eq!(s.current().pinned, vec![tab]);
        assert_eq!(s.tabs[&tab].pin_url, "https://a.example/");

        s.pin(tab, false);
        assert!(s.current().pinned.is_empty());
        assert!(s.tabs[&tab].pin_url.is_empty());
        assert_eq!(s.loose_tabs(s.active_space), vec![tab]);
        s.check().unwrap();
    }

    #[test]
    fn snapshot_omits_private_pins_without_changing_live_session() {
        let mut s = Session::new();
        let public = s.open_tab("https://a.example/", None, true);
        s.pin(public, true);
        let private = s.add_space("Riêng tư", "private", "violet");
        s.space_mut(private).unwrap().profile = "private".into();
        s.active_space = private;
        let hidden = s.open_tab("https://b.example/", None, true);
        s.pin(hidden, true);

        let saved = s.without_private();
        assert!(saved.is_pinned(public));
        assert!(!saved.tabs.contains_key(&hidden));
        assert!(saved.space(private).is_none());
        assert_ne!(saved.active_space, private);
        saved.check().unwrap();
        assert_eq!(s.active_tab(), Some(hidden));
        assert!(s.is_pinned(hidden));
    }

    #[test]
    fn live_folder_adds_new_entries_once() {
        let mut s = Session::new();
        let a = s.open_tab("https://x.vn/a", None, true);
        let isl = s.group(&[a], "Tin").unwrap();
        let e = vec![("Hai".to_string(), "https://x.vn/b".to_string()), ("Một".to_string(), "https://x.vn/a".to_string())];
        assert_eq!(s.feed_add(isl, &e, 12, &|_| false), 1);
        assert_eq!(s.feed_add(isl, &e, 12, &|_| false), 0);
        let tabs = s.island_tabs(isl);
        assert_eq!(tabs.len(), 2);
        assert_eq!(s.tabs[&tabs[0]].url, "https://x.vn/b");
        assert_eq!(s.tabs[&tabs[0]].title, "Hai");
    }

    #[test]
    fn islands_nest_one_level() {
        let mut s = Session::new();
        let a = s.open_tab("https://a.vn/", None, true);
        let b = s.open_tab("https://b.vn/", None, true);
        let c = s.open_tab("https://c.vn/", None, true);
        let ia = s.group(&[a], "A").unwrap();
        let ib = s.group(&[b], "B").unwrap();
        let ic = s.group(&[c], "C").unwrap();
        assert!(s.set_island_parent(ib, Some(ia)));
        assert!(!s.set_island_parent(ic, Some(ib)), "không lồng hai tầng");
        assert!(!s.set_island_parent(ia, Some(ic)), "đảo có con không lồng vào đảo khác");
        assert!(!s.set_island_parent(ia, Some(ia)));
        assert!(s.set_island_parent(ib, None));
        assert!(s.set_island_parent(ia, Some(ic)));
    }

    #[test]
    fn move_all_keeps_islands() {
        let mut s = Session::new();
        let a = s.open_tab("https://a.vn/", None, true);
        let b = s.open_tab("https://b.vn/", Some(a), true);
        let c = s.open_tab("https://c.vn/", None, true);
        s.group(&[a, b], "Đảo");
        s.pin(c, true);
        let (from, to) = (s.spaces[0].id, s.spaces[1].id);
        let moved = s.move_all(from, to);
        assert_eq!(moved.len(), 3);
        assert!(s.space(from).unwrap().items.is_empty());
        assert_eq!(s.space_of(a), Some(to));
        assert!(s.island_of(a).is_some());
        s.check().unwrap();
    }

    #[test]
    fn shared_essentials_show_in_every_space() {
        let mut s = Session::new();
        let a = s.open_tab("https://mail.google.com/", None, true);
        s.pin(a, true);
        s.share(a, true);
        assert!(s.is_shared(a) && s.is_pinned(a));
        let ids: Vec<_> = s.spaces.iter().map(|x| x.id).collect();
        for sp in &ids {
            assert_eq!(s.order(*sp).first(), Some(&a));
        }
        s.check().unwrap();
        s.active_space = ids[1];
        assert_eq!(s.space_of(a), Some(ids[1]));
        s.share(a, false);
        assert!(!s.is_shared(a));
        assert!(s.space(ids[1]).unwrap().pinned.contains(&a));
        s.check().unwrap();
        s.share(a, true);
        let next = s.close_tab(a);
        let _ = next;
        assert!(s.shared.is_empty());
        s.check().unwrap();
    }

    fn s() -> Session {
        Session::new()
    }

    #[test]
    fn duplicate_loose_tab_is_adjacent_without_creating_island() {
        let mut s = s();
        let first = s.open_tab("https://a.example/", None, true);
        let last = s.open_tab("https://b.example/", None, false);
        let sp = s.active_space;
        let other = s.spaces[1].id;
        s.active_space = other;
        let copy = s.duplicate_tab(first).unwrap();
        assert_eq!(s.active_space, sp);
        assert_eq!(s.active_tab(), Some(copy));
        assert_eq!(s.order(sp), vec![first, copy, last]);
        assert!(s.order(other).is_empty());
        assert_eq!(s.tabs[&copy].url, s.tabs[&first].url);
        assert_eq!(s.island_of(copy), None);
        assert_eq!(s.island_of(first), None);
        assert_eq!(s.tabs[&copy].opener, None);
        assert_eq!(s.duplicate_tab(u64::MAX), None);
        s.check().unwrap();
    }

    #[test]
    fn duplicate_inside_island_keeps_position_and_existing_island() {
        let mut s = s();
        let a = s.open_tab("https://a.example/", None, true);
        let b = s.open_tab("https://b.example/", None, false);
        let c = s.open_tab("https://c.example/", None, false);
        let island = s.group(&[a, b, c], "Reading").unwrap();
        let copy = s.duplicate_tab(b).unwrap();
        assert_eq!(s.island_of(copy), Some(island));
        assert_eq!(s.island_tabs(island), vec![a, b, copy, c]);
        assert_eq!(s.current().items.len(), 1);
        assert_eq!(s.active_tab(), Some(copy));
        s.check().unwrap();
    }

    #[test]
    fn duplicate_pinned_tab_stays_pinned_and_adjacent() {
        let mut s = s();
        let a = s.open_tab("https://a.example/", None, true);
        let b = s.open_tab("https://b.example/", None, false);
        let c = s.open_tab("https://c.example/", None, false);
        s.pin(a, true);
        s.pin(b, true);
        let copy = s.duplicate_tab(a).unwrap();
        assert_eq!(s.current().pinned, vec![a, copy, b]);
        assert_eq!(s.order(s.active_space), vec![a, copy, b, c]);
        assert!(s.is_pinned(copy));
        assert_eq!(s.tabs[&copy].pin_url, s.tabs[&copy].url);
        assert_eq!(s.active_tab(), Some(copy));
        s.check().unwrap();
    }

    #[test]
    fn duplicate_shared_tab_stays_shared() {
        let mut s = s();
        let a = s.open_tab("https://a.example/", None, true);
        let b = s.open_tab("https://b.example/", None, false);
        s.pin(a, true);
        s.share(a, true);
        s.pin(b, true);
        s.share(b, true);
        let copy = s.duplicate_tab(a).unwrap();
        assert_eq!(s.shared, vec![a, copy, b]);
        for sp in &s.spaces {
            assert_eq!(s.order(sp.id), vec![a, copy, b]);
        }
        assert!(s.is_shared(copy));
        s.check().unwrap();
    }

    #[test]
    fn single_tab_island_is_valid_and_can_grow() {
        let mut s = s();
        let a = s.open_tab("https://a.example/", None, true);
        let island = s.group(&[a], "Reading").unwrap();
        s.check().unwrap();
        let json = serde_json::to_string(&s).unwrap();
        let mut restored: Session = serde_json::from_str(&json).unwrap();
        restored.prepare_restore();
        restored.check().unwrap();
        let b = restored.duplicate_tab(a).unwrap();
        assert_eq!(restored.island_tabs(island), vec![a, b]);
        restored.check().unwrap();
        // Vẫn phát hiện đảo rỗng.
        restored.island_mut(island).unwrap().tabs.clear();
        assert!(restored.check().is_err());
    }

    #[test]
    fn opener_creates_island_and_joins_it() {
        let mut s = s();
        let a = s.open_tab("https://news.ycombinator.com", None, true);
        let b = s.open_tab("https://example.com/1", Some(a), false);
        let c = s.open_tab("https://example.com/2", Some(a), false);
        let isl = s.island_of(a).expect("island");
        assert_eq!(s.island_of(b), Some(isl));
        assert_eq!(s.island_tabs(isl), vec![a, c, b]);
        assert_eq!(s.island_mut(isl).unwrap().name, "News");
        s.check().unwrap();
    }

    #[test]
    fn closing_leaves_single_tab_dissolves_island() {
        let mut s = s();
        let a = s.open_tab("https://a.com", None, true);
        let b = s.open_tab("https://b.com", Some(a), false);
        assert!(s.island_of(a).is_some());
        s.close_tab(b);
        assert!(s.island_of(a).is_none());
        s.check().unwrap();
    }

    #[test]
    fn close_active_picks_most_recent() {
        let mut s = s();
        let a = s.open_tab("https://a.com", None, true);
        let b = s.open_tab("https://b.com", None, true);
        let c = s.open_tab("https://c.com", None, true);
        s.tabs.get_mut(&a).unwrap().last_active = 10;
        s.tabs.get_mut(&b).unwrap().last_active = 20;
        assert_eq!(s.close_tab(c), Some(b));
        assert_eq!(s.active_tab(), Some(b));
        assert_eq!(s.reopen_closed().is_some(), true);
        s.check().unwrap();
    }

    #[test]
    fn pin_and_move() {
        let mut s = s();
        let a = s.open_tab("https://a.com", None, true);
        let b = s.open_tab("https://b.com", None, false);
        let c = s.open_tab("https://c.com", None, false);
        s.pin(a, true);
        assert!(s.is_pinned(a));
        let sp = s.active_space;
        s.move_tab(c, sp, Target::List { index: 0 });
        assert_eq!(s.order(sp), vec![a, c, b]);
        let isl = s.group(&[b, c], "Học").unwrap();
        assert_eq!(s.island_tabs(isl), vec![b, c]);
        s.move_tab(a, sp, Target::Island { island: isl, index: 1 });
        assert_eq!(s.island_tabs(isl), vec![b, a, c]);
        // Xếp lại trong đảo hai tab không được làm tan đảo.
        s.move_tab(c, sp, Target::Island { island: isl, index: 0 });
        assert_eq!(s.island_tabs(isl), vec![c, b, a]);
        s.ungroup(isl);
        assert_eq!(s.order(sp), vec![c, b, a]);
        s.check().unwrap();
    }

    #[test]
    fn move_between_spaces() {
        let mut s = s();
        let a = s.open_tab("https://a.com", None, true);
        let work = s.spaces[1].id;
        s.move_tab(a, work, Target::List { index: 0 });
        assert_eq!(s.space_of(a), Some(work));
        assert_eq!(s.spaces[0].active, None);
        s.check().unwrap();
    }

    #[test]
    fn sleep_rules() {
        let mut s = s();
        let a = s.open_tab("https://a.com", None, true);
        let b = s.open_tab("https://b.com", None, false);
        let c = s.open_tab("https://c.com", None, false);
        for t in [a, b, c] {
            s.tabs.get_mut(&t).unwrap().last_active = 0;
        }
        s.tabs.get_mut(&c).unwrap().keep_awake = true;
        assert_eq!(s.sleep_candidates(60, &[a], 1000), vec![b]);
    }

    #[test]
    fn restore_round_trip() {
        let mut s = s();
        let a = s.open_tab("https://a.com", None, true);
        s.open_tab("https://b.com", Some(a), false);
        let json = serde_json::to_string(&s).unwrap();
        let mut back: Session = serde_json::from_str(&json).unwrap();
        back.prepare_restore();
        assert!(back.tabs.values().all(|t| t.sleeping));
        back.check().unwrap();
        assert_eq!(back.order(back.active_space), s.order(s.active_space));
    }

    #[test]
    fn new_tab_inside_island() {
        let mut s = s();
        let a = s.open_tab("https://a.vn/", None, true);
        let b = s.open_tab("https://b.vn/", None, true);
        let isl = s.group(&[a, b], "Đọc").unwrap();
        let c = s.open_in_island("https://c.vn/", isl, true).unwrap();
        assert_eq!(s.island_info(isl).unwrap().1, 3);
        assert_eq!(s.active_tab(), Some(c));
        s.check().unwrap();
    }

    #[test]
    fn apply_import_builds_spaces_and_islands() {
        use crate::import::{IItem, ISpace, Imported, Link};
        let l = |t: &str| Link { title: t.into(), url: format!("https://{t}.vn/") };
        let imp = Imported {
            source: "Arc".into(),
            spaces: vec![ISpace {
                name: "Công việc".into(),
                icon: "💼".into(),
                pinned: vec![l("gmail")],
                items: vec![IItem::Folder { name: "Hồ sơ".into(), tabs: vec![l("a"), l("b")] }, IItem::Tab(l("c"))],
            }],
            ..Default::default()
        };
        let mut s = s();
        let sum = s.apply_import(&imp);
        assert_eq!(sum, ImportSummary { spaces: 1, tabs: 4, islands: 1, bookmarks: 0, history: 0 });
        let sp = s.spaces.last().unwrap();
        assert_eq!(sp.name, "Arc · Công việc");
        assert_eq!(sp.pinned.len(), 1);
        assert!(matches!(&sp.items[0], Item::Island(i) if i.name == "Hồ sơ" && i.tabs.len() == 2));
        assert!(s.tabs.values().all(|t| t.sleeping));
        s.check().unwrap();
    }

    #[test]
    fn archive_skips_pinned_and_visible() {
        let mut s = s();
        let a = s.open_tab("https://a.com", None, true);
        let b = s.open_tab("https://b.com", None, false);
        let c = s.open_tab("https://c.com", None, false);
        s.pin(c, true);
        for t in [a, b, c] {
            s.tabs.get_mut(&t).unwrap().last_active = 10;
        }
        assert_eq!(s.archive_idle(100, &[a], 1000), vec![b]);
        assert_eq!(s.archived[0].url, "https://b.com");
        s.check().unwrap();
    }

    #[test]
    fn archive_never_keeps_private_tabs() {
        let mut s = s();
        let normal = s.active_space;
        let id = s.add_space("Riêng tư", "private", "violet");
        s.space_mut(id).unwrap().profile = "private".into();
        s.active_space = id;
        let secret = s.open_tab("https://secret.example", None, true);
        s.active_space = normal;
        let plain = s.open_tab("https://plain.example", None, true);
        for t in [secret, plain] {
            s.tabs.get_mut(&t).unwrap().last_active = 10;
        }
        assert_eq!(s.archive_idle(100, &[], 1000), vec![plain]);
        assert!(s.tabs.contains_key(&secret));
        let saved = serde_json::to_string(&s.without_private()).unwrap();
        assert!(!saved.contains("secret.example"));
        s.check().unwrap();
    }

    #[test]
    fn private_space_not_saved() {
        let mut s = s();
        let id = s.add_space("Riêng tư", "private", "violet");
        s.space_mut(id).unwrap().profile = "private".into();
        s.active_space = id;
        let t = s.open_tab("https://example.com/", None, true);
        assert_eq!(s.profile_of(t), "private");
        let saved = s.without_private();
        assert!(saved.spaces.iter().all(|x| x.profile != "private"));
        assert!(!saved.tabs.contains_key(&t));
    }

    #[test]
    fn move_island_and_undo_space() {
        let mut s = Session::default();
        let a = s.active_space;
        let b = s.add_space("B", "work", "blue");
        let t1 = s.open_tab("https://a.example/", None, true);
        let t2 = s.open_tab("https://b.example/", None, true);
        s.active_space = a;
        let isl = s.group(&[t1, t2], "Đảo").unwrap();
        let moved = s.move_island(isl, b);
        assert_eq!(moved.len(), 2);
        assert_eq!(s.space_of(t1), Some(b));
        let n = s.spaces.len();
        let (pos, sp, tabs) = s.take_space(b).unwrap();
        assert_eq!(s.spaces.len(), n - 1);
        assert!(s.tabs.get(&t1).is_none());
        s.restore_space(pos, sp, tabs);
        assert_eq!(s.space_of(t2), Some(b));
        s.move_space(b, 0);
        assert_eq!(s.spaces[0].id, b);
    }

    /// Danh sách của không gian đang mở, đảo viết là [a b].
    fn shape(s: &Session) -> String {
        s.current()
            .items
            .iter()
            .map(|i| match i {
                Item::Tab { id } => id.to_string(),
                Item::Island(i) => format!("[{}]", i.tabs.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(" ")),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn clear_and_undo_keep_places() {
        let mut s = Session::default();
        let t: Vec<TabId> = (0..6).map(|i| s.open_tab(&format!("https://a{i}.vn/"), None, true)).collect();
        let isl = s.group(&[t[2], t[3]], "Đảo").unwrap();
        s.activate(t[4]);
        let before = shape(&s);
        let c = s.clear_loose().unwrap();
        assert_eq!(c.tabs.len(), 4);
        assert_eq!(shape(&s), format!("[{} {}]", t[2], t[3]).replace("  ", " "));
        assert_eq!(s.closed.len(), 4);
        // Chưa làm gì thêm: về y như cũ, tab đang xem cũng vậy, và không còn trong danh sách "vừa đóng".
        let mut a = s.clone();
        assert!(a.undo_clear(c.clone()));
        assert_eq!(shape(&a), before);
        assert_eq!(a.active_tab(), Some(t[4]));
        assert!(a.closed.is_empty());
        assert!(a.tabs[&t[0]].sleeping);
        // Mở thêm một tab rồi mới hoàn tác: tab mới vẫn còn, thứ tự các tab cũ không đổi.
        let mut b = s.clone();
        let n = b.open_tab("https://moi.vn/", None, true);
        assert!(b.undo_clear(c.clone()));
        let left: Vec<String> = shape(&b).replace(['[', ']'], "").split(' ').filter(|x| *x != n.to_string()).map(String::from).collect();
        assert_eq!(left.join(" "), before.replace(['[', ']'], ""));
        assert!(b.tabs.contains_key(&n));
        // Đảo tan trong lúc đó: không mất tab nào.
        let mut d = s.clone();
        d.ungroup(isl);
        assert!(d.undo_clear(c.clone()));
        assert_eq!(d.order(d.active_space).len(), 6);
        // Không gian đã xoá: thôi, không lỗi.
        let sp = s.active_space;
        s.remove_space(sp);
        assert!(!s.undo_clear(c));
        // Không có tab lẻ thì không có gì để dọn.
        let mut e = Session::default();
        assert!(e.clear_loose().is_none());
    }

    #[test]
    fn remove_space_keeps_one() {
        let mut s = s();
        let first = s.spaces[0].id;
        let second = s.spaces[1].id;
        s.remove_space(second);
        assert_eq!(s.spaces.len(), 1);
        assert!(s.remove_space(first).is_empty());
        assert_eq!(s.spaces.len(), 1);
    }

    #[test]
    fn cap_awake_tabs() {
        let mut s = Session::default();
        let ids: Vec<TabId> = (0..5).map(|i| s.open_tab(&format!("https://a{i}.vn/"), None, true)).collect();
        for (i, id) in ids.iter().enumerate() {
            let t = s.tabs.get_mut(id).unwrap();
            t.sleeping = false;
            t.last_active = 100 + i as u64;
        }
        s.tabs.get_mut(&ids[1]).unwrap().audible = true;
        // Tab đang xem là tab cuối; giữ 3 tab thức: tab đang xem + 2 tab mới dùng nhất (bỏ qua tab đang phát nhạc).
        let over = s.over_cap(3, &[ids[4]]);
        assert_eq!(over, vec![ids[0]]);
        assert!(s.over_cap(0, &[ids[4]]).is_empty());
    }

    #[test]
    fn bookmarks_and_history_clear() {
        let mut s = Session::new();
        assert!(s.toggle_bookmark("https://a.vn/", "A"));
        assert!(s.is_bookmarked("https://a.vn/"));
        assert!(!s.toggle_bookmark("https://a.vn/", "A"));
        assert!(!s.is_bookmarked("https://a.vn/"));
        assert!(!s.toggle_bookmark("deskway://library", "Thư viện"));
        s.record_visit("https://a.vn/", "A");
        s.record_visit("https://b.vn/", "B");
        s.record_visit("deskway://settings", "Cài đặt");
        assert_eq!(s.history.len(), 2);
        s.history[0].last = 100;
        assert_eq!(s.clear_history_since(1000), 1);
        assert_eq!(s.history[0].url, "https://a.vn/");
        s.record_visit("https://c.vn/", "C");
        s.remove_history("https://a.vn/");
        assert_eq!(s.history.len(), 1);
        assert_eq!(s.clear_history_since(0), 1);
        assert!(s.history.is_empty());
    }
    #[test]
    fn private_tab_not_in_reopen_list() {
        let mut s = s();
        let id = s.add_space("Riêng tư", "private", "violet");
        s.space_mut(id).unwrap().profile = "private".into();
        s.active_space = id;
        let t = s.open_tab("https://vi-du.vn/", None, true);
        s.close_tab(t);
        assert!(s.closed.iter().all(|x| x.id != t));
        let saved = serde_json::to_string(&s.without_private()).unwrap();
        assert!(!saved.contains("vi-du.vn"));
    }

}