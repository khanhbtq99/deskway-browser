//! Nhập dữ liệu từ trình duyệt khác.
//!
//! - Opera One, Arc, Chrome, Edge, Brave, Vivaldi: nhân Chromium. Đọc `Bookmarks` (JSON),
//!   `History` (SQLite), danh sách tiện ích. Riêng Arc: đọc `StorableSidebar.json` để lấy
//!   không gian, thư mục (thành đảo tab) và tab ghim.
//! - Zen: nhân Firefox. Đọc `places.sqlite` (dấu trang, lịch sử), `zen-sessions.jsonlz4`
//!   hoặc `sessionstore-backups/recovery.jsonlz4` (không gian, tab, Essentials, thư mục).
//!
//! - Tab đang mở, tab ghim và nhóm tab (đảo tab của Opera) của các trình duyệt nhân
//!   Chromium: đọc file phiên `Sessions/Session_*` (xem snss.rs).
//!
//! Mật khẩu và cookie không đọc trực tiếp: chúng được mã hoá bằng khoá của Windows gắn với
//! từng trình duyệt, và Deskway không phá lớp mã hoá đó. Mật khẩu đi đường khác: xuất file
//! CSV ở trình duyệt cũ rồi nhập vào kho mật khẩu của Deskway (vault.rs).
//!
//! Mọi file nguồn được chép sang thư mục tạm trước khi đọc, và trình duyệt kia không bị
//! sửa gì. Trên Windows file lịch sử bị khoá khi trình duyệt kia đang mở: khi đó báo rõ
//! để người dùng đóng nó rồi nhập lại.

use crate::i18n::{format as trf, tr};
use crate::model::HistoryEntry;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub folder: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Link {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum IItem {
    Tab(Link),
    Folder { name: String, tabs: Vec<Link> },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct ISpace {
    pub name: String,
    pub icon: String,
    pub pinned: Vec<Link>,
    pub items: Vec<IItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Extension {
    pub id: String,
    pub name: String,
    /// Trang cài lại trên Cửa hàng Chrome (chỉ có với tiện ích Chrome).
    pub store_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Imported {
    pub source: String,
    pub spaces: Vec<ISpace>,
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<HistoryEntry>,
    pub extensions: Vec<Extension>,
    pub notes: Vec<String>,
    /// Từng phần đã thử nhập: tên phần, có được không, chi tiết (số lượng hoặc lý do).
    #[serde(default)]
    pub report: Vec<Part>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Part {
    pub what: String,
    pub ok: bool,
    pub detail: String,
}

impl Imported {
    fn part(&mut self, what: &str, ok: bool, detail: impl Into<String>) {
        self.report.push(Part { what: what.into(), ok, detail: detail.into() });
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Chromium,
    Arc,
    Zen,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// Thư mục hồ sơ (profile) của trình duyệt.
    pub profile: PathBuf,
    /// Arc: thư mục chứa StorableSidebar.json.
    #[serde(default)]
    pub extra: Option<PathBuf>,
}

// ---------------- Tìm trình duyệt đã cài ----------------

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_default()
}

/// Tìm các trình duyệt có dữ liệu trên máy này.
pub fn scan() -> Vec<Source> {
    let mut out = vec![];
    let local = dirs::data_local_dir().unwrap_or_default(); // %LOCALAPPDATA%
    let roaming = dirs::data_dir().unwrap_or_default(); // %APPDATA%
    let config = dirs::config_dir().unwrap_or_default(); // ~/.config trên Linux

    // Opera One / Opera GX (Windows lưu ở Roaming, Linux ở ~/.config/opera).
    for (id, name, dirs_) in [
        ("opera", "Opera One", vec![roaming.join("Opera Software/Opera Stable"), config.join("opera")]),
        ("opera-gx", "Opera GX", vec![roaming.join("Opera Software/Opera GX Stable")]),
    ] {
        for d in dirs_ {
            // Bản mới có thư mục Default bên trong.
            let p = if d.join("Default/Bookmarks").exists() || d.join("Default/History").exists() { d.join("Default") } else { d };
            if p.join("History").exists() || p.join("Bookmarks").exists() {
                out.push(Source { id: id.into(), name: name.into(), kind: Kind::Chromium, profile: p, extra: None });
                break;
            }
        }
    }

    // Arc trên Windows là ứng dụng Store: %LOCALAPPDATA%\Packages\TheBrowserCompany.Arc_*\LocalCache\Local\Arc
    let mut arc_roots = vec![home().join("Library/Application Support/Arc")];
    if let Ok(rd) = std::fs::read_dir(local.join("Packages")) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("TheBrowserCompany.Arc") {
                arc_roots.push(e.path().join("LocalCache/Local/Arc"));
            }
        }
    }
    for root in arc_roots {
        if root.join("StorableSidebar.json").exists() {
            let profile = root.join("User Data/Default");
            out.push(Source { id: "arc".into(), name: "Arc".into(), kind: Kind::Arc, profile, extra: Some(root) });
            break;
        }
    }

    // Zen: %APPDATA%\zen\Profiles\*, ~/.zen/*, ~/Library/Application Support/zen/Profiles/*
    for base in [roaming.join("zen/Profiles"), home().join(".zen"), home().join("Library/Application Support/zen/Profiles")] {
        if let Some(p) = newest_firefox_profile(&base) {
            out.push(Source { id: "zen".into(), name: "Zen".into(), kind: Kind::Zen, profile: p, extra: None });
            break;
        }
    }

    // Thêm các trình duyệt Chromium phổ biến.
    for (id, name, rel_win, rel_linux) in [
        ("chrome", "Google Chrome", "Google/Chrome/User Data/Default", "google-chrome/Default"),
        ("edge", "Microsoft Edge", "Microsoft/Edge/User Data/Default", "microsoft-edge/Default"),
        ("brave", "Brave", "BraveSoftware/Brave-Browser/User Data/Default", "BraveSoftware/Brave-Browser/Default"),
        ("vivaldi", "Vivaldi", "Vivaldi/User Data/Default", "vivaldi/Default"),
        ("coccoc", "Cốc Cốc", "CocCoc/Browser/User Data/Default", "coccoc/Default"),
    ] {
        for p in [local.join(rel_win), config.join(rel_linux)] {
            if p.join("History").exists() || p.join("Bookmarks").exists() {
                out.push(Source { id: id.into(), name: name.into(), kind: Kind::Chromium, profile: p, extra: None });
                break;
            }
        }
    }
    out
}

/// Hồ sơ Firefox/Zen dùng gần nhất (có places.sqlite mới nhất).
fn newest_firefox_profile(base: &Path) -> Option<PathBuf> {
    let rd = std::fs::read_dir(base).ok()?;
    rd.flatten()
        .map(|e| e.path())
        .filter(|p| p.join("places.sqlite").exists())
        .max_by_key(|p| std::fs::metadata(p.join("places.sqlite")).and_then(|m| m.modified()).ok())
}

// ---------------- Nhập ----------------

pub fn import(src: &Source) -> Imported {
    let mut r = Imported { source: src.name.clone(), ..Default::default() };
    if !src.profile.exists() {
        r.part(tr("Hồ sơ"), false, trf("không thấy thư mục {path}", &[("path", &src.profile.display().to_string())]));
        return r;
    }
    match src.kind {
        Kind::Chromium | Kind::Arc => {
            let bm = src.profile.join("Bookmarks");
            match chromium_bookmarks(&bm) {
                Ok(b) => {
                    r.part(tr("Dấu trang"), true, trf("{n} dấu trang", &[("n", &b.len().to_string())]));
                    r.bookmarks = b;
                }
                Err(e) if bm.exists() => r.part(tr("Dấu trang"), false, e),
                Err(_) => r.part(tr("Dấu trang"), true, tr("chưa có dấu trang nào")),
            }
            let hist = src.profile.join("History");
            match chromium_history(&hist) {
                Ok(h) => {
                    r.part(tr("Lịch sử"), true, trf("{n} trang hay vào", &[("n", &h.len().to_string())]));
                    r.history = h;
                }
                Err(e) if hist.exists() => r.part(tr("Lịch sử"), false, e),
                Err(_) => r.part(tr("Lịch sử"), true, tr("chưa có lịch sử")),
            }
            r.extensions = chromium_extensions(&src.profile);
            r.part(tr("Tiện ích"), true, trf("{n} tiện ích (cài lại bằng một cú bấm)", &[("n", &r.extensions.len().to_string())]));
            if src.kind == Kind::Arc {
                if let Some(root) = &src.extra {
                    match std::fs::read_to_string(root.join("StorableSidebar.json"))
                        .map_err(|e| e.to_string())
                        .and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()))
                    {
                        Ok(v) => {
                            r.spaces = arc_spaces(&v);
                            r.part(tr("Không gian và tab"), true, trf("{n} không gian", &[("n", &r.spaces.len().to_string())]));
                        }
                        Err(e) => r.part(tr("Không gian và tab"), false, trf("không đọc được thanh bên Arc: {e}", &[("e", &e.to_string())])),
                    }
                }
            } else {
                match chromium_session(&src.profile) {
                    Ok(spaces) => {
                        let tabs: usize = spaces.iter().map(|s| s.pinned.len() + s.items.iter().map(|i| match i { IItem::Tab(_) => 1, IItem::Folder { tabs, .. } => tabs.len() }).sum::<usize>()).sum();
                        let islands: usize = spaces.iter().map(|s| s.items.iter().filter(|i| matches!(i, IItem::Folder { .. })).count()).sum();
                        r.part(tr("Tab đang mở"), true, trf("{tabs} tab, {islands} đảo tab, {windows} cửa sổ", &[("tabs", &tabs.to_string()), ("islands", &islands.to_string()), ("windows", &spaces.len().to_string())]));
                        r.spaces = spaces;
                    }
                    Err(e) => r.part(tr("Tab đang mở"), false, e),
                }
                if src.id.starts_with("opera") {
                    r.notes.push(tr("Không gian làm việc (Workspaces) của Opera: chưa đọc được, tab của mọi không gian được gom theo cửa sổ.").into());
                }
            }
        }
        Kind::Zen => {
            match firefox_places(&src.profile.join("places.sqlite")) {
                Ok((b, h)) => {
                    r.part(tr("Dấu trang"), true, trf("{n} dấu trang", &[("n", &b.len().to_string())]));
                    r.part(tr("Lịch sử"), true, trf("{n} trang hay vào", &[("n", &h.len().to_string())]));
                    r.bookmarks = b;
                    r.history = h;
                }
                Err(e) => r.part(tr("Dấu trang và lịch sử"), false, e),
            }
            let sessions = src.profile.join("zen-sessions.jsonlz4");
            let recovery = src.profile.join("sessionstore-backups/recovery.jsonlz4");
            let previous = src.profile.join("sessionstore.jsonlz4");
            let session = [sessions, recovery, previous].into_iter().find_map(|p| read_mozlz4(&p).ok());
            match session {
                Some(v) => {
                    r.spaces = zen_spaces(&v);
                    r.part(tr("Không gian và tab"), true, trf("{n} không gian", &[("n", &r.spaces.len().to_string())]));
                }
                None => r.part(tr("Không gian và tab"), false, tr("không tìm thấy phiên Zen")),
            }
            r.extensions = firefox_extensions(&src.profile);
            r.part(tr("Tiện ích"), true, trf("{n} tiện ích Firefox (tìm bản Chrome cùng tên)", &[("n", &r.extensions.len().to_string())]));
        }
    }
    r.part(tr("Mật khẩu"), false, tr("không đọc thẳng được vì được mã hoá; nhập bằng file CSV ở mục Mật khẩu bên dưới"));
    r.part(tr("Cookie và phiên đăng nhập"), false, tr("được mã hoá theo máy, cần đăng nhập lại các trang"));
    r
}

/// Tab đang mở của trình duyệt nhân Chromium, mỗi cửa sổ thành một không gian.
pub fn chromium_session(profile: &Path) -> Result<Vec<ISpace>, String> {
    let Some(path) = crate::snss::newest_session(profile) else {
        return Err(tr("không thấy file phiên").into());
    };
    let data = read_shared(&path).map_err(|e| explain(&e))?;
    let windows = crate::snss::parse(&data)?;
    let mut out = vec![];
    for (n, w) in windows.iter().enumerate() {
        let mut sp = ISpace { name: trf("Cửa sổ {n}", &[("n", &(n + 1).to_string())]), icon: "folder".into(), ..Default::default() };
        for t in &w.tabs {
            let l = Link { title: t.title.clone(), url: t.url.clone() };
            if t.pinned {
                sp.pinned.push(l);
                continue;
            }
            match &t.group {
                Some(g) => match sp.items.iter_mut().rev().find_map(|i| match i {
                    IItem::Folder { name, tabs } if name == g => Some(tabs),
                    _ => None,
                }) {
                    Some(tabs) => tabs.push(l),
                    None => sp.items.push(IItem::Folder { name: g.clone(), tabs: vec![l] }),
                },
                None => sp.items.push(IItem::Tab(l)),
            }
        }
        out.push(sp);
    }
    Ok(out)
}

/// Đọc file mà trình duyệt kia có thể đang mở (trên Windows phải cho phép chia sẻ ghi).
fn read_shared(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.share_mode(7); // FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
    }
    let mut v = vec![];
    o.open(path)?.read_to_end(&mut v)?;
    Ok(v)
}

