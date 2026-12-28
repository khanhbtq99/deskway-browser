//! Đăng ký Deskway là một trình duyệt với Windows (chỉ trong tài khoản người dùng, không cần quyền quản trị),
//! để chọn được Deskway ở Cài đặt > Ứng dụng > Ứng dụng mặc định, và thêm lối tắt vào menu Start.
//! Windows 10/11 không cho ứng dụng tự đặt mình làm mặc định: người dùng bấm chọn trong trang cài đặt
//! của Windows mà Deskway mở sẵn.

#[cfg(windows)]
mod imp {
    use std::path::PathBuf;
    use winreg::enums::*;
    use winreg::RegKey;

    const APP: &str = r"Software\Clients\StartMenuInternet\Deskway";

    fn exe() -> Result<PathBuf, String> {
        std::env::current_exe().map_err(|e| e.to_string())
    }

    fn set(k: &RegKey, name: &str, v: &str) -> Result<(), String> {
        k.set_value(name, &v.to_string()).map_err(|e| format!("{name}: {e}"))
    }

    fn class(hkcu: &RegKey, id: &str, desc: &str, exe: &str, url_protocol: bool) -> Result<(), String> {
        let (k, _) = hkcu.create_subkey(format!(r"Software\Classes\{id}")).map_err(|e| e.to_string())?;
        set(&k, "", desc)?;
        if url_protocol {
            set(&k, "URL Protocol", "")?;
        }
        let (i, _) = k.create_subkey("DefaultIcon").map_err(|e| e.to_string())?;
        set(&i, "", &format!("\"{exe}\",0"))?;
        let (c, _) = k.create_subkey(r"shell\open\command").map_err(|e| e.to_string())?;
        set(&c, "", &format!("\"{exe}\" \"%1\""))
    }

