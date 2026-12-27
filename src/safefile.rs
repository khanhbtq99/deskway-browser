//! Đọc và ghi các file dữ liệu quan trọng (phiên tab, cài đặt, kho mật khẩu) sao cho file hỏng không làm mất dữ liệu:
//! - phân biệt file không có với file đọc không được;
//! - file đọc không được được để riêng (đổi tên `*.broken-<thời gian>`), không bao giờ bị ghi đè;
//! - giữ vài bản sao lưu tốt xoay vòng (`*.bak1` mới nhất, `*.bak2`, `*.bak3`), khôi phục từ bản mới nhất còn đọc được;
//! - ghi file mới vào file tạm, đẩy xuống đĩa (fsync) rồi mới đổi tên đè lên file cũ.
//! Mọi lần khôi phục hay để riêng file hỏng được ghi lại để báo người dùng.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// Số bản sao lưu giữ lại cho mỗi file.
pub const BACKUPS: usize = 3;
/// Bản sao lưu mới nhất chỉ thay sau khoảng này, để các lần lưu dồn dập không đẩy mất bản tốt cũ hơn.
const BACKUP_EVERY: Duration = Duration::from_secs(10 * 60);

static NOTICES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Lấy (và xoá) các thông báo về file hỏng hay đã khôi phục, để hiện cho người dùng.
pub fn take_notices() -> Vec<String> {
    std::mem::take(&mut *NOTICES.lock().unwrap())
}

fn notice(s: String) {
    eprintln!("[deskway-safefile] {s}");
    NOTICES.lock().unwrap().push(s);
}

pub fn backup_path(path: &Path, n: usize) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(format!(".bak{n}"));
    PathBuf::from(s)
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// Kết quả đọc một file dữ liệu.
#[derive(Debug, PartialEq)]
pub enum Loaded<T> {
    /// Chưa có file (lần chạy đầu): dùng mặc định là đúng.
    Missing,
    /// Đọc được bình thường.
    Ok(T),
    /// File chính hỏng, đã để riêng và khôi phục từ bản sao lưu này.
    Restored(T, PathBuf),
    /// File chính hỏng, đã để riêng, không có bản sao lưu nào đọc được.
    Broken(PathBuf),
}

impl<T> Loaded<T> {
    pub fn value(self) -> Option<T> {
        match self {
            Loaded::Ok(v) | Loaded::Restored(v, _) => Some(v),
            _ => None,
        }
    }
}

/// Đọc `path` bằng `parse` (trả None nếu nội dung hỏng). `what` là tên dễ hiểu để báo người dùng.
pub fn load<T>(path: &Path, what: &str, parse: impl Fn(&[u8]) -> Option<T>) -> Loaded<T> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Không có file chính nhưng có bản sao lưu (ví dụ máy tắt đúng lúc đổi tên): dùng bản sao lưu.
            return match restore(path, &parse) {
                Some((v, from)) => {
                    notice(format!("Không thấy {what}, đã khôi phục từ bản sao lưu {}.", file_name(&from)));
                    Loaded::Restored(v, from)
                }
                None => Loaded::Missing,
            };
        }
        // Đọc lỗi (bị khoá, quyền...): không đụng gì vào file, coi như hỏng tạm thời và không để riêng.
        Err(e) => {
            notice(format!("Không đọc được {what} ({e}). File vẫn để nguyên, Deskway dùng tạm bản sao lưu nếu có."));
            return match restore(path, &parse) {
                Some((v, from)) => Loaded::Restored(v, from),
                None => Loaded::Broken(path.to_path_buf()),
            };
        }
    };
    if let Some(v) = parse(&bytes) {
        return Loaded::Ok(v);
    }
    let aside = set_aside(path);
    match restore(path, &parse) {
        Some((v, from)) => {
            notice(format!(
                "{what} bị hỏng: đã để riêng thành {} và khôi phục từ bản sao lưu {}.",
                aside.as_deref().map(file_name).unwrap_or_default(),
                file_name(&from)
            ));
            Loaded::Restored(v, from)
        }
        None => {
            notice(format!(
                "{what} bị hỏng và không có bản sao lưu đọc được: đã để riêng thành {}, Deskway bắt đầu lại phần này.",
                aside.as_deref().map(file_name).unwrap_or_default()
            ));
            Loaded::Broken(aside.unwrap_or_else(|| path.to_path_buf()))
        }
    }
}

