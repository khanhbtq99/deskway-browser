//! Kho mật khẩu của Deskway.
//!
//! Nhập từ file CSV mà Opera, Chrome, Edge, Brave, Firefox, Zen, Bitwarden... tự xuất
//! (Deskway không phá lớp mã hoá mật khẩu của trình duyệt khác). Lưu trong
//! `passwords.bin` ở thư mục hồ sơ, mã hoá bằng DPAPI của Windows: chỉ tài khoản Windows
//! này trên máy này giải mã được, giống cách Chrome giữ mật khẩu.
//!
//! Tự điền: khi khung chính của tab là trang https có ô mật khẩu, Deskway tìm mật khẩu đã
//! lưu cho đúng tên miền đó (bỏ "www.") rồi điền vào. Địa chỉ lấy từ chính trình duyệt,
//! không tin lời trang tự báo. Mật khẩu không bao giờ được gửi sang thanh bên.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Login {
    pub url: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub note: String,
}

impl Login {
    pub fn host(&self) -> String {
        norm_host(&self.url)
    }
}

/// Tên miền để so khớp: chữ thường, bỏ "www.".
pub fn norm_host(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host).to_ascii_lowercase();
    host.strip_prefix("www.").map(str::to_string).unwrap_or(host)
}

fn scheme(url: &str) -> &str {
    url.split_once("://").map(|(s, _)| s).unwrap_or("")
}

/// Chỉ tự điền ở trang https (hoặc http trên máy mình, để thử).
pub fn can_fill(page_url: &str) -> bool {
    let h = norm_host(page_url);
    match scheme(page_url) {
        "https" => true,
        "http" => h == "localhost" || h == "127.0.0.1",
        _ => false,
    }
}

pub struct Vault {
    path: PathBuf,
    pub logins: Vec<Login>,
}

impl Vault {
    /// Kho không giải mã hay không đọc được (kể cả DPAPI lỗi): file được để riêng, không bị ghi đè; khôi phục
    /// từ bản sao lưu nếu có (xem safefile), và báo người dùng.
    pub fn open(profile: &Path) -> Vault {
        let path = profile.join("passwords.bin");
        let logins = crate::safefile::load(&path, "Kho mật khẩu", |b| {
            unprotect(b, profile).and_then(|b| serde_json::from_slice::<Vec<Login>>(&b).ok())
        })
        .value()
        .unwrap_or_default();
        Vault { path, logins }
    }

    /// Không xoá file khi kho rỗng (trước đây xoá): ghi kho rỗng đã mã hoá, bản cũ còn trong bản sao lưu.
    pub fn save(&self) -> Result<(), String> {
        let profile = self.path.parent().unwrap_or(Path::new("."));
        let data = serde_json::to_vec(&self.logins).map_err(|e| e.to_string())?;
        let enc = protect(&data, profile)?;
        crate::safefile::write(&self.path, &enc).map_err(|e| e.to_string())
    }

    /// Thêm từ CSV; trùng tên miền và tên đăng nhập thì thay bằng bản mới. Trả về (đã thêm, đã thay, bỏ qua).
    pub fn import_csv(&mut self, text: &str) -> Result<(usize, usize, usize), String> {
        let list = parse_csv(text)?;
        let (mut added, mut replaced, mut skipped) = (0, 0, 0);
        for l in list {
            if l.password.is_empty() || norm_host(&l.url).is_empty() || !matches!(scheme(&l.url), "http" | "https") {
                skipped += 1;
                continue;
            }
            match self.logins.iter_mut().find(|x| x.host() == l.host() && x.username == l.username) {
                Some(x) => {
                    *x = l;
                    replaced += 1;
                }
                None => {
                    self.logins.push(l);
                    added += 1;
                }
            }
        }
        Ok((added, replaced, skipped))
    }

    /// Tìm đúng một tài khoản quản lý, không chọn nhầm nếu kho cũ có bản ghi trùng.
    pub fn managed_login(&self, host: &str, username: &str) -> Option<&Login> {
        let mut found = self.logins.iter().filter(|l| l.host() == host && l.username == username);
        let login = found.next()?;
        found.next().is_none().then_some(login)
    }