/// Lỗi đọc file thành câu dễ hiểu.
fn explain(e: &std::io::Error) -> String {
    match e.raw_os_error() {
        // ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION trên Windows.
        Some(32) | Some(33) => tr("trình duyệt kia đang mở và khoá file này; đóng hẳn nó rồi bấm Nhập lại").into(),
        _ if e.kind() == std::io::ErrorKind::NotFound => tr("không thấy file").into(),
        _ if e.kind() == std::io::ErrorKind::PermissionDenied => tr("không có quyền đọc file").into(),
        _ => e.to_string(),
    }
}

/// Bản sao chỉ thuộc một lần đọc. Không dùng lại WAL/SHM từ hồ sơ khác;
/// tự xoá cả thư mục (kể cả sidecar SQLite tạo thêm) khi đọc xong hoặc lỗi.
struct TempCopy {
    dir: PathBuf,
    path: PathBuf,
}

impl Drop for TempCopy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn sidecar(path: &Path, ext: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(ext);
    PathBuf::from(name)
}

/// Chép sang thư mục tạm để đọc (file SQLite của trình duyệt đang mở bị khoá).
fn temp_copy(path: &Path) -> std::io::Result<TempCopy> {
    use rand_core::RngCore;
    let file = path.file_name().ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    // Tạo mới nguyên tử, kể cả hai lần nhập chạy đồng thời hoặc PID được dùng lại.
    let dir = loop {
        let mut nonce = [0u8; 16];
        rand_core::OsRng.try_fill_bytes(&mut nonce).map_err(|e| std::io::Error::other(e.to_string()))?;
        let dir = std::env::temp_dir().join(format!("deskway-import-{}-{:032x}", std::process::id(), u128::from_le_bytes(nonce)));
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let copy = TempCopy { path: dir.join(file), dir };
    std::fs::write(&copy.path, read_shared(path)?)?;
    // WAL giữ dữ liệu mới nhất; SHM được SQLite tạo lại, không chép từ hồ sơ nguồn.
    for ext in ["-wal", "-journal"] {
        match read_shared(&sidecar(path, ext)) {
            Ok(b) => std::fs::write(sidecar(&copy.path, ext), b)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
    }
    Ok(copy)
}

/// Đóng SQLite trước khi xoá bản sao; trên Windows file đang mở không xoá được.
struct ImportDb {
    db: rusqlite::Connection,
    _copy: TempCopy,
}

impl std::ops::Deref for ImportDb {
    type Target = rusqlite::Connection;

    fn deref(&self) -> &Self::Target {
        &self.db
    }
}

fn open_ro(path: &Path) -> Result<ImportDb, String> {
    let copy = temp_copy(path).map_err(|e| explain(&e))?;
    let db = rusqlite::Connection::open_with_flags(&copy.path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e| e.to_string())?;
    Ok(ImportDb { db, _copy: copy })
}

pub fn chromium_bookmarks(path: &Path) -> Result<Vec<Bookmark>, String> {
    let bytes = read_shared(path).map_err(|e| explain(&e))?;
    let v: Value = serde_json::from_slice(&bytes).map_err(|e| trf("file dấu trang hỏng: {e}", &[("e", &e.to_string())]))?;
    let mut out = vec![];
    fn walk(node: &Value, folder: &str, out: &mut Vec<Bookmark>) {
        match node["type"].as_str() {
            Some("url") => {
                let url = node["url"].as_str().unwrap_or_default();
                if url.starts_with("http") {
                    out.push(Bookmark { title: node["name"].as_str().unwrap_or_default().into(), url: url.into(), folder: folder.into() });
                }
            }
            _ => {
                let name = node["name"].as_str().unwrap_or_default();
                let path = if folder.is_empty() { name.to_string() } else { format!("{folder} / {name}") };
                if let Some(ch) = node["children"].as_array() {
                    for c in ch {
                        walk(c, &path, out);
                    }
                }
            }
        }
    }
    if let Some(roots) = v["roots"].as_object() {
        for (key, node) in roots {
            if key == "custom_root" {
                // Opera: Speed Dial, tr("Chưa sắp xếp"), thư mục riêng và Thùng rác (bỏ qua thùng rác).
                if let Some(custom) = node.as_object() {
                    for (k, n) in custom {
                        if k != "trash" && n.is_object() {
                            let name = n["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(match k.as_str() {
                                "speedDial" => "Speed Dial",
                                "unsorted" => tr("Chưa sắp xếp"),
                                _ => "Opera",
                            });
                            let mut n = n.clone();
                            n["name"] = Value::String(name.into());
                            walk(&n, "", &mut out);
                        }
                    }
                }
            } else if node.is_object() {
                walk(node, "", &mut out);
            }
        }
    }
    // Cùng một địa chỉ ở nhiều thư mục (vd. vừa Speed Dial vừa thanh dấu trang): giữ một.
    let mut seen = std::collections::HashSet::new();
    out.retain(|b| seen.insert(b.url.clone()));
    Ok(out)
}

/// Lịch sử Chromium: thời gian tính bằng micro giây từ 1601-01-01.
pub fn chromium_history(path: &Path) -> Result<Vec<HistoryEntry>, String> {
    let db = open_ro(path)?;
    let mut st = db
        .prepare("SELECT url, title, visit_count, last_visit_time FROM urls WHERE hidden = 0 ORDER BY visit_count DESC, last_visit_time DESC LIMIT 3000")
        .map_err(|e| e.to_string())?;
    let rows = st
        .query_map([], |r| {
            let t: i64 = r.get(3)?;
            Ok(HistoryEntry {
                url: r.get(0)?,
                title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                visits: r.get::<_, i64>(2)?.max(0) as u32,
                last: ((t / 1_000_000) - 11_644_473_600).max(0) as u64,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.flatten().filter(|h| h.url.starts_with("http")).collect())
}

/// Dấu trang và lịch sử Firefox/Zen trong places.sqlite.
pub fn firefox_places(path: &Path) -> Result<(Vec<Bookmark>, Vec<HistoryEntry>), String> {
    let db = open_ro(path)?;
    let mut bm = vec![];
    {
        let mut st = db
            .prepare(
                "SELECT COALESCE(b.title, p.title, ''), p.url, COALESCE(f.title, '')
                 FROM moz_bookmarks b JOIN moz_places p ON p.id = b.fk
                 LEFT JOIN moz_bookmarks f ON f.id = b.parent
                 WHERE b.type = 1 AND p.url LIKE 'http%'",
            )
            .map_err(|e| e.to_string())?;
        let rows = st
            .query_map([], |r| Ok(Bookmark { title: r.get(0)?, url: r.get(1)?, folder: r.get(2)? }))
            .map_err(|e| e.to_string())?;
        bm.extend(rows.flatten());
    }
    let mut hist = vec![];
    {
        let mut st = db
            .prepare(
                "SELECT url, COALESCE(title, ''), visit_count, COALESCE(last_visit_date, 0) FROM moz_places
                 WHERE visit_count > 0 AND url LIKE 'http%' ORDER BY visit_count DESC, last_visit_date DESC LIMIT 3000",
            )
            .map_err(|e| e.to_string())?;
        let rows = st
            .query_map([], |r| {
                Ok(HistoryEntry {
                    url: r.get(0)?,
                    title: r.get(1)?,
                    visits: r.get::<_, i64>(2)?.max(0) as u32,
                    last: (r.get::<_, i64>(3)? / 1_000_000).max(0) as u64,
                })
            })
            .map_err(|e| e.to_string())?;
        hist.extend(rows.flatten());
    }
    Ok((bm, hist))
}

fn chromium_extensions(profile: &Path) -> Vec<Extension> {
    let mut out = vec![];
    let Ok(rd) = std::fs::read_dir(profile.join("Extensions")) else { return out };
    for e in rd.flatten() {
        let id = e.file_name().to_string_lossy().to_string();
        if id.len() != 32 || id == "temp" {
            continue;
        }
        // Lấy tên từ manifest của phiên bản mới nhất.
        let mut name = String::new();
        if let Ok(vers) = std::fs::read_dir(e.path()) {
            if let Some(v) = vers.flatten().map(|x| x.path()).max() {
                if let Ok(m) = std::fs::read_to_string(v.join("manifest.json")) {
                    if let Ok(j) = serde_json::from_str::<Value>(m.trim_start_matches('\u{feff}')) {
                        name = j["name"].as_str().unwrap_or_default().to_string();
                        if name.starts_with("__MSG_") {
                            name = j["short_name"].as_str().unwrap_or(&id).to_string();
                        }
                    }
                }
            }
        }
        if name.is_empty() || name.starts_with("__MSG_") {
            name = id.clone();
        }
        out.push(Extension { store_url: format!("https://chromewebstore.google.com/detail/{id}"), id, name });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Installed {
    pub id: String,
    pub name: String,
    /// Trang popup (action.default_popup), rỗng nếu tiện ích không có.
    pub popup: String,
    /// Biểu tượng (file:// tới ảnh trong thư mục tiện ích), rỗng nếu không có.
    #[serde(default)]
    pub icon: String,
    /// Đang bật (theo trạng thái Chromium lưu trong Preferences/Secure Preferences).
    #[serde(default)]
    pub enabled: bool,
    /// Được ghim lên thanh (Deskway tự giữ danh sách; lần đầu lấy theo danh sách ghim của Chromium).
    #[serde(default)]
    pub pinned: bool,
}

/// Trạng thái tiện ích Chromium lưu trong hồ sơ: (id -> đang bật), danh sách ghim.
/// Chromium giữ `extensions.settings` trong Secure Preferences (bản mới) hoặc Preferences (bản cũ);
/// thư mục Extensions có thể còn bản cũ của tiện ích đã gỡ, nên chỉ tính id có trong settings.
pub fn extension_states(profile: &Path) -> Option<(std::collections::HashMap<String, bool>, Vec<String>)> {
    let mut states = std::collections::HashMap::new();
    let mut pinned: Vec<String> = vec![];
    let mut found = false;
    for f in ["Secure Preferences", "Preferences"] {
        let Ok(t) = std::fs::read_to_string(profile.join(f)) else { continue };
        let Ok(j) = serde_json::from_str::<Value>(&t) else { continue };
        if let Some(obj) = j["extensions"]["settings"].as_object() {
            found = true;
            for (id, v) in obj {
                if id.len() != 32 || states.contains_key(id) {
                    continue;
                }
                // Tiện ích bị tắt: state = 0 (bản cũ) hoặc có lý do tắt (disable_reasons là số khác 0 hoặc mảng khác rỗng).
                let reasons = &v["disable_reasons"];
                let off_reason = reasons.as_u64().map(|n| n != 0).unwrap_or(false) || reasons.as_array().map(|a| !a.is_empty()).unwrap_or(false);
                let off_state = v["state"].as_i64() == Some(0);
                // Mục còn lại sau khi gỡ (chưa dọn) không có manifest/đường dẫn: coi là không cài.
                if v["path"].is_null() && v["manifest"].is_null() && v["location"].is_null() {
                    continue;
                }
                states.insert(id.clone(), !(off_reason || off_state));
            }
        }
        if let Some(a) = j["extensions"]["pinned_extensions"].as_array() {
            for x in a.iter().filter_map(|x| x.as_str()) {
                if !pinned.iter().any(|p| p == x) {
                    pinned.push(x.to_string());
                }
            }
        }
    }
    found.then_some((states, pinned))
}

/// Manifest Chrome có thể dùng __MSG_key__ thay vì tên thật. Chỉ đọc tệp thông điệp trong
/// thư mục locale hợp lệ của bản tiện ích; không đi theo đường dẫn từ manifest.
fn extension_display_name(ver: &Path, manifest: &Value, id: &str) -> String {
    let valid_locale = |s: &str| !s.is_empty() && s.len() <= 32
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let resolve = |name: &str| -> Option<String> {
        if name.trim().is_empty() { return None; }
        if !name.starts_with("__MSG_") { return Some(name.to_string()); }
        let key = name.strip_prefix("__MSG_")?.strip_suffix("__")?;
        let default = manifest["default_locale"].as_str().unwrap_or("");
        for locale in [default, "en", "en_US"] {
            if !valid_locale(locale) { continue; }
            let path = ver.join("_locales").join(locale).join("messages.json");
            let (Ok(root), Ok(path)) = (ver.canonicalize(), path.canonicalize()) else { continue };
            if !path.starts_with(root) { continue; }
            if !std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= 1024 * 1024) { continue; }
            let Ok(text) = std::fs::read_to_string(path) else { continue };
            let Ok(messages) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else { continue };
            if let Some(message) = messages.as_object().and_then(|m| m.iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key)).and_then(|(_, v)| v["message"].as_str()))
                .filter(|s| !s.trim().is_empty()) {
                return Some(message.to_string());
            }
        }
        None
    };
    ["name", "short_name"].iter().find_map(|k| manifest[*k].as_str().and_then(&resolve))
        .unwrap_or_else(|| id.to_string())
}

/// Tiện ích đã cài trong một hồ sơ Chromium (dùng cho chính Deskway).
pub fn installed_extensions(profile: &Path) -> Vec<Installed> {
    let mut out = vec![];
    let Ok(rd) = std::fs::read_dir(profile.join("Extensions")) else { return out };
    for e in rd.flatten() {
        let id = e.file_name().to_string_lossy().to_string();
        if id.len() != 32 {
            continue;
        }
        let Some(ver) = std::fs::read_dir(e.path()).ok().and_then(|v| v.flatten().map(|x| x.path()).max()) else { continue };
        let Ok(m) = std::fs::read_to_string(ver.join("manifest.json")) else { continue };
        let Ok(j) = serde_json::from_str::<Value>(m.trim_start_matches('\u{feff}')) else { continue };
        let name = extension_display_name(&ver, &j, &id);
        let popup = j["action"]["default_popup"]
            .as_str()
            .or(j["browser_action"]["default_popup"].as_str())
            .unwrap_or_default()
            .trim_start_matches('/')
            .to_string();
        // Biểu tượng: ảnh to nhất không quá 48 px, trong "icons" hoặc trong action.default_icon.
        let pick = |v: &Value| -> Option<String> {
            if let Some(s) = v.as_str() {
                return Some(s.to_string());
            }
            let obj = v.as_object()?;
            let mut sizes: Vec<(u32, &str)> = obj.iter().filter_map(|(k, x)| Some((k.parse().ok()?, x.as_str()?))).collect();
            sizes.sort();
            sizes.iter().rev().find(|(k, _)| *k <= 48).or(sizes.first()).map(|(_, p)| p.to_string())
        };
        let icon = pick(&j["action"]["default_icon"]).or_else(|| pick(&j["browser_action"]["default_icon"])).or_else(|| pick(&j["icons"]))
            .map(|p| ver.join(p.trim_start_matches('/')))
            .filter(|p| p.exists())
            .and_then(|p| url::Url::from_file_path(&p).ok())
            .map(|u| u.to_string())
            .unwrap_or_default();
        out.push(Installed { id, name, popup, icon, enabled: true, pinned: false });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    // Bật hay tắt, có thật sự còn cài, ghim hay không: theo Preferences của Chromium (nếu đọc được).
    if let Some((states, pins)) = extension_states(profile) {
        out.retain_mut(|e| match states.get(&e.id) {
            Some(on) => {
                e.enabled = *on;
                e.pinned = pins.iter().any(|p| *p == e.id);
                true
            }
            None => false,
        });
    }
    out
}

fn firefox_extensions(profile: &Path) -> Vec<Extension> {
    let Ok(t) = std::fs::read_to_string(profile.join("extensions.json")) else { return vec![] };
    let Ok(v) = serde_json::from_str::<Value>(&t) else { return vec![] };
    v["addons"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|x| x["type"] == "extension" && x["location"] == "app-profile")
                .map(|x| Extension {
                    id: x["id"].as_str().unwrap_or_default().into(),
                    name: x["defaultLocale"]["name"].as_str().unwrap_or_default().into(),
                    store_url: String::new(),
                })
                .collect()
        })
        .unwrap_or_default()
}

// ---------------- Arc ----------------

fn link_of(item: &Value) -> Option<Link> {
    let tab = &item["data"]["tab"];
    let url = tab["savedURL"].as_str()?;
    if url.is_empty() {
        return None;
    }
    let title = item["title"].as_str().filter(|s| !s.is_empty()).or(tab["savedTitle"].as_str()).unwrap_or(url);
    Some(Link { title: title.into(), url: url.into() })
}

/// Đọc StorableSidebar.json của Arc: không gian → thư mục → tab.
pub fn arc_spaces(v: &Value) -> Vec<ISpace> {
    let Some(containers) = v["sidebar"]["containers"].as_array() else { return vec![] };
    // Khối dữ liệu chính nằm ngay sau khối có khoá "global".
    let Some(c) = containers.iter().position(|c| c.get("global").is_some()).and_then(|i| containers.get(i + 1)) else {
        return vec![];
    };
    let items: std::collections::HashMap<String, &Value> = c["items"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| Some((x["id"].as_str()?.to_string(), x))).collect())
        .unwrap_or_default();
    let children_of = |parent: &str| -> Vec<&Value> {
        // Giữ thứ tự theo childrenIds của cha nếu có.
        if let Some(p) = items.get(parent) {
            if let Some(ids) = p["childrenIds"].as_array() {
                return ids.iter().filter_map(|id| id.as_str().and_then(|s| items.get(s)).copied()).collect();
            }
        }
        items.values().copied().filter(|x| x["parentID"].as_str() == Some(parent)).collect()
    };
    fn collect_tabs<'a>(id: &str, children_of: &dyn Fn(&str) -> Vec<&'a Value>, out: &mut Vec<Link>) {
        for ch in children_of(id) {
            match link_of(ch) {
                Some(l) => out.push(l),
                None => collect_tabs(ch["id"].as_str().unwrap_or_default(), children_of, out),
            }
        }
    }
    let build = |container_id: &str| -> Vec<IItem> {
        let mut v = vec![];
        for ch in children_of(container_id) {
            if let Some(l) = link_of(ch) {
                v.push(IItem::Tab(l));
            } else {
                let mut tabs = vec![];
                collect_tabs(ch["id"].as_str().unwrap_or_default(), &children_of, &mut tabs);
                let name = ch["title"].as_str().unwrap_or(tr("Thư mục")).to_string();
                match tabs.len() {
                    0 => {}
                    1 => v.push(IItem::Tab(tabs.remove(0))),
                    _ => v.push(IItem::Folder { name, tabs }),
                }
            }
        }
        v
    };

    // Tab yêu thích (ô vuông trên cùng) dùng chung mọi không gian trong Arc.
    let mut favorites = vec![];
    if let Some(ids) = c["topAppsContainerIDs"].as_array() {
        for id in ids.iter().filter_map(|x| x.as_str()) {
            for ch in children_of(id) {
                if let Some(l) = link_of(ch) {
                    favorites.push(l);
                }
            }
        }
    }

    let mut out = vec![];
    let mut n = 1;
    for sp in c["spaces"].as_array().into_iter().flatten().filter(|x| x.is_object()) {
        let name = sp["title"].as_str().map(String::from).unwrap_or_else(|| {
            let s = format!("Arc {n}");
            n += 1;
            s
        });
        let icon = sp["customInfo"]["iconType"]["emoji_v2"]
            .as_str()
            .or(sp["customInfo"]["iconType"]["emoji"].as_str())
            .unwrap_or("🌈")
            .to_string();
        let ids = sp["newContainerIDs"].as_array().or(sp["containerIDs"].as_array());
        let (mut pinned_id, mut unpinned_id) = (None, None);
        if let Some(ids) = ids {
            for i in 0..ids.len() {
                let tag = &ids[i];
                let is = |k: &str| tag.get(k).is_some() || tag.as_str() == Some(k);
                let next = ids.get(i + 1).and_then(|x| x.as_str());
                if is("pinned") {
                    pinned_id = next;
                } else if is("unpinned") {
                    unpinned_id = next;
                }
            }
        }
        let mut space = ISpace { name, icon, ..Default::default() };
        // Tab ghim của Arc (phần trên dòng kẻ) giữ cấu trúc thư mục; tab chưa ghim nối sau.
        if let Some(id) = pinned_id {
            space.items.extend(build(id));
        }
        if let Some(id) = unpinned_id {
            space.items.extend(build(id));
        }
        if out.is_empty() {
            space.pinned = favorites.clone();
        }
        out.push(space);
    }
    out
}

