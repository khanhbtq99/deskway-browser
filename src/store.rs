//! Bản Microsoft Store (gói MSIX, dựng bằng installer/store/make-msix.ps1). Cùng một file chạy với bản thường:
//! Deskway tự biết mình đang chạy trong gói rồi đổi vài việc cho đúng cách của Windows và luật của Store:
//! - không tự cập nhật (Store lo, thư mục cài chỉ đọc);
//! - dữ liệu nằm trong thư mục riêng của gói, không đụng hồ sơ của bản thường (hai bản cùng ghi một hồ sơ
//!   thì hỏng, vì Windows chuyển file mới tạo trong AppData sang chỗ riêng mà vẫn sửa thẳng file cũ);
//! - trình duyệt mặc định và mở cùng Windows khai trong AppxManifest.xml, không ghi registry.
//! Bản thường không có danh tính gói, nên mọi hàm ở đây trả về None/false và cách chạy cũ giữ nguyên.

use std::path::PathBuf;

/// Tên trong `<Application Id="...">` và `<desktop:StartupTask TaskId="...">` của AppxManifest.xml.
pub const APP_ID: &str = "Deskway";
pub const STARTUP_TASK: &str = "DeskwayStartup";

/// Tên họ của gói (ví dụ `Deskway_8wekyb3d8bbwe`), None nếu không chạy trong gói.
pub fn family_name() -> Option<&'static str> {
    static NAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    NAME.get_or_init(read_family_name).as_deref()
}

pub fn packaged() -> bool {
    family_name().is_some()
}

#[cfg(windows)]
fn read_family_name() -> Option<String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentPackageFamilyName(len: *mut u32, name: *mut u16) -> i32;
    }
    // Không có gói thì trả APPMODEL_ERROR_NO_PACKAGE (15700). Tên họ dài nhất 64 ký tự.
    let mut buf = [0u16; 128];
    let mut len = buf.len() as u32;
    let r = unsafe { GetCurrentPackageFamilyName(&mut len, buf.as_mut_ptr()) };
    (r == 0 && len > 1).then(|| String::from_utf16_lossy(&buf[..len as usize - 1]))
}

#[cfg(not(windows))]
fn read_family_name() -> Option<String> {
    None
}

/// Mã ứng dụng (AUMID), dùng để mở đúng trang chọn trình duyệt mặc định.
pub fn aumid() -> Option<String> {
    family_name().map(aumid_of)
}

fn aumid_of(family: &str) -> String {
    format!("{family}!{APP_ID}")
}

/// Thư mục dữ liệu của gói: Windows không chuyển hướng chỗ này, và xoá nó khi gỡ Deskway.
pub fn data_dir() -> Option<PathBuf> {
    let f = family_name()?;
    dirs::data_local_dir().map(|d| data_dir_in(d, f))
}

fn data_dir_in(local: PathBuf, family: &str) -> PathBuf {
    local.join("Packages").join(family).join("LocalState").join("Deskway")
}

/// Bật hay tắt mục "mở cùng Windows" của gói. Người dùng đã tắt trong Task Manager thì Windows không cho
/// ứng dụng tự bật lại, phải báo cho họ.
#[cfg(windows)]
pub fn set_launch_on_login(on: bool) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::ApplicationModel::{StartupTask, StartupTaskState};
    // Chờ kết quả ở luồng riêng: luồng giao diện mà chặn chờ WinRT thì có thể kẹt.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let run = || -> windows::core::Result<StartupTaskState> {
            let t = StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK))?.get()?;
            if on {
                t.RequestEnableAsync()?.get()
            } else {
                t.Disable()?;
                t.State()
            }
        };
        let _ = tx.send(run().map_err(|e| e.message().to_string()));
    });
    let state = rx.recv_timeout(std::time::Duration::from_secs(5)).map_err(|_| "Windows không trả lời".to_string())??;
    let enabled = state == StartupTaskState::Enabled || state == StartupTaskState::EnabledByPolicy;
    match (on, enabled) {
        (true, false) => Err("Windows đang tắt mục này. Bật Deskway trong Cài đặt > Ứng dụng > Khởi động".into()),
        _ => Ok(()),
    }
}

/// Deskway trong gói đang là trình duyệt mặc định cho https.
#[cfg(windows)]
pub fn is_default() -> bool {
    use windows_sys::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NONE, ASSOCSTR_APPID};
    let Some(want) = aumid() else { return false };
    let proto: Vec<u16> = "https\0".encode_utf16().collect();
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    let r = unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_APPID, proto.as_ptr(), std::ptr::null(), buf.as_mut_ptr(), &mut len) };
    r == 0 && len > 1 && String::from_utf16_lossy(&buf[..len as usize - 1]).eq_ignore_ascii_case(&want)
}

/// Vài điều CI cần kiểm trong gói thật (`Deskway.exe --store-info <file> [startup]`). `startup`: thử bật rồi
/// tắt mục mở cùng Windows bằng đúng hàm mà trang Cài đặt gọi.
pub fn info(startup: bool) -> serde_json::Value {
    let login = startup.then(|| {
        [true, false].map(|on| crate::default_browser::set_launch_on_login(on).err().unwrap_or_else(|| "ok".into()))
    });
    serde_json::json!({
        "is_default": crate::default_browser::is_default(),
        "registered": crate::default_browser::registered(),
        "startup": login,
        "version": crate::update::VERSION,
        "family": family_name(),
        "aumid": aumid(),
        "profile": crate::settings::profile_dir(),
        "exe": std::env::current_exe().ok(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_build_is_not_packaged() {
        assert!(!packaged());
        assert_eq!(aumid(), None);
        assert_eq!(data_dir(), None);
    }

    #[test]
    fn names_match_manifest() {
        let m = include_str!("../installer/store/AppxManifest.xml");
        assert!(m.contains(&format!("<Application Id=\"{APP_ID}\"")));
        assert!(m.contains(&format!("TaskId=\"{STARTUP_TASK}\"")));
        assert_eq!(aumid_of("Deskway_abc"), "Deskway_abc!Deskway");
        assert!(data_dir_in("L".into(), "Deskway_abc").ends_with("Packages/Deskway_abc/LocalState/Deskway"));
    }
}