    /// Thêm tài khoản mới; không ghi đè bằng đường thêm. Định dạng kho không đổi.
    pub fn add_login(&mut self, website: &str, username: String, password: String) -> Result<(), &'static str> {
        let website = website.trim();
        let address = if website.contains("://") { website.to_string() } else { format!("https://{website}") };
        let url = url::Url::parse(&address).map_err(|_| "invalid")?;
        if !matches!(url.scheme(), "https" | "http") || url.host_str().is_none()
            || matches!(url.host(), Some(url::Host::Ipv6(_)))
            || !url.username().is_empty() || url.password().is_some()
            || password.is_empty() || password.contains('\0') { return Err("invalid"); }
        let address = url.origin().ascii_serialization();
        let host = norm_host(&address);
        if host.is_empty() { return Err("invalid"); }
        if self.logins.iter().any(|l| l.host() == host && l.username == username) { return Err("duplicate"); }
        self.logins.push(Login { url: address, username, password, note: String::new() });
        if self.save().is_err() {
            self.logins.pop();
            return Err("save");
        }
        Ok(())
    }

    /// Chỉ gọi sau xác nhận Windows Hello. Giữ nguyên URL, tên đăng nhập và ghi chú cũ.
    pub fn edit_login(&mut self, host: &str, username: &str, password: String) -> Result<(), &'static str> {
        if password.is_empty() || password.contains('\0') { return Err("invalid"); }
        if self.managed_login(host, username).is_none() { return Err("missing"); }
        let Some(index) = self.logins.iter().position(|l| l.host() == host && l.username == username) else { return Err("missing") };
        let old = std::mem::replace(&mut self.logins[index].password, password);
        if self.save().is_err() {
            self.logins[index].password = old;
            return Err("save");
        }
        Ok(())
    }

    pub fn delete_login(&mut self, host: &str, username: &str) -> Result<(), &'static str> {
        if self.managed_login(host, username).is_none() { return Err("missing"); }
        let Some(index) = self.logins.iter().position(|l| l.host() == host && l.username == username) else { return Err("missing") };
        let old = self.logins.remove(index);
        if self.save().is_err() {
            self.logins.insert(index, old);
            return Err("save");
        }
        Ok(())
    }

    /// Xoá hết theo xác nhận cũ nhưng không báo thành công nếu ghi kho thất bại.
    pub fn clear_logins(&mut self) -> Result<(), &'static str> {
        let old = std::mem::take(&mut self.logins);
        if self.save().is_err() {
            self.logins = old;
            return Err("save");
        }
        Ok(())
    }

    /// Chỉ so sánh cục bộ (không gửi ra UI), phát hiện bản ghi đổi lúc Hello mở.
    pub fn login_stamp(login: &Login) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        for part in [&login.url, &login.username, &login.password, &login.note] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part.as_bytes());
        }
        hash.finalize().into()
    }

    /// CSV có thể thay mật khẩu đã lưu. Xác nhận trước nếu có bản trùng;
    /// dấu kho phát hiện thay đổi trong lúc xác nhận, không giữ thêm bản sao bí mật.
    pub fn import_plan(&self, text: &str) -> Result<(bool, [u8; 32]), String> {
        use sha2::{Digest, Sha256};
        let list = parse_csv(text)?;
        let replace = list.iter().any(|l| !l.password.is_empty()
            && !l.host().is_empty() && matches!(scheme(&l.url), "http" | "https")
            && self.logins.iter().any(|old| old.host() == l.host() && old.username == l.username));
        let mut hash = Sha256::new();
        for login in &self.logins { hash.update(Self::login_stamp(login)); }
        Ok((replace, hash.finalize().into()))
    }

    /// Nhập và lưu như một thao tác; nếu ghi thất bại, trả bản đã đổi về như cũ.
    pub fn import_and_save(&mut self, text: &str) -> Result<(usize, usize, usize), &'static str> {
        let list = parse_csv(text).map_err(|_| "invalid_csv")?;
        let before = self.logins.len();
        let mut rollback = Vec::new();
        let (mut added, mut replaced, mut skipped) = (0, 0, 0);
        for l in list {
            if l.password.is_empty() || l.host().is_empty() || !matches!(scheme(&l.url), "http" | "https") {
                skipped += 1;
                continue;
            }
            if let Some(index) = self.logins.iter().position(|x| x.host() == l.host() && x.username == l.username) {
                let old = std::mem::replace(&mut self.logins[index], l);
                rollback.push((index, old));
                replaced += 1;
            } else {
                self.logins.push(l);
                added += 1;
            }
        }
        if self.save().is_err() {
            for (index, old) in rollback.into_iter().rev() { self.logins[index] = old; }
            self.logins.truncate(before);
            return Err("save");
        }
        Ok((added, replaced, skipped))
    }

    /// Mật khẩu cho trang đang mở (khớp đúng tên miền).
    pub fn find(&self, page_url: &str) -> Vec<&Login> {
        if !can_fill(page_url) {
            return vec![];
        }
        let h = norm_host(page_url);
        self.logins.iter().filter(|l| l.host() == h).collect()
    }

    pub fn remove(&mut self, host: &str, username: &str) {
        self.logins.retain(|l| !(l.host() == host && l.username == username));
    }

    /// Danh sách để hiện ở cài đặt: tên miền và tên đăng nhập, không có mật khẩu.
    pub fn summary(&self) -> serde_json::Value {
        let mut v: Vec<(String, String)> = self.logins.iter().map(|l| (l.host(), l.username.clone())).collect();
        v.sort();
        serde_json::json!({
            "count": self.logins.len(),
            "sites": v.iter().map(|(h, u)| serde_json::json!({"host": h, "user": u})).collect::<Vec<_>>(),
        })
    }
}

