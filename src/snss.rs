//! Đọc file phiên của trình duyệt nhân Chromium (Opera One, Chrome, Edge, Brave, Vivaldi, Cốc Cốc).
//!
//! File `Sessions/Session_*` (bản cũ: `Current Session`) là chuỗi lệnh SNSS: mỗi lệnh có
//! độ dài 2 byte, mã lệnh 1 byte, rồi dữ liệu. Chạy lại các lệnh từ đầu đến cuối sẽ ra
//! danh sách cửa sổ, tab, trang đang mở của tab, tab ghim và nhóm tab (đảo tab của Opera
//! dựng trên nhóm tab của Chromium).
//!
//! Chỉ đọc, không sửa file nào. File phiên có mã hoá (phiên bản 2 và 4) thì bỏ qua.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

const SET_TAB_WINDOW: u8 = 0;
const SET_TAB_INDEX_IN_WINDOW: u8 = 2;
const UPDATE_TAB_NAVIGATION: u8 = 6;
const SET_SELECTED_NAVIGATION_INDEX: u8 = 7;
const SET_PINNED_STATE: u8 = 12;
const TAB_CLOSED: u8 = 16;
const WINDOW_CLOSED: u8 = 17;
const SET_TAB_GROUP: u8 = 25;
const SET_TAB_GROUP_METADATA2: u8 = 27;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct STab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
    /// Tên nhóm tab (đảo); None nếu tab không thuộc nhóm nào.
    pub group: Option<String>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SWindow {
    pub tabs: Vec<STab>,
}

#[derive(Default)]
struct Tab {
    window: i32,
    index: i32,
    pinned: bool,
    group: Option<(u64, u64)>,
    navs: BTreeMap<i32, (String, String)>,
    selected: Option<i32>,
}

/// Đọc dữ liệu kiểu base::Pickle (căn theo 4 byte).
struct Pickle<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Pickle<'a> {
    fn new(d: &'a [u8]) -> Option<Self> {
        // 4 byte đầu là độ dài phần dữ liệu.
        if d.len() < 4 {
            return None;
        }
        Some(Pickle { d, p: 4 })
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.p.checked_add(n)?;
        if end > self.d.len() {
            return None;
        }
        let s = &self.d[self.p..end];
        self.p = end + (4 - n % 4) % 4;
        Some(s)
    }
    fn int(&mut self) -> Option<i32> {
        self.take(4).map(|b| i32::from_le_bytes(b.try_into().unwrap()))
    }
    fn u64(&mut self) -> Option<u64> {
        self.take(8).map(|b| u64::from_le_bytes(b.try_into().unwrap()))
    }
    fn string(&mut self) -> Option<String> {
        let n = self.int()?;
        if n < 0 {
            return None;
        }
        self.take(n as usize).map(|b| String::from_utf8_lossy(b).into_owned())
    }
    fn string16(&mut self) -> Option<String> {
        let n = self.int()?;
        if n < 0 {
            return None;
        }
        let b = self.take(n as usize * 2)?;
        let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&u))
    }
}

fn i32_at(d: &[u8], at: usize) -> Option<i32> {
    d.get(at..at + 4).map(|b| i32::from_le_bytes(b.try_into().unwrap()))
}
fn u64_at(d: &[u8], at: usize) -> Option<u64> {
    d.get(at..at + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()))
}

/// Tìm file phiên mới nhất trong hồ sơ.
pub fn newest_session(profile: &Path) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    if let Ok(rd) = std::fs::read_dir(profile.join("Sessions")) {
        for e in rd.flatten() {
            if !e.file_name().to_string_lossy().starts_with("Session_") {
                continue;
            }
            let t = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            if best.as_ref().map(|(bt, _)| t > *bt).unwrap_or(true) {
                best = Some((t, e.path()));
            }
        }
    }
    best.map(|(_, p)| p).or_else(|| Some(profile.join("Current Session")).filter(|p| p.exists()))
}

