//! Khoá không gian bằng Windows Hello (mã PIN, vân tay, khuôn mặt), như Zen.

#[cfg(windows)]
mod imp {
    use windows::core::{factory, HSTRING};
    use windows::Security::Credentials::UI::{UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::WinRT::IUserConsentVerifierInterop;

    /// Máy đã cài Windows Hello chưa.
    pub fn available() -> bool {
        (|| -> windows::core::Result<bool> {
            Ok(UserConsentVerifier::CheckAvailabilityAsync()?.get()? == UserConsentVerifierAvailability::Available)
        })()
        .unwrap_or(false)
    }

    /// Hỏi Windows Hello, chờ người dùng xác nhận (gọi ở luồng phụ vì chặn tới khi xong).
    pub fn verify(hwnd: isize, msg: &str) -> Result<bool, String> {
        let run = || -> windows::core::Result<bool> {
            let interop: IUserConsentVerifierInterop = factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
            let op: windows_future::IAsyncOperation<UserConsentVerificationResult> =
                unsafe { interop.RequestVerificationForWindowAsync(HWND(hwnd as *mut core::ffi::c_void), &HSTRING::from(msg))? };
            Ok(op.get()? == UserConsentVerificationResult::Verified)
        };
        run().map_err(|e| e.message().to_string())
    }
}

#[cfg(windows)]
pub use imp::{available, verify};

#[cfg(not(windows))]
pub fn available() -> bool {
    false
}

#[cfg(not(windows))]
pub fn verify(_hwnd: isize, _msg: &str) -> Result<bool, String> {
    Err("Windows Hello chỉ có trên Windows".into())
}