/// Đổi tên file hỏng thành `*.broken-<giây>` (không bao giờ ghi đè).
fn set_aside(path: &Path) -> Option<PathBuf> {
    let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    for i in 0..100u32 {
        let mut s = path.as_os_str().to_owned();
        s.push(if i == 0 { format!(".broken-{t}") } else { format!(".broken-{t}-{i}") });
        let to = PathBuf::from(s);
        if to.exists() {
            continue;
        }
        return std::fs::rename(path, &to).ok().map(|_| to);
    }
    None
}

fn restore<T>(path: &Path, parse: &impl Fn(&[u8]) -> Option<T>) -> Option<(T, PathBuf)> {
    for n in 1..=BACKUPS {
        let b = backup_path(path, n);
        if let Ok(bytes) = std::fs::read(&b) {
            if let Some(v) = parse(&bytes) {
                return Some((v, b));
            }
        }
    }
    None
}

/// Ghi an toàn: file tạm, fsync, đổi tên. Trước khi thay file cũ (đang tốt), giữ nó làm bản sao lưu xoay vòng.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    rotate(path);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
    }
    Ok(())
}

/// Chép file hiện tại sang `.bak1` (đẩy `.bak1` → `.bak2` → `.bak3`) nếu `.bak1` đã cũ hơn BACKUP_EVERY.
fn rotate(path: &Path) {
    if !path.exists() {
        return;
    }
    let b1 = backup_path(path, 1);
    let fresh = std::fs::metadata(&b1)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map(|age| age < BACKUP_EVERY)
        .unwrap_or(false);
    if fresh {
        return;
    }
    for n in (1..BACKUPS).rev() {
        let from = backup_path(path, n);
        if from.exists() {
            let _ = std::fs::rename(&from, backup_path(path, n + 1));
        }
    }
    let _ = std::fs::copy(path, &b1);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dw-safe-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn parse(b: &[u8]) -> Option<serde_json::Value> {
        serde_json::from_slice::<serde_json::Value>(b).ok().filter(|v| v.is_object())
    }

    #[test]
    fn missing_is_missing() {
        let d = dir("missing");
        assert_eq!(load(&d.join("a.json"), "thử", parse), Loaded::Missing);
    }

    #[test]
    fn broken_files_are_kept_and_restored() {
        for (name, junk) in [("empty", &b""[..]), ("truncated", &b"{\"tabs\": [1, 2"[..]), ("garbage", &b"\x00\xff\x13garbage"[..])] {
            let d = dir(name);
            let p = d.join("session.json");
            write(&p, br#"{"v":1}"#).unwrap();
            // Lần lưu sau: bản cũ thành bản sao lưu.
            std::fs::remove_file(backup_path(&p, 1)).ok();
            write(&p, br#"{"v":2}"#).unwrap();
            assert!(backup_path(&p, 1).exists());
            std::fs::write(&p, junk).unwrap();
            match load(&p, "phiên tab", parse) {
                Loaded::Restored(v, from) => {
                    assert_eq!(v["v"], 1);
                    assert_eq!(from, backup_path(&p, 1));
                }
                other => panic!("{name}: {other:?}"),
            }
            // File hỏng được để riêng, không mất.
            let kept: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(".broken-")).collect();
            assert_eq!(kept.len(), 1, "{name}");
            assert_eq!(std::fs::read(kept[0].path()).unwrap(), junk);
            // Lưu lại không đụng tới file đã để riêng.
            write(&p, br#"{"v":3}"#).unwrap();
            assert_eq!(std::fs::read(kept[0].path()).unwrap(), junk);
        }
    }

    #[test]
    fn broken_without_backup_reports_broken() {
        let d = dir("nobak");
        let p = d.join("settings.json");
        std::fs::write(&p, b"{oops").unwrap();
        assert!(matches!(load(&p, "cài đặt", parse), Loaded::Broken(_)));
        assert!(!p.exists());
        assert!(!take_notices().is_empty());
    }

    #[test]
    fn missing_main_uses_backup() {
        let d = dir("gone");
        let p = d.join("settings.json");
        std::fs::write(backup_path(&p, 1), br#"{"v":9}"#).unwrap();
        assert!(matches!(load(&p, "cài đặt", parse), Loaded::Restored(_, _)));
    }
}
