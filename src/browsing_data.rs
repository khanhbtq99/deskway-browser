//! Xoá dữ liệu duyệt ở lần mở lại, trước khi CEF giữ các file.
//! Chỉ các mục được chọn và đường dẫn Chromium cố định trong hồ sơ Deskway.
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Cookies,
    Cache,
    SiteData,
}
impl Kind {
    fn marker(self) -> &'static str {
        match self {
            Self::Cookies => "clear-cookies",
            Self::Cache => "clear-cache",
            Self::SiteData => "clear-site-data", // tương thích dấu chờ của bản cũ
        }
    }
    fn paths(self) -> &'static [&'static str] {
        match self {
            Self::Cookies => &[
                "Network/Cookies", "Network/Cookies-journal", "Network/Cookies-wal", "Network/Cookies-shm",
                "Cookies", "Cookies-journal", "Cookies-wal", "Cookies-shm",
            ],
            Self::Cache => &["Cache", "Media Cache", "Code Cache"],
            Self::SiteData => &[
                "Local Storage", "IndexedDB", "Service Worker", "Session Storage", "File System",
                "WebStorage", "blob_storage", "shared_proto_db", "Storage", "databases",
                "SharedStorage", "SharedStorage-journal", "SharedStorage-wal", "SharedStorage-shm",
            ],
        }
    }
}

fn unsafe_path(m: &Metadata) -> bool {
    if m.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT (gồm junction/mount point, không chỉ symlink).
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    false
}