/// Dựng lại các cửa sổ từ nội dung file phiên.
pub fn parse(data: &[u8]) -> Result<Vec<SWindow>, String> {
    if data.len() < 8 || &data[..4] != b"SNSS" {
        return Err("không phải file phiên của Chromium".into());
    }
    let version = i32_at(data, 4).unwrap_or(0);
    match version {
        1 | 3 => {}
        2 | 4 => return Err("file phiên được mã hoá, không đọc được".into()),
        v => return Err(format!("file phiên phiên bản lạ ({v})")),
    }
    let mut tabs: HashMap<i32, Tab> = HashMap::new();
    let mut closed_windows: HashSet<i32> = HashSet::new();
    let mut groups: HashMap<(u64, u64), String> = HashMap::new();
    let mut p = 8;
    while p + 3 <= data.len() {
        let size = u16::from_le_bytes([data[p], data[p + 1]]) as usize;
        if size == 0 || p + 2 + size > data.len() {
            break; // Lệnh cuối bị cắt dở (trình duyệt đang ghi): bỏ qua.
        }
        let id = data[p + 2];
        let d = &data[p + 3..p + 2 + size];
        p += 2 + size;
        match id {
            SET_TAB_WINDOW => {
                if let (Some(w), Some(t)) = (i32_at(d, 0), i32_at(d, 4)) {
                    tabs.entry(t).or_default().window = w;
                }
            }
            SET_TAB_INDEX_IN_WINDOW => {
                if let (Some(t), Some(i)) = (i32_at(d, 0), i32_at(d, 4)) {
                    tabs.entry(t).or_default().index = i;
                }
            }
            SET_SELECTED_NAVIGATION_INDEX => {
                if let (Some(t), Some(i)) = (i32_at(d, 0), i32_at(d, 4)) {
                    tabs.entry(t).or_default().selected = Some(i);
                }
            }
            SET_PINNED_STATE => {
                if let Some(t) = i32_at(d, 0) {
                    tabs.entry(t).or_default().pinned = d.get(4).copied().unwrap_or(0) != 0;
                }
            }
            UPDATE_TAB_NAVIGATION => {
                let Some(mut pk) = Pickle::new(d) else { continue };
                let (Some(t), Some(i), Some(url)) = (pk.int(), pk.int(), pk.string()) else { continue };
                let title = pk.string16().unwrap_or_default();
                tabs.entry(t).or_default().navs.insert(i, (url, title));
            }
            TAB_CLOSED => {
                if let Some(t) = i32_at(d, 0) {
                    tabs.remove(&t);
                }
            }
            WINDOW_CLOSED => {
                if let Some(w) = i32_at(d, 0) {
                    closed_windows.insert(w);
                }
            }
            SET_TAB_GROUP => {
                // tab_id (4 byte) + 4 byte đệm + token (2 x 8 byte) + có nhóm (1 byte).
                if let (Some(t), Some(hi), Some(lo)) = (i32_at(d, 0), u64_at(d, 8), u64_at(d, 16)) {
                    let has = d.get(24).copied().unwrap_or(0) != 0;
                    tabs.entry(t).or_default().group = has.then_some((hi, lo));
                }
            }
            SET_TAB_GROUP_METADATA2 => {
                let Some(mut pk) = Pickle::new(d) else { continue };
                if let (Some(hi), Some(lo)) = (pk.u64(), pk.u64()) {
                    groups.insert((hi, lo), pk.string16().unwrap_or_default());
                }
            }
            _ => {}
        }
    }

    let mut by_window: BTreeMap<i32, Vec<Tab>> = BTreeMap::new();
    for (_, t) in tabs {
        if closed_windows.contains(&t.window) || t.navs.is_empty() {
            continue;
        }
        by_window.entry(t.window).or_default().push(t);
    }
    let mut out = vec![];
    for (_, mut list) in by_window {
        list.sort_by_key(|t| t.index);
        let mut w = SWindow::default();
        for t in list {
            // Trang đang hiện của tab; nếu chỉ số không có thì lấy trang mới nhất.
            let nav = t.selected.and_then(|i| t.navs.get(&i)).or_else(|| t.navs.values().last());
            let Some((url, title)) = nav.cloned() else { continue };
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                continue;
            }
            let group = t.group.map(|g| groups.get(&g).cloned().filter(|n| !n.is_empty()).unwrap_or_else(|| "Đảo tab".into()));
            w.tabs.push(STab { url, title, pinned: t.pinned, group });
        }
        if !w.tabs.is_empty() {
            out.push(w);
        }
    }
    Ok(out)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Tạo file SNSS giả để thử (cũng dùng ở test của import.rs).
    pub struct Builder(Vec<u8>);

    fn pad(v: &mut Vec<u8>) {
        while v.len() % 4 != 0 {
            v.push(0);
        }
    }

    impl Builder {
        pub fn new() -> Self {
            let mut v = b"SNSS".to_vec();
            v.extend(3i32.to_le_bytes());
            Builder(v)
        }
        fn cmd(&mut self, id: u8, d: &[u8]) -> &mut Self {
            self.0.extend(((d.len() + 1) as u16).to_le_bytes());
            self.0.push(id);
            self.0.extend(d);
            self
        }
        fn pickle(body: Vec<u8>) -> Vec<u8> {
            let mut v = (body.len() as u32).to_le_bytes().to_vec();
            v.extend(body);
            v
        }
        pub fn tab(&mut self, window: i32, tab: i32, index: i32, url: &str, title: &str) -> &mut Self {
            let mut d = window.to_le_bytes().to_vec();
            d.extend(tab.to_le_bytes());
            self.cmd(SET_TAB_WINDOW, &d);
            let mut d = tab.to_le_bytes().to_vec();
            d.extend(index.to_le_bytes());
            self.cmd(SET_TAB_INDEX_IN_WINDOW, &d);
            let mut b = tab.to_le_bytes().to_vec();
            b.extend(0i32.to_le_bytes());
            b.extend((url.len() as i32).to_le_bytes());
            b.extend(url.as_bytes());
            pad(&mut b);
            let u: Vec<u16> = title.encode_utf16().collect();
            b.extend((u.len() as i32).to_le_bytes());
            for c in u {
                b.extend(c.to_le_bytes());
            }
            pad(&mut b);
            b.extend(0i32.to_le_bytes()); // trường tiếp theo, không dùng
            self.cmd(UPDATE_TAB_NAVIGATION, &Self::pickle(b));
            let mut d = tab.to_le_bytes().to_vec();
            d.extend(0i32.to_le_bytes());
            self.cmd(SET_SELECTED_NAVIGATION_INDEX, &d)
        }
        pub fn pin(&mut self, tab: i32) -> &mut Self {
            let mut d = tab.to_le_bytes().to_vec();
            d.extend([1, 0, 0, 0]);
            self.cmd(SET_PINNED_STATE, &d)
        }
        pub fn group(&mut self, tab: i32, g: u64, name: &str) -> &mut Self {
            let mut d = tab.to_le_bytes().to_vec();
            d.extend([0; 4]);
            d.extend(g.to_le_bytes());
            d.extend(7u64.to_le_bytes());
            d.extend([1, 0, 0, 0, 0, 0, 0, 0]);
            self.cmd(SET_TAB_GROUP, &d);
            let mut b = g.to_le_bytes().to_vec();
            b.extend(7u64.to_le_bytes());
            let u: Vec<u16> = name.encode_utf16().collect();
            b.extend((u.len() as i32).to_le_bytes());
            for c in u {
                b.extend(c.to_le_bytes());
            }
            pad(&mut b);
            b.extend(3u32.to_le_bytes());
            self.cmd(SET_TAB_GROUP_METADATA2, &Self::pickle(b))
        }
        pub fn close_tab(&mut self, tab: i32) -> &mut Self {
            let mut d = tab.to_le_bytes().to_vec();
            d.extend([0; 12]);
            self.cmd(TAB_CLOSED, &d)
        }
        pub fn bytes(&self) -> Vec<u8> {
            self.0.clone()
        }
    }

    #[test]
    fn replays_windows_tabs_pins_and_groups() {
        let data = Builder::new()
            .tab(1, 10, 0, "https://mail.google.com/", "Gmail")
            .pin(10)
            .tab(1, 11, 2, "https://vnexpress.net/", "VnExpress")
            .tab(1, 12, 1, "https://github.com/", "GitHub")
            .group(11, 99, "Đọc báo")
            .group(12, 99, "Đọc báo")
            .tab(1, 13, 3, "opera://startpage", "Trang khởi động")
            .tab(1, 14, 4, "https://old.example/", "Đã đóng")
            .close_tab(14)
            .tab(2, 20, 0, "https://deskmark.cv/", "Deskmark")
            .bytes();
        let w = parse(&data).unwrap();
        assert_eq!(w.len(), 2);
        let t = &w[0].tabs;
        assert_eq!(t.len(), 3, "{t:?}");
        assert_eq!(t[0].title, "Gmail");
        assert!(t[0].pinned);
        assert_eq!(t[1].url, "https://github.com/");
        assert_eq!(t[1].group.as_deref(), Some("Đọc báo"));
        assert_eq!(t[2].group.as_deref(), Some("Đọc báo"));
        assert_eq!(w[1].tabs[0].title, "Deskmark");
        // File bị cắt dở giữa chừng vẫn đọc được phần trước.
        let cut = &data[..data.len() - 5];
        assert_eq!(parse(cut).unwrap()[0].tabs.len(), 3);
        assert!(parse(b"SNSS\x02\0\0\0").is_err());
    }

    #[test]
    fn versions_and_empty_or_corrupt_headers() {
        for bytes in [&b""[..], &b"SNSS"[..], &b"XXXX\x03\0\0\0"[..]] {
            assert!(parse(bytes).unwrap_err().contains("không phải file phiên"));
        }
        for version in [1i32, 3] {
            let mut data = b"SNSS".to_vec();
            data.extend(version.to_le_bytes());
            assert!(parse(&data).unwrap().is_empty());
        }
        for version in [2i32, 4] {
            let mut data = b"SNSS".to_vec();
            data.extend(version.to_le_bytes());
            assert!(parse(&data).unwrap_err().contains("mã hoá"));
        }
        let mut data = b"SNSS".to_vec();
        data.extend(99i32.to_le_bytes());
        assert!(parse(&data).unwrap_err().contains("99"));
    }

    #[test]
    fn malformed_commands_do_not_discard_preceding_tabs() {
        let mut b = Builder::new();
        b.tab(1, 1, 0, "https://first.example.test/", "Tiếng Việt 🪴");
        // Lệnh hoàn chỉnh nhưng phần nội dung không đủ; mã lạ cũng bị bỏ qua.
        b.cmd(UPDATE_TAB_NAVIGATION, &[0; 8]);
        b.cmd(SET_TAB_WINDOW, &[1, 2]);
        b.cmd(255, &[1, 2, 3]);
        b.tab(1, 2, 1, "https://second.example.test/", "Đọc sách");
        let complete = b.bytes();
        let tabs = &parse(&complete).unwrap()[0].tabs;
        assert_eq!(tabs.len(), 2);
        assert_eq!(tabs[0].title, "Tiếng Việt 🪴");
        assert_eq!(tabs[1].title, "Đọc sách");
        for suffix in [&[0, 0, 5][..], &[99, 0, 6, 1][..], &[0xff][..]] {
            let mut data = complete.clone();
            data.extend(suffix);
            assert_eq!(parse(&data).unwrap()[0].tabs, *tabs);
        }
    }

    #[test]
    fn navigation_selected_index_and_fallback() {
        let mut b = Builder::new();
        b.tab(1, 1, 0, "https://first.example.test/", "Trang trước");
        let mut body = 1i32.to_le_bytes().to_vec();
        body.extend(2i32.to_le_bytes());
        let url = "https://second.example.test/";
        body.extend((url.len() as i32).to_le_bytes());
        body.extend(url.as_bytes());
        pad(&mut body);
        let u: Vec<u16> = "Trang sau".encode_utf16().collect();
        body.extend((u.len() as i32).to_le_bytes());
        for c in u { body.extend(c.to_le_bytes()); }
        pad(&mut body);
        b.cmd(UPDATE_TAB_NAVIGATION, &Builder::pickle(body));
        let mut selected = 1i32.to_le_bytes().to_vec();
        selected.extend(0i32.to_le_bytes());
        b.cmd(SET_SELECTED_NAVIGATION_INDEX, &selected);
        assert_eq!(parse(&b.bytes()).unwrap()[0].tabs[0].title, "Trang trước");
        // Chỉ số không còn tồn tại: lấy lượt điều hướng mới nhất.
        selected[4..8].copy_from_slice(&99i32.to_le_bytes());
        b.cmd(SET_SELECTED_NAVIGATION_INDEX, &selected);
        assert_eq!(parse(&b.bytes()).unwrap()[0].tabs[0].title, "Trang sau");
    }

    #[test]
    fn closed_window_and_removed_group_are_not_imported() {
        let mut b = Builder::new();
        b.tab(1, 1, 0, "https://closed.example.test/", "Đã đóng");
        b.tab(2, 2, 0, "https://open.example.test/", "Còn mở");
        b.group(2, 5, "Nhóm cũ");
        // Tắt nhóm trên tab bằng trường has = 0.
        let mut group = 2i32.to_le_bytes().to_vec();
        group.extend([0; 4]);
        group.extend(5u64.to_le_bytes());
        group.extend(7u64.to_le_bytes());
        group.extend([0; 8]);
        b.cmd(SET_TAB_GROUP, &group);
        b.cmd(WINDOW_CLOSED, &1i32.to_le_bytes());
        let w = parse(&b.bytes()).unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].tabs.len(), 1);
        assert_eq!(w[0].tabs[0].title, "Còn mở");
        assert_eq!(w[0].tabs[0].group, None);
    }

    #[test]
    fn newest_session_uses_modified_time_and_legacy_fallback() {
        let profile = std::env::temp_dir().join(format!("dw-snss-select-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&profile);
        std::fs::create_dir_all(profile.join("Sessions")).unwrap();
        assert!(newest_session(&profile).is_none());
        let legacy = profile.join("Current Session");
        std::fs::write(&legacy, b"legacy").unwrap();
        assert_eq!(newest_session(&profile), Some(legacy.clone()));
        let old = profile.join("Sessions/Session_999");
        let new = profile.join("Sessions/Session_001");
        let ignored = profile.join("Sessions/Tabs_999");
        for (file, secs) in [(&old, 1_700_000_000), (&new, 1_700_000_010), (&ignored, 1_700_000_020)] {
            let f = std::fs::File::create(file).unwrap();
            f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs)).unwrap();
        }
        assert_eq!(newest_session(&profile), Some(new));
        std::fs::remove_dir_all(profile.join("Sessions")).unwrap();
        assert_eq!(newest_session(&profile), Some(legacy));
        std::fs::remove_dir_all(profile).unwrap();
    }
}