// ---------------- Zen ----------------

/// Giải nén file .jsonlz4 của Firefox: "mozLz40\0" + độ dài (u32 LE) + khối LZ4.
pub fn read_mozlz4(path: &Path) -> Result<Value, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    decode_mozlz4(&data)
}

pub fn decode_mozlz4(data: &[u8]) -> Result<Value, String> {
    if data.len() < 12 || &data[..8] != b"mozLz40\0" {
        return Err(tr("không phải file mozlz4").into());
    }
    let size = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
    let raw = lz4_flex::block::decompress(&data[12..], size).map_err(|e| e.to_string())?;
    serde_json::from_slice(&raw).map_err(|e| e.to_string())
}

pub fn encode_mozlz4(v: &Value) -> Vec<u8> {
    let raw = serde_json::to_vec(v).unwrap();
    let mut out = b"mozLz40\0".to_vec();
    out.extend((raw.len() as u32).to_le_bytes());
    out.extend(lz4_flex::block::compress(&raw));
    out
}

fn zen_link(tab: &Value) -> Option<Link> {
    let entries = tab["entries"].as_array()?;
    let idx = tab["index"].as_u64().map(|i| i as usize).unwrap_or(entries.len()).clamp(1, entries.len().max(1));
    let e = entries.get(idx - 1)?;
    let url = e["url"].as_str()?;
    if !url.starts_with("http") {
        return None;
    }
    Some(Link { title: e["title"].as_str().unwrap_or(url).into(), url: url.into() })
}