fn checked_metadata(p: &Path) -> io::Result<Option<Metadata>> {
    match fs::symlink_metadata(p) {
        Ok(m) if unsafe_path(&m) => Err(io::Error::new(ErrorKind::InvalidData, "link/reparse point")),
        Ok(m) => Ok(Some(m)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn directory(p: &Path) -> io::Result<bool> {
    match checked_metadata(p)? {
        Some(m) if m.is_dir() => Ok(true),
        Some(_) => Err(io::Error::new(ErrorKind::InvalidData, "not a directory")),
        None => Ok(false),
    }
}

fn regular_file(p: &Path) -> io::Result<bool> {
    match checked_metadata(p)? {
        Some(m) if m.is_file() => Ok(true),
        Some(_) => Err(io::Error::new(ErrorKind::InvalidData, "not a regular file")),
        None => Ok(false),
    }
}

// Chỉ tên thư mục do context_for tạo, kể cả không gian đã bỏ đăng nhập riêng hoặc chưa mở.
fn managed_name(name: &str) -> bool {
    name == "Default" || name.strip_prefix("Space-").is_some_and(|s| {
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}

pub fn queue(profile: &Path, kind: Kind) -> io::Result<()> {
    if !directory(profile)? {
        return Err(io::Error::new(ErrorKind::NotFound, "profile missing"));
    }
    let marker = profile.join(kind.marker());
    if regular_file(&marker)? {
        return Ok(());
    }
    // Sự hiện diện của file là dấu chờ; không ghi đè hoặc đi theo symlink.
    OpenOptions::new().write(true).create_new(true).open(marker)?.sync_all()
}

// Kiểm tra từng thành phần trước khi xoá; không bao giờ đi ra ngoài thư mục hồ sơ.
// std::fs::remove_dir_all không đi theo symlink ở các thư mục con.
fn remove_target(root: &Path, relative: &str, is_dir: bool) -> io::Result<()> {
    let mut p = root.to_path_buf();
    let mut parts = relative.split('/').peekable();
    while let Some(part) = parts.next() {
        p.push(part);
        if parts.peek().is_some() && !directory(&p)? {
            return Ok(());
        }
    }
    match checked_metadata(&p)? {
        Some(m) if is_dir && m.is_dir() => fs::remove_dir_all(p),
        Some(m) if !is_dir && m.is_file() => fs::remove_file(p),
        Some(_) => Err(io::Error::new(ErrorKind::InvalidData, "unsupported file type")),
        None => Ok(()),
    }
}

fn clear_kind(profile: &Path, kind: Kind) -> io::Result<()> {
    let marker = profile.join(kind.marker());
    if !regular_file(&marker)? {
        return Ok(());
    }
    let data = profile.join("User Data");
    if directory(&data)? {
        let mut failure = None;
        for entry in fs::read_dir(&data)? {
            let entry = entry?;
            let name = entry.file_name();
            if !name.to_str().is_some_and(managed_name) {
                continue;
            }
            let root = entry.path();
            match directory(&root) {
                Ok(true) => {
                    for target in kind.paths() {
                        let is_dir = match kind {
                            Kind::Cookies => false,
                            Kind::Cache => true,
                            Kind::SiteData => !target.starts_with("SharedStorage"),
                        };
                        if let Err(e) = remove_target(&root, target, is_dir) {
                            failure.get_or_insert(e);
                        }
                    }
                }
                Ok(false) => {}
                Err(e) => { failure.get_or_insert(e); }
            }
        }
        if let Some(e) = failure { return Err(e); }
    }
    // Không được xoá dấu chờ nếu có mục nào chưa xoá được.
    fs::remove_file(marker)
}

static FAILED: AtomicBool = AtomicBool::new(false);

pub fn apply_pending(profile: &Path) {
    for kind in [Kind::Cookies, Kind::Cache, Kind::SiteData] {
        if let Err(e) = clear_kind(profile, kind) {
            // Không ghi địa chỉ trang, cookie, hay đường dẫn hồ sơ vào log.
            eprintln!("[deskway-clear] {kind:?}: {:?}", e.kind());
            FAILED.store(true, Ordering::Relaxed);
        }
    }
}
pub fn take_failed() -> bool {
    FAILED.swap(false, Ordering::Relaxed)
}
fn pending(profile: &Path) -> bool {
    [Kind::Cookies, Kind::Cache, Kind::SiteData].iter().any(|k| fs::symlink_metadata(profile.join(k.marker())).is_ok())
}
pub fn mark_skipped(profile: &Path) {
    if pending(profile) {
        FAILED.store(true, Ordering::Relaxed);
    }
}

// Hai khoá theo hồ sơ: khoá startup chỉ giữ đến hết initialize; khoá use giữ suốt
// tiến trình browser. Nhờ vậy lần mở URL từ ngoài khi Deskway còn chạy không thể
// xoá dữ liệu CEF đang dùng, cũng không để tiến trình thứ hai bắt đầu giữa lúc dọn.
fn lock_file(path: PathBuf) -> io::Result<File> {
    regular_file(&path)?;
    OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)
}

fn try_lock(file: &File) -> io::Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(fs::TryLockError::WouldBlock) => Ok(false),
        Err(fs::TryLockError::Error(e)) => Err(e),
    }
}

pub struct StartupGuard {
    startup: File,
    use_file: File,
    owns_use: bool,
}
impl StartupGuard {
    pub fn acquire(profile: &Path) -> io::Result<Self> {
        if !directory(profile)? {
            return Err(io::Error::new(ErrorKind::NotFound, "profile missing"));
        }
        let startup = lock_file(profile.join("browsing-data-start.lock"))?;
        // Không chờ vô hạn nếu tiến trình đầu tiên kẹt ở initialize.
        for i in 0..=150 {
            if try_lock(&startup)? {
                let use_file = lock_file(profile.join("browsing-data-use.lock"))?;
                let mut owns_use = try_lock(&use_file)?;
                // Khởi động lại có thể được tiến trình cũ gọi ngay trước khi nó thoát.
                // Chỉ chờ ngắn khi có việc xoá đã hẹn, không làm chậm mở URL bình thường.
                if !owns_use && pending(profile) {
                    for _ in 0..10 {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        owns_use = try_lock(&use_file)?;
                        if owns_use { break; }
                    }
                }
                return Ok(Self { startup, use_file, owns_use });
            }
            if i != 150 {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        Err(io::Error::new(ErrorKind::WouldBlock, "browser startup in progress"))
    }

    pub fn can_clear(&self) -> bool {
        self.owns_use
    }

    pub fn initialized(self) -> Option<File> {
        // initialize thành công ngay sau khi tiến trình cũ thoát: vẫn phải nhận
        // khoá use cho vòng đời này, dù không còn có thể xoá trước CEF.
        let owned = self.owns_use || try_lock(&self.use_file).unwrap_or(false);
        drop(self.startup);
        owned.then_some(self.use_file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("dw-clear-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }
    fn put(root: &Path, path: &str) {
        let p = root.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"fixture").unwrap();
    }

    #[test]
    fn clear_selected_kind_across_default_and_unopened_profiles() {
        let root = fixture("selected");
        for p in ["Default", "Space-kg12", "Space-old-33", "Other"] {
            for relative in ["Network/Cookies", "Network/Cookies-wal", "Cookies-journal", "Cache/test",
                             "Local Storage/test", "Login Data", "History", "Bookmarks", "Preferences",
                             "Network/Network Persistent State"] {
                put(&root, &format!("User Data/{p}/{relative}"));
            }
        }
        put(&root, "vault.json");
        queue(&root, Kind::Cookies).unwrap();
        apply_pending(&root);
        assert!(!root.join("clear-cookies").exists());
        for p in ["Default", "Space-kg12", "Space-old-33"] {
            let d = root.join("User Data").join(p);
            assert!(!d.join("Network/Cookies").exists());
            assert!(!d.join("Network/Cookies-wal").exists());
            assert!(!d.join("Cookies-journal").exists());
            for keep in ["Cache/test", "Local Storage/test", "Login Data", "History", "Bookmarks", "Preferences",
                         "Network/Network Persistent State"] {
                assert!(d.join(keep).exists(), "{p}/{keep}");
            }
        }
        assert!(root.join("User Data/Other/Network/Cookies").exists());
        assert!(root.join("vault.json").exists());
        queue(&root, Kind::Cache).unwrap();
        // Dấu chờ từ bản cũ.
        put(&root, "clear-site-data");
        apply_pending(&root);
        for p in ["Default", "Space-kg12", "Space-old-33"] {
            let d = root.join("User Data").join(p);
            assert!(!d.join("Cache").exists());
            assert!(!d.join("Local Storage").exists());
            assert!(d.join("Login Data").exists() && d.join("History").exists());
        }
        assert!(!root.join("clear-site-data").exists());
        assert!(!root.join("clear-cache").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_layout_retains_marker_for_retry() {
        let root = fixture("failed");
        put(&root, "User Data/Space-kg12/Network");
        queue(&root, Kind::Cookies).unwrap();
        assert!(clear_kind(&root, Kind::Cookies).is_err());
        assert!(root.join("clear-cookies").exists());
        fs::remove_file(root.join("User Data/Space-kg12/Network")).unwrap();
        put(&root, "User Data/Space-kg12/Network/Cookies");
        clear_kind(&root, Kind::Cookies).unwrap();
        assert!(!root.join("clear-cookies").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn symlink_to_outside_not_followed() {
        let root = fixture("symlink");
        let outside = fixture("outside");
        put(&outside, "Cookies");
        fs::create_dir_all(root.join("User Data/Space-kg12")).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("User Data/Space-kg12/Network")).unwrap();
        queue(&root, Kind::Cookies).unwrap();
        assert!(clear_kind(&root, Kind::Cookies).is_err());
        assert!(outside.join("Cookies").exists() && root.join("clear-cookies").exists());
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }

    #[test]
    fn only_first_browser_may_clear() {
        let root = fixture("locks");
        let first = StartupGuard::acquire(&root).unwrap();
        assert!(first.can_clear());
        let running = first.initialized().unwrap();
        let second = StartupGuard::acquire(&root).unwrap();
        assert!(!second.can_clear());
        assert!(second.initialized().is_none());
        drop(running);
        assert!(StartupGuard::acquire(&root).unwrap().can_clear());
        fs::remove_dir_all(root).unwrap();
    }
}
