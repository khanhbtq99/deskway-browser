//! Chia sẻ trang bằng bảng Chia sẻ của Windows (như nút Chia sẻ của Zen, Edge).

#[cfg(windows)]
mod imp {
    use std::sync::Mutex;
    use windows::core::{factory, HSTRING};
    use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
    use windows::Foundation::{TypedEventHandler, Uri};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::IDataTransferManagerInterop;

    // Trang đang chia sẻ; bảng Chia sẻ hỏi lại dữ liệu qua sự kiện DataRequested (đăng ký một lần cho cửa sổ).
    static CURRENT: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
    static HOOKED: Mutex<Option<isize>> = Mutex::new(None);

    pub fn share(hwnd: isize, title: &str, url: &str) -> Result<(), String> {
        *CURRENT.lock().unwrap() = (title.to_string(), url.to_string());
        let h = HWND(hwnd as *mut core::ffi::c_void);
        let run = || -> windows::core::Result<()> {
            let interop: IDataTransferManagerInterop = factory::<DataTransferManager, IDataTransferManagerInterop>()?;
            let mut hooked = HOOKED.lock().unwrap();
            if *hooked != Some(hwnd) {
                let mgr: DataTransferManager = unsafe { interop.GetForWindow(h)? };
                mgr.DataRequested(&TypedEventHandler::<DataTransferManager, DataRequestedEventArgs>::new(|_, args| {
                    if let Some(a) = args.as_ref() {
                        let (title, url) = CURRENT.lock().unwrap().clone();
                        let data = a.Request()?.Data()?;
                        data.Properties()?.SetTitle(&HSTRING::from(if title.is_empty() { url.as_str() } else { title.as_str() }))?;
                        data.SetWebLink(&Uri::CreateUri(&HSTRING::from(url.as_str()))?)?;
                    }
                    Ok(())
                }))?;
                *hooked = Some(hwnd);
            }
            unsafe { interop.ShowShareUIForWindow(h) }
        };
        run().map_err(|e| e.message().to_string())
    }
}

#[cfg(windows)]
pub use imp::share;

#[cfg(not(windows))]
pub fn share(_hwnd: isize, _title: &str, _url: &str) -> Result<(), String> {
    Err("bảng Chia sẻ chỉ có trên Windows".into())
}