/// Không gian, Essentials, thư mục và tab của Zen.
pub fn zen_spaces(v: &Value) -> Vec<ISpace> {
    // zen-sessions.jsonlz4 có {spaces, tabs, folders}; recovery.jsonlz4 có {windows:[{tabs, spaces?}]}.
    let mut tabs: Vec<&Value> = v["tabs"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let mut spaces_v: Vec<&Value> = v["spaces"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let mut folders_v: Vec<&Value> = v["folders"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    for w in v["windows"].as_array().into_iter().flatten() {
        tabs.extend(w["tabs"].as_array().into_iter().flatten());
        spaces_v.extend(w["spaces"].as_array().into_iter().flatten());
        folders_v.extend(w["folders"].as_array().into_iter().flatten().chain(w["groups"].as_array().into_iter().flatten()));
    }
    let ws_of = |t: &Value| -> String {
        t["zenWorkspace"]
            .as_str()
            .or(t["attributes"]["zen-workspace-id"].as_str())
            .unwrap_or_default()
            .to_string()
    };
    let mut order: Vec<String> = spaces_v.iter().filter_map(|s| s["uuid"].as_str().map(String::from)).collect();
    for t in &tabs {
        let w = ws_of(t);
        if !order.contains(&w) {
            order.push(w);
        }
    }
    let folder_name = |id: &str| -> Option<String> {
        folders_v.iter().find(|f| f["id"].as_str() == Some(id)).map(|f| f["name"].as_str().unwrap_or(tr("Thư mục")).to_string())
    };
    let mut essentials = vec![];
    let mut out = vec![];
    for (n, ws) in order.iter().enumerate() {
        let meta = spaces_v.iter().find(|s| s["uuid"].as_str() == Some(ws.as_str()));
        let mut sp = ISpace {
            name: meta.and_then(|m| m["name"].as_str()).map(String::from).unwrap_or_else(|| format!("Zen {}", n + 1)),
            icon: meta.and_then(|m| m["icon"].as_str()).filter(|i| i.chars().count() <= 2).unwrap_or("folder").to_string(),
            ..Default::default()
        };
        let mut folders: Vec<(String, Vec<Link>)> = vec![];
        for t in tabs.iter().filter(|t| ws_of(t) == *ws) {
            let Some(l) = zen_link(t) else { continue };
            if t["zenEssential"].as_bool() == Some(true) {
                if !essentials.contains(&l) {
                    essentials.push(l);
                }
                continue;
            }
            let group = t["groupId"].as_str().filter(|g| !g.is_empty());
            match group.and_then(|g| folder_name(g).map(|n| (g, n))) {
                Some((_, name)) => match folders.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, v)) => v.push(l),
                    None => {
                        folders.push((name.clone(), vec![l]));
                        sp.items.push(IItem::Folder { name, tabs: vec![] });
                    }
                },
                None => sp.items.push(IItem::Tab(l)),
            }
        }
        // Điền tab vào thư mục, thư mục 1 tab thành tab thường.
        sp.items = sp
            .items
            .into_iter()
            .filter_map(|it| match it {
                IItem::Folder { name, .. } => {
                    let tabs = folders.iter().find(|(n, _)| *n == name).map(|(_, v)| v.clone()).unwrap_or_default();
                    match tabs.len() {
                        0 => None,
                        1 => Some(IItem::Tab(tabs[0].clone())),
                        _ => Some(IItem::Folder { name, tabs }),
                    }
                }
                t => Some(t),
            })
            .collect();
        if !sp.items.is_empty() || meta.is_some() {
            out.push(sp);
        }
    }
    if let Some(first) = out.first_mut() {
        first.pinned = essentials;
    } else if !essentials.is_empty() {
        out.push(ISpace { name: "Zen".into(), icon: "folder".into(), pinned: essentials, items: vec![] });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_state_from_preferences() {
        let dir = std::env::temp_dir().join(format!("dw-ext-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ids = ["a".repeat(32), "b".repeat(32), "c".repeat(32), "d".repeat(32)];
        for (i, id) in ids.iter().enumerate() {
            let v = dir.join("Extensions").join(id).join("1.0");
            std::fs::create_dir_all(&v).unwrap();
            std::fs::write(v.join("manifest.json"), format!(r#"{{"name":"Ext {i}"}}"#)).unwrap();
        }
        // a: đang tắt (disable_reasons), b: bật chưa ghim, c: bật và ghim, d: thư mục sót lại sau khi gỡ.
        let sp = format!(
            r#"{{"extensions":{{"settings":{{"{a}":{{"location":1,"disable_reasons":[1]}},"{b}":{{"location":1,"state":1}},"{c}":{{"location":1}}}}}}}}"#,
            a = ids[0], b = ids[1], c = ids[2]
        );
        std::fs::write(dir.join("Secure Preferences"), sp).unwrap();
        std::fs::write(dir.join("Preferences"), format!(r#"{{"extensions":{{"pinned_extensions":["{}"]}}}}"#, ids[2])).unwrap();
        let l = installed_extensions(&dir);
        let get = |id: &str| l.iter().find(|e| e.id == id).map(|e| (e.enabled, e.pinned));
        assert_eq!(get(&ids[0]), Some((false, false)));
        assert_eq!(get(&ids[1]), Some((true, false)));
        assert_eq!(get(&ids[2]), Some((true, true)));
        assert_eq!(get(&ids[3]), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
    use serde_json::json;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dw-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn extension_names_resolve_manifest_messages() {
        let d = tmp("extension-locales");
        let ver = d.join("Extensions").join("e".repeat(32)).join("1.0");
        let locale = ver.join("_locales").join("vi");
        std::fs::create_dir_all(&locale).unwrap();
        std::fs::write(locale.join("messages.json"), json!({"extNAME":{"message":"Công cụ hữu ích"}}).to_string()).unwrap();
        let m = json!({"name":"__MSG_extName__","short_name":"Short","default_locale":"vi"});
        std::fs::write(ver.join("manifest.json"), m.to_string()).unwrap();
        assert_eq!(installed_extensions(&d)[0].name, "Công cụ hữu ích");
        assert_eq!(extension_display_name(&ver, &json!({"name":"__MSG_missing__","short_name":"Short","default_locale":"vi"}), "id"), "Short");
        assert_eq!(extension_display_name(&ver, &json!({"name":"__MSG_extName__","default_locale":"../vi"}), "id"), "id");
        assert_eq!(extension_display_name(&ver, &json!({"name":"Plain"}), "id"), "Plain");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn chromium_profile() {
        let d = tmp("chromium");
        std::fs::write(
            d.join("Bookmarks"),
            json!({"roots": {"bookmark_bar": {"type": "folder", "name": "Thanh dấu trang", "children": [
                {"type": "url", "name": "Deskmark", "url": "https://deskmark.cv/"},
                {"type": "folder", "name": "Công việc", "children": [{"type": "url", "name": "Cổng DVC", "url": "https://dichvucong.gov.vn/"}]},
                {"type": "url", "name": "lạ", "url": "javascript:alert(1)"}
            ]}, "other": {"type": "folder", "name": "Khác", "children": []},
            "custom_root": {
                "speedDial": {"type": "folder", "name": "", "children": [{"type": "url", "name": "Shopee", "url": "https://shopee.vn/"},
                    {"type": "url", "name": "Deskmark lặp", "url": "https://deskmark.cv/"}]},
                "trash": {"type": "folder", "name": "Thùng rác", "children": [{"type": "url", "name": "Đã xoá", "url": "https://xoa.vn/"}]}
            }}})
            .to_string(),
        )
        .unwrap();
        let db = rusqlite::Connection::open(d.join("History")).unwrap();
        db.execute_batch(
            "CREATE TABLE urls(id INTEGER PRIMARY KEY, url TEXT, title TEXT, visit_count INTEGER, typed_count INTEGER, last_visit_time INTEGER, hidden INTEGER);
             INSERT INTO urls VALUES(1,'https://vnexpress.net/','VnExpress',42,0,13380000000000000,0);
             INSERT INTO urls VALUES(2,'https://github.com/','GitHub',7,0,13380000000000000,0);",
        )
        .unwrap();
        drop(db);
        let ext = d.join("Extensions/cjpalhdlnbpafiamejdnhcphjbkeiagm/1.60.0_0");
        std::fs::create_dir_all(&ext).unwrap();
        std::fs::write(ext.join("manifest.json"), r#"{"name":"uBlock Origin","version":"1.60.0"}"#).unwrap();

        std::fs::create_dir_all(d.join("Sessions")).unwrap();
        let snss = crate::snss::tests::Builder::new()
            .tab(1, 1, 0, "https://mail.google.com/", "Gmail")
            .pin(1)
            .tab(1, 2, 1, "https://vnexpress.net/", "VnExpress")
            .tab(1, 3, 2, "https://tuoitre.vn/", "Tuổi Trẻ")
            .group(2, 5, "Báo")
            .group(3, 5, "Báo")
            .tab(1, 4, 3, "https://github.com/", "GitHub")
            .bytes();
        std::fs::write(d.join("Sessions/Session_13380000000000000"), snss).unwrap();

        let r = import(&Source { id: "opera".into(), name: "Opera One".into(), kind: Kind::Chromium, profile: d.clone(), extra: None });
        assert_eq!(r.bookmarks.len(), 3, "{:?}", r.bookmarks);
        assert_eq!(r.bookmarks[1].folder, "Thanh dấu trang / Công việc");
        assert!(r.bookmarks.iter().any(|b| b.folder == "Speed Dial" && b.title == "Shopee"));
        assert!(!r.bookmarks.iter().any(|b| b.url.contains("xoa.vn")), "bỏ qua thùng rác");
        assert_eq!(r.spaces.len(), 1);
        assert_eq!(r.spaces[0].pinned[0].title, "Gmail");
        assert!(matches!(&r.spaces[0].items[0], IItem::Folder { name, tabs } if name == "Báo" && tabs.len() == 2));
        assert!(matches!(&r.spaces[0].items[1], IItem::Tab(l) if l.title == "GitHub"));
        assert!(r.report.iter().any(|p| p.what == "Tab đang mở" && p.ok));
        assert!(r.report.iter().any(|p| p.what == "Mật khẩu" && !p.ok));
        assert_eq!(r.history[0].url, "https://vnexpress.net/");
        assert_eq!(r.history[0].visits, 42);
        assert!(r.history[0].last > 1_700_000_000);
        assert_eq!(r.extensions[0].name, "uBlock Origin");
        assert!(r.extensions[0].store_url.ends_with("cjpalhdlnbpafiamejdnhcphjbkeiagm"));
    }

    #[test]
    fn arc_sidebar() {
        let v = json!({"sidebar": {"containers": [
            {"global": {}},
            {"spaces": [
                "S1",
                {"id": "S1", "title": "Công việc", "customInfo": {"iconType": {"emoji_v2": "💼"}},
                 "newContainerIDs": [{"pinned": {}}, "P1", {"unpinned": {"_0": {"shouldUseCustomPinnedHeader": false}}}, "U1"]},
                "S2",
                {"id": "S2", "containerIDs": ["pinned", "P2", "unpinned", "U2"]}
            ],
             "topAppsContainerIDs": [{"default": true}, "TOP"],
             "items": [
                "TOP", {"id": "TOP", "childrenIds": ["F1"]},
                "F1", {"id": "F1", "parentID": "TOP", "data": {"tab": {"savedURL": "https://mail.google.com/", "savedTitle": "Gmail"}}},
                "P1", {"id": "P1", "childrenIds": ["D1", "T3"]},
                "D1", {"id": "D1", "parentID": "P1", "title": "Việc nhà", "childrenIds": ["T1", "T2"], "data": {"list": {}}},
                "T1", {"id": "T1", "parentID": "D1", "title": "Deskmark", "data": {"tab": {"savedURL": "https://deskmark.cv/", "savedTitle": "x"}}},
                "T2", {"id": "T2", "parentID": "D1", "data": {"tab": {"savedURL": "https://github.com/", "savedTitle": "GitHub"}}},
                "T3", {"id": "T3", "parentID": "P1", "data": {"tab": {"savedURL": "https://zalo.me/", "savedTitle": "Zalo"}}},
                "U1", {"id": "U1", "childrenIds": ["T4"]},
                "T4", {"id": "T4", "parentID": "U1", "data": {"tab": {"savedURL": "https://vnexpress.net/", "savedTitle": "VnExpress"}}},
                "U2", {"id": "U2", "childrenIds": []}
             ]}
        ]}});
        let s = arc_spaces(&v);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].name, "Công việc");
        assert_eq!(s[0].icon, "💼");
        assert_eq!(s[0].pinned[0].title, "Gmail");
        match &s[0].items[0] {
            IItem::Folder { name, tabs } => {
                assert_eq!(name, "Việc nhà");
                assert_eq!(tabs[0].title, "Deskmark");
                assert_eq!(tabs[1].title, "GitHub");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(s[0].items.len(), 3);
        assert_eq!(s[1].name, "Arc 1");
    }

    #[test]
    fn zen_profile() {
        let d = tmp("zen");
        let session = json!({
            "spaces": [{"uuid": "{a}", "name": "Cá nhân", "icon": "🏠"}, {"uuid": "{b}", "name": "Học"}],
            "folders": [{"id": "g1", "name": "Rust"}],
            "tabs": [
                {"entries": [{"url": "https://mail.google.com/", "title": "Gmail"}], "index": 1, "zenWorkspace": "{a}", "zenEssential": true},
                {"entries": [{"url": "https://a.vn/", "title": "A"}, {"url": "https://vnexpress.net/", "title": "VnExpress"}], "index": 2, "zenWorkspace": "{a}"},
                {"entries": [{"url": "https://docs.rs/", "title": "Docs.rs"}], "zenWorkspace": "{b}", "groupId": "g1"},
                {"entries": [{"url": "https://crates.io/", "title": "crates.io"}], "zenWorkspace": "{b}", "groupId": "g1"},
                {"entries": [{"url": "about:newtab"}], "zenWorkspace": "{b}"}
            ]
        });
        std::fs::write(d.join("zen-sessions.jsonlz4"), encode_mozlz4(&session)).unwrap();
        assert_eq!(read_mozlz4(&d.join("zen-sessions.jsonlz4")).unwrap(), session);
        let db = rusqlite::Connection::open(d.join("places.sqlite")).unwrap();
        db.execute_batch(
            "CREATE TABLE moz_places(id INTEGER PRIMARY KEY, url TEXT, title TEXT, visit_count INTEGER, last_visit_date INTEGER);
             CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER, parent INTEGER, title TEXT);
             INSERT INTO moz_places VALUES(1,'https://deskmark.cv/','Deskmark',5,1766000000000000);
             INSERT INTO moz_bookmarks VALUES(10,2,NULL,1,'Thanh công cụ');
             INSERT INTO moz_bookmarks VALUES(11,1,1,10,'Deskmark của tôi');",
        )
        .unwrap();
        drop(db);
        std::fs::write(
            d.join("extensions.json"),
            r#"{"addons":[{"id":"uBlock0@raymondhill.net","type":"extension","location":"app-profile","defaultLocale":{"name":"uBlock Origin"}},{"id":"x","type":"theme","location":"app-profile","defaultLocale":{"name":"Theme"}}]}"#,
        )
        .unwrap();

        let r = import(&Source { id: "zen".into(), name: "Zen".into(), kind: Kind::Zen, profile: d.clone(), extra: None });
        assert_eq!(r.bookmarks, vec![Bookmark { title: "Deskmark của tôi".into(), url: "https://deskmark.cv/".into(), folder: "Thanh công cụ".into() }]);
        assert_eq!(r.history[0].last, 1_766_000_000);
        assert_eq!(r.spaces.len(), 2);
        assert_eq!(r.spaces[0].name, "Cá nhân");
        assert_eq!(r.spaces[0].pinned[0].title, "Gmail");
        assert_eq!(r.spaces[0].items, vec![IItem::Tab(Link { title: "VnExpress".into(), url: "https://vnexpress.net/".into() })]);
        assert_eq!(r.spaces[1].icon, "folder");
        assert!(matches!(&r.spaces[1].items[0], IItem::Folder { name, tabs } if name == "Rust" && tabs.len() == 2));
        assert_eq!(r.extensions.len(), 1);
    }

    // Mẫu tự tạo, URL thuộc miền .test, không đụng hồ sơ trình duyệt thật.
    #[test]
    fn chromium_bookmarks_nested_unicode_dedup_and_invalid_file() {
        let d = tmp("bookmarks-fixture");
        let file = d.join("Bookmarks");
        let sample = include_str!("../tests/import/bookmarks.json");
        std::fs::write(&file, sample).unwrap();
        let b = chromium_bookmarks(&file).unwrap();
        assert_eq!(b.len(), 3);
        assert_eq!(b[0], Bookmark {
            title: "Từ điển tiếng Việt".into(),
            url: "https://dictionary.example.test/".into(),
            folder: "Dấu trang / Học tập / Tiếng Việt".into(),
        });
        assert_eq!(b[1].title, "Trang chủ");
        assert_eq!(b[2].folder, "Speed Dial");
        assert_eq!(b[2].title, "Đọc báo");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), sample);
        std::fs::write(&file, r#"{"roots":{}}"#).unwrap();
        assert!(chromium_bookmarks(&file).unwrap().is_empty());
        for invalid in ["", "{broken"] {
            std::fs::write(&file, invalid).unwrap();
            assert!(chromium_bookmarks(&file).unwrap_err().contains("file dấu trang hỏng"));
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn chromium_history_orders_filters_and_converts_epoch() {
        let d = tmp("history-fixture");
        // Mỗi bài dùng basename riêng vì open_ro chép theo tên file.
        let path = d.join("History-fixture-order");
        {
            let db = rusqlite::Connection::open(&path).unwrap();
            db.execute_batch(include_str!("../tests/import/chromium-history.sql")).unwrap();
        }
        let before = std::fs::read(&path).unwrap();
        let h = chromium_history(&path).unwrap();
        assert_eq!(h.len(), 3);
        assert_eq!(h[0].url, "https://recent.example.test/");
        assert_eq!(h[0].title, "");
        assert_eq!(h[0].last, 1_700_000_001);
        assert_eq!(h[1].title, "Học tiếng Việt");
        assert_eq!(h[1].visits, 5);
        assert_eq!(h[1].last, 1_700_000_000);
        assert_eq!((h[2].visits, h[2].last), (0, 0));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        {
            let db = rusqlite::Connection::open(&path).unwrap();
            db.execute("DELETE FROM urls", []).unwrap();
        }
        assert!(chromium_history(&path).unwrap().is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn firefox_places_bookmark_fallback_history_and_empty() {
        let d = tmp("places-fixture");
        let path = d.join("places-fixture.sqlite");
        {
            let db = rusqlite::Connection::open(&path).unwrap();
            db.execute_batch(include_str!("../tests/import/firefox-places.sql")).unwrap();
        }
        let before = std::fs::read(&path).unwrap();
        let (mut b, h) = firefox_places(&path).unwrap();
        b.sort_by(|a, b| a.url.cmp(&b.url));
        assert_eq!(b, vec![
            Bookmark { title: "Đọc sách".into(), url: "https://read.example.test/".into(), folder: "Thư mục học".into() },
            Bookmark { title: "Đọc sau".into(), url: "https://unused.example.test/".into(), folder: "Thư mục học".into() },
        ]);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].url, "https://new.example.test/");
        assert_eq!(h[0].last, 1_700_000_003);
        assert_eq!(h[1].title, "Đọc sách");
        assert_eq!(h[1].visits, 7);
        assert_eq!(std::fs::read(&path).unwrap(), before);
        {
            let db = rusqlite::Connection::open(&path).unwrap();
            db.execute_batch("DELETE FROM moz_bookmarks; DELETE FROM moz_places;").unwrap();
        }
        let (b, h) = firefox_places(&path).unwrap();
        assert!(b.is_empty() && h.is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn invalid_empty_and_missing_history_databases_are_errors() {
        let d = tmp("invalid-db");
        for (name, bytes) in [("empty", &b""[..]), ("corrupt", &b"not sqlite"[..])] {
            let c = d.join(format!("History-fixture-{name}"));
            let f = d.join(format!("places-fixture-{name}.sqlite"));
            std::fs::write(&c, bytes).unwrap();
            std::fs::write(&f, bytes).unwrap();
            assert!(chromium_history(&c).is_err());
            assert!(firefox_places(&f).is_err());
            assert_eq!(std::fs::read(&c).unwrap(), bytes);
            assert_eq!(std::fs::read(&f).unwrap(), bytes);
        }
        assert!(chromium_history(&d.join("missing-history")).is_err());
        assert!(firefox_places(&d.join("missing-places")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn arc_nested_folders_from_file_and_corrupt_report() {
        let d = tmp("arc-fixture");
        let profile = d.join("profile");
        std::fs::create_dir_all(&profile).unwrap();
        let path = d.join("StorableSidebar.json");
        std::fs::write(&path, include_str!("../tests/import/arc-sidebar.json")).unwrap();
        let src = Source { id: "arc".into(), name: "Arc".into(), kind: Kind::Arc, profile, extra: Some(d.clone()) };
        let r = import(&src);
        assert_eq!(r.spaces.len(), 1);
        assert_eq!(r.spaces[0].name, "Không gian học");
        assert_eq!(r.spaces[0].items, vec![
            IItem::Folder {
                name: "Tài liệu tiếng Việt".into(),
                tabs: vec![
                    Link { title: "Bài thứ hai".into(), url: "https://second.example.test/".into() },
                    Link { title: "Bài thứ nhất".into(), url: "https://first.example.test/".into() },
                ],
            },
            IItem::Tab(Link { title: "Đọc thêm".into(), url: "https://third.example.test/".into() }),
        ]);
        assert!(r.report.iter().any(|p| p.what == "Không gian và tab" && p.ok));
        for invalid in ["", "not json"] {
            std::fs::write(&path, invalid).unwrap();
            let r = import(&src);
            assert!(r.spaces.is_empty());
            assert!(r.report.iter().any(|p| p.what == "Không gian và tab" && !p.ok));
        }
        std::fs::write(&path, r#"{"sidebar":{"containers":[]}}"#).unwrap();
        let r = import(&src);
        assert!(r.spaces.is_empty());
        assert!(r.report.iter().any(|p| p.what == "Không gian và tab" && p.ok));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn session_mozlz4_empty_corrupt_and_unicode() {
        let d = tmp("mozlz4-fixture");
        let path = d.join("sessionstore.jsonlz4");
        let v = json!({"spaces": [{"uuid": "a", "name": "Không gian tiếng Việt"}], "tabs": []});
        std::fs::write(&path, encode_mozlz4(&v)).unwrap();
        assert_eq!(read_mozlz4(&path).unwrap(), v);
        assert_eq!(zen_spaces(&v)[0].name, "Không gian tiếng Việt");
        std::fs::write(&path, encode_mozlz4(&json!({}))).unwrap();
        assert!(zen_spaces(&read_mozlz4(&path).unwrap()).is_empty());
        for bytes in [&b""[..], &b"mozlz40\0"[..], &b"mozLz40\0\x08\0\0\0"[..]] {
            std::fs::write(&path, bytes).unwrap();
            assert!(read_mozlz4(&path).is_err());
        }
        let mut invalid_json = b"mozLz40\0".to_vec();
        invalid_json.extend(1u32.to_le_bytes());
        invalid_json.extend(lz4_flex::block::compress(b"{"));
        assert!(decode_mozlz4(&invalid_json).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn missing_or_corrupt_chromium_session_does_not_report_success() {
        let d = tmp("session-fixture");
        let path = d.join("Current Session");
        assert!(chromium_session(&d).is_err());
        for bytes in [&b""[..], &b"wrong"[..], &b"SNSS\x04\0\0\0"[..]] {
            std::fs::write(&path, bytes).unwrap();
            assert!(chromium_session(&d).is_err());
        }
        std::fs::write(&path, b"SNSS\x03\0\0\0").unwrap();
        assert!(chromium_session(&d).unwrap().is_empty());
        std::fs::write(&path, crate::snss::tests::Builder::new()
            .tab(1, 1, 0, "https://pin.example.test/", "Ghim tiếng Việt").pin(1)
            .tab(1, 2, 1, "https://read.example.test/", "Đọc sách")
            .bytes()).unwrap();
        let spaces = chromium_session(&d).unwrap();
        assert_eq!(spaces.len(), 1);
        assert_eq!(spaces[0].pinned[0].title, "Ghim tiếng Việt");
        assert!(matches!(&spaces[0].items[0], IItem::Tab(l) if l.title == "Đọc sách"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn temp_copy_should_not_reuse_sidecar_from_previous_profile() {
        let d = tmp("stale-wal");
        let first = d.join("first");
        let second = d.join("second");
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        let name = "History";
        std::fs::write(first.join(name), b"first").unwrap();
        std::fs::write(first.join(format!("{name}-wal")), b"old sidecar").unwrap();
        std::fs::write(first.join(format!("{name}-shm")), b"old index").unwrap();
        std::fs::write(second.join(name), b"second").unwrap();
        let copied = temp_copy(&first.join(name)).unwrap();
        assert_eq!(std::fs::read(sidecar(&copied.path, "-wal")).unwrap(), b"old sidecar");
        assert!(!sidecar(&copied.path, "-shm").exists());
        let next = temp_copy(&second.join(name)).unwrap();
        assert_ne!(next.dir, copied.dir);
        assert_eq!(std::fs::read(&next.path).unwrap(), b"second");
        assert!(!sidecar(&next.path, "-wal").exists());
        assert!(!sidecar(&next.path, "-shm").exists());
        let old_dir = copied.dir.clone();
        let next_dir = next.dir.clone();
        drop(copied);
        drop(next);
        assert!(!old_dir.exists());
        assert!(!next_dir.exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn imports_committed_wal_and_removes_temp_database_on_close() {
        let dir = tmp("live-wal");
        let path = dir.join("History");
        let source = rusqlite::Connection::open(&path).unwrap();
        source.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;
             CREATE TABLE urls(url TEXT, title TEXT, visit_count INTEGER, last_visit_time INTEGER, hidden INTEGER);
             INSERT INTO urls VALUES('https://wal.example.test/', 'Saved', 2, 13380000000000000, 0);"
        ).unwrap();
        assert!(sidecar(&path, "-wal").exists());
        let copied = open_ro(&path).unwrap();
        let temp_dir = copied._copy.dir.clone();
        let count: i32 = copied.query_row("SELECT count(*) FROM urls", [], |r| r.get(0)).unwrap();
        assert_eq!(count, 1);
        drop(copied);
        assert!(!temp_dir.exists());
        let history = chromium_history(&path).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].url, "https://wal.example.test/");
        assert!(sidecar(&path, "-wal").exists());
        drop(source);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