    pub fn register() -> Result<(), String> {
        // Bản Microsoft Store: http, https và các loại file đã khai trong AppxManifest.xml, lối tắt do Windows tạo.
        if crate::store::packaged() {
            return Ok(());
        }
        let exe = exe()?;
        let e = exe.to_string_lossy().to_string();
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (app, _) = hkcu.create_subkey(APP).map_err(|e| e.to_string())?;
        set(&app, "", "Deskway")?;
        let (cap, _) = app.create_subkey("Capabilities").map_err(|e| e.to_string())?;
        set(&cap, "ApplicationName", "Deskway")?;
        set(&cap, "ApplicationDescription", "Trình duyệt Deskway: tab dọc, đảo tab, chặn quảng cáo, nhẹ RAM")?;
        set(&cap, "ApplicationIcon", &format!("\"{e}\",0"))?;
        let (urls, _) = cap.create_subkey("URLAssociations").map_err(|e| e.to_string())?;
        for p in ["http", "https"] {
            set(&urls, p, "DeskwayURL")?;
        }
        let (files, _) = cap.create_subkey("FileAssociations").map_err(|e| e.to_string())?;
        for x in [".htm", ".html", ".shtml", ".xhtml", ".svg", ".webp", ".pdf"] {
            set(&files, x, "DeskwayHTML")?;
        }
        let (sm, _) = cap.create_subkey("StartMenu").map_err(|e| e.to_string())?;
        set(&sm, "StartMenuInternet", "Deskway")?;
        let (icon, _) = app.create_subkey("DefaultIcon").map_err(|e| e.to_string())?;
        set(&icon, "", &format!("\"{e}\",0"))?;
        let (cmd, _) = app.create_subkey(r"shell\open\command").map_err(|e| e.to_string())?;
        set(&cmd, "", &format!("\"{e}\""))?;
        let (reg, _) = hkcu.create_subkey(r"Software\RegisteredApplications").map_err(|e| e.to_string())?;
        set(&reg, "Deskway", &format!(r"{APP}\Capabilities"))?;
        class(&hkcu, "DeskwayURL", "Deskway URL", &e, true)?;
        class(&hkcu, "DeskwayHTML", "Trang web Deskway", &e, false)?;
        shortcut(&exe)?;
        unsafe {
            use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
            SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null());
        }
        Ok(())
    }

    /// Lối tắt Deskway trong menu Start (thư mục Programs của người dùng).
    fn shortcut(exe: &std::path::Path) -> Result<(), String> {
        let dir = dirs::data_dir().ok_or("không tìm thấy thư mục AppData")?.join(r"Microsoft\Windows\Start Menu\Programs");
        let _ = std::fs::create_dir_all(&dir);
        let mut link = mslnk::ShellLink::new(exe).map_err(|e| e.to_string())?;
        link.set_name(Some("Deskway".into()));
        if let Some(d) = exe.parent() {
            link.set_working_dir(Some(d.to_string_lossy().to_string()));
        }
        link.set_icon_location(Some(exe.to_string_lossy().to_string()));
        link.create_lnk(dir.join("Deskway.lnk")).map_err(|e| e.to_string())
    }

    pub fn registered() -> bool {
        crate::store::packaged() || RegKey::predef(HKEY_CURRENT_USER).open_subkey(APP).is_ok()
    }

    /// Deskway đang là trình duyệt mặc định (lựa chọn của người dùng cho https).
    pub fn is_default() -> bool {
        if crate::store::packaged() {
            return crate::store::is_default();
        }
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice")
            .and_then(|k| k.get_value::<String, _>("ProgId"))
            .map(|p| p == "DeskwayURL")
            .unwrap_or(false)
    }

    /// Mở trang Ứng dụng mặc định của Windows, đã chọn sẵn Deskway.
    pub fn open_settings() {
        let page = match crate::store::aumid() {
            Some(id) => format!("ms-settings:defaultapps?registeredAUMID={id}"),
            None => "ms-settings:defaultapps?registeredAppUser=Deskway".into(),
        };
        let _ = std::process::Command::new("explorer.exe").arg(page).spawn();
    }

    /// Bản cài bằng Deskway-Setup.exe: sau khi tự cập nhật, sửa số phiên bản trong mục gỡ cài đặt của Windows.
    pub fn sync_installed_version() {
        const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{8F3C9B2E-6D41-4A57-9E0C-DE5C0A7B2D11}_is1";
        let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(KEY, KEY_READ | KEY_WRITE) else { return };
        let Ok(loc) = k.get_value::<String, _>("InstallLocation") else { return };
        let Some(dir) = exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) else { return };
        let same = loc.trim_end_matches('\\').eq_ignore_ascii_case(dir.to_string_lossy().trim_end_matches('\\'));
        let ver = crate::update::VERSION;
        if same && k.get_value::<String, _>("DisplayVersion").ok().as_deref() != Some(ver) {
            let _ = k.set_value("DisplayVersion", &ver.to_string());
            let _ = k.set_value("DisplayName", &"Deskway".to_string());
        }
    }

    /// Mở Deskway khi đăng nhập Windows (khoá Run của tài khoản, không cần quyền quản trị).
    pub fn set_launch_on_login(on: bool) -> Result<(), String> {
        if crate::store::packaged() {
            return crate::store::set_launch_on_login(on);
        }
        let (k, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
            .map_err(|e| e.to_string())?;
        if on {
            let exe = exe()?;
            set(&k, "Deskway", &format!("\"{}\"", exe.display()))
        } else {
            match k.delete_value("Deskway") {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.to_string()),
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn register() -> Result<(), String> {
        Err("chỉ có trên Windows".into())
    }
    pub fn registered() -> bool {
        false
    }
    pub fn is_default() -> bool {
        false
    }
    pub fn open_settings() {}
    pub fn sync_installed_version() {}
    pub fn set_launch_on_login(_on: bool) -> Result<(), String> {
        Err("chỉ có trên Windows".into())
    }
}

pub use imp::*;

/// Khi khởi động: đã đăng ký rồi thì cập nhật lại đường dẫn (người dùng có thể đã chuyển thư mục Deskway).
pub fn refresh() {
    if crate::store::packaged() {
        return;
    }
    sync_installed_version();
    if registered() {
        let _ = register();
    }
}