/// Đọc CSV (RFC 4180): ô có ngoặc kép, dấu phẩy và xuống dòng bên trong ô.
fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows = vec![];
    let mut row = vec![];
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            ',' => row.push(std::mem::take(&mut cell)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            _ => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|c| !c.is_empty()));
    rows
}

/// Nhận cột theo tên ở dòng đầu, chạy được với file của Opera/Chrome (name,url,username,password,note),
/// Firefox/Zen (url,username,password,...), Bitwarden (login_uri,login_username,login_password).
pub fn parse_csv(text: &str) -> Result<Vec<Login>, String> {
    let rows = csv_rows(text);
    let Some(head) = rows.first() else { return Err("file trống".into()) };
    let col = |names: &[&str]| head.iter().position(|h| names.contains(&h.trim().to_ascii_lowercase().as_str()));
    let (Some(u), Some(n), Some(p)) = (
        col(&["url", "origin", "login_uri", "website", "web site", "origin_url"]),
        col(&["username", "login_username", "login", "user", "email"]),
        col(&["password", "login_password"]),
    ) else {
        return Err("không thấy cột url, username, password ở dòng đầu; hãy dùng file CSV do trình duyệt tự xuất".into());
    };
    let note = col(&["note", "notes"]);
    let get = |r: &Vec<String>, i: usize| r.get(i).cloned().unwrap_or_default();
    Ok(rows[1..]
        .iter()
        .map(|r| Login {
            url: get(r, u).trim().to_string(),
            username: get(r, n),
            password: get(r, p),
            note: note.map(|i| get(r, i)).unwrap_or_default(),
        })
        .collect())
}

// ---------------- Mã hoá khi lưu ----------------

#[cfg(windows)]
pub(crate) fn protect(data: &[u8], _profile: &Path) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        if CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) == 0 {
            return Err("Windows không mã hoá được kho mật khẩu".into());
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        let mut res = b"DWV1".to_vec();
        res.extend(v);
        Ok(res)
    }
}

#[cfg(windows)]
pub(crate) fn unprotect(data: &[u8], _profile: &Path) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    let body = data.strip_prefix(b"DWV1")?;
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: body.len() as u32, pbData: body.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        if CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) == 0 {
            return None;
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Some(v)
    }
}

/// Ngoài Windows (chỉ để chạy thử trên Linux): khoá ngẫu nhiên trong file riêng, quyền 600.
/// Không mạnh bằng DPAPI vì ai đọc được thư mục hồ sơ là đọc được khoá.
#[cfg(not(windows))]
fn key(profile: &Path) -> Option<[u8; 32]> {
    let p = profile.join("passwords.key");
    if let Ok(b) = std::fs::read(&p) {
        return b.try_into().ok();
    }
    let mut k = [0u8; 32];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut k);
    std::fs::write(&p, k).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
    Some(k)
}

#[cfg(not(windows))]
fn stream(k: &[u8; 32], nonce: &[u8], data: &mut [u8]) {
    use sha2::{Digest, Sha256};
    for (i, chunk) in data.chunks_mut(32).enumerate() {
        let block = Sha256::new().chain_update(k).chain_update(nonce).chain_update((i as u64).to_le_bytes()).finalize();
        for (b, x) in chunk.iter_mut().zip(block.iter()) {
            *b ^= x;
        }
    }
}

#[cfg(not(windows))]
pub(crate) fn protect(data: &[u8], profile: &Path) -> Result<Vec<u8>, String> {
    let k = key(profile).ok_or("không tạo được khoá kho mật khẩu")?;
    let mut nonce = [0u8; 16];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut nonce);
    let mut body = data.to_vec();
    stream(&k, &nonce, &mut body);
    let mut res = b"DWV0".to_vec();
    res.extend(nonce);
    res.extend(body);
    Ok(res)
}

#[cfg(not(windows))]
pub(crate) fn unprotect(data: &[u8], profile: &Path) -> Option<Vec<u8>> {
    let rest = data.strip_prefix(b"DWV0")?;
    let (nonce, body) = (rest.get(..16)?, rest.get(16..)?);
    let k = key(profile)?;
    let mut body = body.to_vec();
    stream(&k, nonce, &mut body);
    Some(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_vault_is_kept_and_not_overwritten() {
        let d = std::env::temp_dir().join(format!("dw-vault-broken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut v = Vault::open(&d);
        v.logins.push(Login { url: "https://a.example/".into(), username: "an".into(), password: "bi-mat-1".into(), note: String::new() });
        v.save().unwrap();
        // Giải mã không được (như DPAPI lỗi hay file bị cắt): kho mở rỗng, file cũ để riêng.
        for junk in [&b""[..], &b"\x01\x02\x03"[..]] {
            std::fs::write(d.join("passwords.bin"), junk).unwrap();
            std::fs::remove_file(crate::safefile::backup_path(&d.join("passwords.bin"), 1)).ok();
            let v2 = Vault::open(&d);
            assert!(v2.logins.is_empty());
            v2.save().unwrap();
            let kept = std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("passwords.bin.broken-")).count();
            assert!(kept >= 1);
        }
        // Có bản sao lưu tốt: khôi phục được.
        let d2 = d.join("b");
        std::fs::create_dir_all(&d2).unwrap();
        std::fs::copy(d.join("passwords.key"), d2.join("passwords.key")).ok();
        let mut v = Vault::open(&d2);
        v.logins.push(Login { url: "https://a.example/".into(), username: "an".into(), password: "bi-mat-1".into(), note: String::new() });
        v.save().unwrap();
        std::fs::copy(d2.join("passwords.bin"), crate::safefile::backup_path(&d2.join("passwords.bin"), 1)).unwrap();
        std::fs::write(d2.join("passwords.bin"), b"hong").unwrap();
        assert_eq!(Vault::open(&d2).logins.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    const OPERA: &str = "name,url,username,password,note\r\n\
        github.com,https://github.com/session,an,\"p,a\"\"ss\",\r\n\
        mail.google.com,https://accounts.google.com/signin,an@example.com,g00gle,\"dòng 1\ndòng 2\"\r\n\
        app,android://abc@com.app/,x,y,\r\n";

    #[test]
    fn csv_formats() {
        let l = parse_csv(OPERA).unwrap();
        assert_eq!(l.len(), 3);
        assert_eq!(l[0].password, "p,a\"ss");
        assert_eq!(l[1].note, "dòng 1\ndòng 2");
        let ff = parse_csv("\"url\",\"username\",\"password\",\"httpRealm\"\n\"https://www.facebook.com\",\"k\",\"f\",\"\"\n").unwrap();
        assert_eq!(ff[0].host(), "facebook.com");
        let bw = parse_csv("folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n,,login,Zalo,,,0,https://id.zalo.me/,0912,z,\n").unwrap();
        assert_eq!(bw[0].username, "0912");
        assert!(parse_csv("a,b\n1,2\n").is_err());
    }

    #[test]
    fn manager_add_edit_delete_find() {
        let d = std::env::temp_dir().join(format!("dw-vault-manager-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut v = Vault::open(&d);
        assert!(v.add_login("https://", "sample".into(), "fixture".into()).is_err());
        assert!(v.add_login("file:///tmp/demo", "sample".into(), "fixture".into()).is_err());
        assert!(v.add_login("https://user:pass@example.test", "sample".into(), "fixture".into()).is_err());
        assert!(v.add_login("example.test", "test-a".into(), "fixture-old-a".into()).is_ok());
        assert!(v.add_login("https://www.example.test/login", "test-b".into(), "fixture-old-b".into()).is_ok());
        assert_eq!(v.add_login("https://www.example.test", "test-a".into(), "other".into()), Err("duplicate"));
        let before = Vault::login_stamp(v.managed_login("example.test", "test-a").unwrap());
        v.edit_login("example.test", "test-a", "fixture-new-a".into()).unwrap();
        assert_ne!(before, Vault::login_stamp(v.managed_login("example.test", "test-a").unwrap()));
        assert_eq!(v.find("https://example.test").len(), 2);
        assert_eq!(v.managed_login("example.test", "test-a").unwrap().password, "fixture-new-a");
        assert!(!v.summary().to_string().contains("fixture-"));
        let raw = std::fs::read(d.join("passwords.bin")).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("fixture-new-a"));
        assert!(v.delete_login("example.test", "test-a").is_ok());
        assert!(v.managed_login("example.test", "test-a").is_none());
        let mut v = Vault::open(&d);
        assert_eq!(v.find("https://example.test").len(), 1);
        assert_eq!(v.managed_login("example.test", "test-b").unwrap().password, "fixture-old-b");
        v.clear_logins().unwrap();
        assert!(Vault::open(&d).logins.is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn manager_rolls_back_failed_writes() {
        let d = std::env::temp_dir().join(format!("dw-vault-manager-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut v = Vault::open(&d);
        v.add_login("example.test", "a".into(), "fixture-old".into()).unwrap();
        // Đường đích không thể ghi: thư mục cha thực ra là một tệp.
        std::fs::write(d.join("blocked"), b"x").unwrap();
        v.path = d.join("blocked").join("passwords.bin");
        assert_eq!(v.add_login("new.test", "b".into(), "fixture-new".into()), Err("save"));
        assert_eq!(v.edit_login("example.test", "a", "fixture-edit".into()), Err("save"));
        assert_eq!(v.delete_login("example.test", "a"), Err("save"));
        assert_eq!(v.clear_logins(), Err("save"));
        assert_eq!(v.import_and_save("url,username,password\nhttps://example.test,a,fixture-import\nhttps://new.test,b,fixture-new"), Err("save"));
        assert_eq!(v.logins.len(), 1);
        assert_eq!(v.managed_login("example.test", "a").unwrap().password, "fixture-old");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn manager_import_replacement_and_stamp() {
        let d = std::env::temp_dir().join(format!("dw-vault-manager-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut v = Vault::open(&d);
        let csv = "url,username,password,note\nhttps://example.test/,a,fixture-one,old note\n";
        assert!(!v.import_plan(csv).unwrap().0);
        assert_eq!(v.import_and_save(csv).unwrap(), (1, 0, 0));
        let (replaces, stamp) = v.import_plan(csv).unwrap();
        assert!(replaces);
        v.edit_login("example.test", "a", "fixture-two".into()).unwrap();
        assert_ne!(v.import_plan(csv).unwrap().1, stamp);
        assert_eq!(v.managed_login("example.test", "a").unwrap().note, "old note");
        assert_eq!(v.import_and_save(csv).unwrap(), (0, 1, 0));
        let mut v = Vault::open(&d);
        assert_eq!(v.managed_login("example.test", "a").unwrap().password, "fixture-one");
        v.logins.push(v.logins[0].clone());
        assert!(v.managed_login("example.test", "a").is_none());
        assert_eq!(v.edit_login("example.test", "a", "new".into()), Err("missing"));
        assert_eq!(v.delete_login("example.test", "a"), Err("missing"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn store_find_and_reload() {
        let d = std::env::temp_dir().join(format!("dw-vault-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut v = Vault::open(&d);
        assert_eq!(v.import_csv(OPERA).unwrap(), (2, 0, 1));
        assert_eq!(v.import_csv(OPERA).unwrap(), (0, 2, 1));
        v.save().unwrap();
        let raw = std::fs::read(d.join("passwords.bin")).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("g00gle"), "mật khẩu không được nằm ở dạng chữ thường");
        let v = Vault::open(&d);
        assert_eq!(v.logins.len(), 2);
        assert_eq!(v.find("https://github.com/login")[0].username, "an");
        assert!(v.find("http://github.com/login").is_empty(), "không điền ở trang http");
        assert!(v.find("https://evilgithub.com/").is_empty());
        assert!(v.find("https://github.com.evil.vn/").is_empty());
        assert!(!v.summary().to_string().contains("g00gle"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
