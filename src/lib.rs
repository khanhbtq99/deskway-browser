//! Deskway: trình duyệt nhẹ, tab dọc, đảo tab, chặn quảng cáo sẵn.
//! Vỏ viết bằng Rust, nhân Chromium qua CEF (Chromium Embedded Framework).

pub mod ai;
pub mod app;
pub mod blocker;
pub mod scriptlets;
mod browsing_data;
mod cold;
pub mod default_browser;
pub mod feed;
pub mod guard;
pub mod hello;
pub mod update;
pub mod handlers;
pub mod import;
pub mod instance;
pub mod keys;
pub mod model;
pub mod snss;
pub mod vault;
pub mod protocol;
pub mod safefile;
pub mod safety;
pub mod settings;
pub mod share;
pub mod shell;
pub mod store;
pub mod tasks;
pub mod ui;
pub mod i18n;
pub mod trace_input;

use cef::*;
use std::sync::{OnceLock, RwLock};

/// Thời điểm bắt đầu chạy, để đo thời gian khởi động.
pub static START: OnceLock<std::time::Instant> = OnceLock::new();
static SETTINGS: OnceLock<RwLock<settings::Settings>> = OnceLock::new();

/// Cài đặt dùng chung (đọc được từ mọi luồng).
pub fn settings_global() -> settings::Settings {
    SETTINGS
        .get_or_init(|| RwLock::new(settings::Settings::default()))
        .read()
        .unwrap()
        .clone()
}

pub fn set_settings_global(s: settings::Settings) {
    let lock = SETTINGS.get_or_init(|| RwLock::new(settings::Settings::default()));
    *lock.write().unwrap() = s;
}

/// Bấm "Khởi động lại để cập nhật": sau khi CEF tắt hẳn thì thay file và mở lại.
pub static FINISHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static RESTART_AFTER_EXIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Lệnh cho người phát hành, chạy trước khi khởi động Chromium.
fn release_tools() -> bool {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("--update-health") => {
            // deskway-update.exe gọi sau khi thay file: tới được đây là Deskway.dll và libcef.dll nạp được cùng nhau.
            let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
            let ok = a.get(2).map(|f| update::health(std::path::Path::new(f))).unwrap_or(false);
            std::process::exit(if ok { 0 } else { 1 });
        }
        Some("--update-keygen") => {
            // Bản Windows không có cửa sổ dòng lệnh riêng: ghi ra file cạnh chỗ đang đứng, và in nếu được.
            #[cfg(windows)]
            unsafe {
                windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS);
            }
            // Deskway.exe trên Windows luôn đứng ở thư mục cài, nên ghi khoá vào thư mục người dùng cho dễ tìm
            // (không phải Desktop hay Documents, vì OneDrive có thể tự đẩy hai chỗ đó lên mạng).
            let main = a.iter().any(|x| x == "--main");
            let spare = update::keygen_makes_spare(a.iter().any(|x| x == "--spare"), main);
            let cwd = dirs::home_dir().unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
            // Không ghi khoá bí mật vào bên trong một thư mục mã nguồn git (dễ commit nhầm).
            if cwd.ancestors().any(|d| d.join(".git").exists()) {
                println!("Không tạo khoá ở đây: {} nằm trong một repo git. Chạy lệnh này ở thư mục khác (ví dụ Desktop).", cwd.display());
                return true;
            }
            let (sk, pk) = update::keygen();
            let text = update::keygen_text(spare, &sk, &pk);
            let file = cwd.join(if spare { "deskway-update-keys-spare.txt" } else { "deskway-update-keys.txt" });
            if file.exists() {
                println!("Đã có {}. Cất hoặc xoá file đó rồi chạy lại, để không ghi đè một khoá đang dùng.", file.display());
                return true;
            }
            match std::fs::write(&file, &text) {
                Ok(()) => println!("Đã ghi khoá vào {}", file.display()),
                Err(_) => println!("{text}"),
            }
            true
        }
        Some("--version") => {
            #[cfg(windows)]
            unsafe {
                windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS);
            }
            println!("Deskway {}", update::VERSION);
            let _ = std::fs::write("deskway-version.txt", update::VERSION);
            // Cho CI kiểm tra trước khi phát hành: bản này có địa chỉ cập nhật và khoá kiểm chữ ký không.
            let _ = std::fs::write("deskway-build.json", update::build_info().to_string());
            true
        }
        Some("--store-info") => {
            // Cho CI thử gói Microsoft Store: Deskway thấy mình ở gói nào, dữ liệu nằm đâu.
            if let Some(out) = a.get(2) {
                let _ = std::fs::write(out, store::info(a.get(3).is_some_and(|x| x == "startup")).to_string());
            }
            true
        }
        Some("--ext-list") => {
            // Cho CI thử: đọc tiện ích của một thư mục hồ sơ Chromium (bật/tắt, ghim) như thanh tiện ích, ghi ra file.
            if let (Some(dir), Some(out)) = (a.get(2), a.get(3)) {
                let l = import::installed_extensions(std::path::Path::new(dir));
                let _ = std::fs::write(out, serde_json::to_string(&l).unwrap_or_default());
            }
            true
        }
        Some("--register-browser") => {
            // Cho CI thử: đăng ký với Windows rồi ghi kết quả.
            let r = default_browser::register();
            let _ = std::fs::write("deskway-register.txt", format!("{r:?} registered={}", default_browser::registered()));
            true
        }
        Some("--update-sign") => {
            let (Some(dir), Some(ver)) = (a.get(2), a.get(3)) else {
                eprintln!("dùng: deskway --update-sign <thư mục> <phiên bản> [ghi chú] [địa chỉ file] [danh sách file đã bỏ]");
                std::process::exit(2);
            };
            let key = std::env::var("DESKWAY_UPDATE_KEY").unwrap_or_default();
            let notes = a.get(4).map(|s| s.as_str()).unwrap_or("");
            let base = a.get(5).map(|s| s.as_str()).unwrap_or("");
            // installer/removed-files.txt: file các bản trước có mà bản này bỏ, để máy người dùng xoá theo.
            let removed = match a.get(6).map(std::fs::read_to_string) {
                Some(Ok(t)) => update::read_removed(&t),
                Some(Err(e)) => {
                    eprintln!("Lỗi: không đọc được danh sách file đã bỏ: {e}");
                    std::process::exit(1);
                }
                None => vec![],
            };
            match update::sign_dir(std::path::Path::new(dir), ver, notes, base, &removed, &key) {
                Ok(()) => println!("Đã ký {dir} phiên bản {ver}"),
                Err(e) => {
                    eprintln!("Lỗi: {e}");
                    std::process::exit(1);
                }
            }
            true
        }
        Some("--ai-pack") => {
            // Cho CI: dựng và ký gói AI rời, khoá lấy từ DESKWAY_UPDATE_KEY như bản cập nhật.
            let (Some(src), Some(out), Some(ver)) = (a.get(2), a.get(3), a.get(4)) else {
                eprintln!("dùng: deskway --ai-pack <thư mục nguồn> <thư mục ra> <phiên bản>");
                std::process::exit(2);
            };
            let key = std::env::var("DESKWAY_UPDATE_KEY").unwrap_or_default();
            if let Err(e) = ai::pack::build(std::path::Path::new(src), std::path::Path::new(out), ver, &key) {
                eprintln!("Lỗi: {e}");
                std::process::exit(1);
            }
            true
        }
        _ => false,
    }
}

/// Chạy Deskway. `sandbox_info`: con trỏ sandbox Windows do bootstrap.exe của CEF đưa (rỗng nếu không có sandbox).
pub fn run(sandbox_info: *mut u8) {
    let _ = START.set(std::time::Instant::now());
    // Nhớ đường dẫn file chạy ngay từ đầu: lúc cập nhật, file này bị đổi tên sang .old.
    let exe_path = std::env::current_exe().ok();
    if release_tools() {
        return;
    }
    #[cfg(target_os = "macos")]
    let _loader = {
        let loader = library_loader::LibraryLoader::new(&std::env::current_exe().unwrap(), false);
        assert!(loader.load());
        loader
    };
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);

    let args = cef::args::Args::new();
    let Some(cmd_line) = args.as_cmd_line() else {
        eprintln!("Không đọc được dòng lệnh");
        return;
    };
    let is_browser = cmd_line.has_switch(Some(&CefString::from("type"))) != 1;

    let mut app = app::DeskwayApp::new();
    // Tiến trình con (render, GPU, mạng...) dừng ở đây.
    let code = execute_process(Some(args.as_main_args()), Some(&mut app), sandbox_info);
    if !is_browser {
        std::process::exit(code.max(0));
    }

    // Lần cập nhật trước bị ngắt giữa chừng, hoặc bản mới đã thử mà không mở được: chương trình cập nhật
    // sửa thư mục cài rồi tự mở lại Deskway. Bình thường thì chỉ dọn file cũ và chạy tiếp.
    if !update::startup(exe_path.as_deref()) {
        return;
    }
    // Bài thử "bản mới tắt ngang lúc mở": chỉ làm chính tiến trình này dừng.
    if std::env::var("DESKWAY_SELFTEST_CRASH_VERSION").is_ok_and(|v| v == update::VERSION) {
        std::process::exit(87);
    }
    let profile = settings::profile_dir();
    let _ = std::fs::create_dir_all(&profile);
    shell::set_profile(profile.clone());
    let s = settings::Settings::load(&profile);
    let english = s.language == "en";
    i18n::init(english);
    set_settings_global(s);
    shell::install_ui();
    if let Err(err) = ui::install_language(&profile, english) {
        eprintln!("Không ghi được giao diện ngôn ngữ: {err}");
    }
    safety::start(profile.clone());

    let user_data = profile.join("User Data");
    let data_guard = match browsing_data::StartupGuard::acquire(&profile) {
        Ok(g) => Some(g),
        Err(e) => {
            eprintln!("[deskway-clear] khoá hồ sơ: {:?}", e.kind());
            if e.kind() == std::io::ErrorKind::WouldBlock { return; }
            // Nếu không thể khoá hồ sơ thì không xoá gì; vẫn mở app như trước.
            browsing_data::mark_skipped(&profile);
            None
        }
    };
    if data_guard.as_ref().is_some_and(|g| g.can_clear()) {
        browsing_data::apply_pending(&profile);
    }
    let settings = Settings {
        // Sandbox Chromium: bật khi chạy qua bootstrap.exe (có sandbox_info); bản chạy thẳng file exe (Linux, thử) thì tắt.
        no_sandbox: sandbox_info.is_null() as i32,
        // Chỉ trình duyệt dịch theo yêu cầu dùng OSR 1×1; mọi tab vẫn dùng BrowserView.
        windowless_rendering_enabled: 1,
        root_cache_path: CefString::from(user_data.to_string_lossy().as_ref()),
        cache_path: CefString::from(user_data.join("Default").to_string_lossy().as_ref()),
        persist_session_cookies: 1,
        locale: CefString::from(if english { "en-US" } else { "vi" }),
        accept_language_list: CefString::from(if english { "en-US,en" } else { "vi-VN,vi,en-US,en" }),
        background_color: 0xFF1E1E22,
        log_severity: LogSeverity::WARNING,
        log_file: CefString::from(profile.join("deskway.log").to_string_lossy().as_ref()),
        ..Default::default()
    };
    if initialize(Some(args.as_main_args()), Some(&settings), Some(&mut app), sandbox_info) != 1 {
        // Thường là do một Deskway khác đang chạy cùng hồ sơ: nó đã nhận lệnh mở. Nó kẹt không có cửa sổ
        // thì dọn nó và mở lại, để người dùng không phải End task.
        instance::rescue_if_stuck(exe_path.as_deref());
        return;
    }
    if data_guard.as_ref().is_some_and(|g| !g.can_clear()) {
        browsing_data::mark_skipped(&profile);
    }
    let _data_use_lock = data_guard.and_then(|g| g.initialized());
    trace_input::start(&profile);
    run_message_loop();
    // Tắt CEF có thể kẹt (còn trình duyệt chưa đóng): quá 8 giây thì thôi chờ, vẫn cập nhật và thoát.
    let exe2 = exe_path.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(8));
        finish(exe2);
    });
    if handlers::browser_count() <= 0 {
        shutdown();
    }
    finish(exe_path);
}

/// Việc cuối khi tắt: thay file nếu có bản cập nhật đã tải, mở lại nếu cần, rồi thoát. Chỉ chạy một lần.
fn finish(exe_path: Option<std::path::PathBuf>) {
    static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ONCE.swap(true, std::sync::atomic::Ordering::SeqCst) {
        // Luồng kia đang làm: chờ nó xong (nó sẽ thoát tiến trình).
        loop { std::thread::sleep(std::time::Duration::from_secs(60)); }
    }
    FINISHING.store(true, std::sync::atomic::Ordering::SeqCst);
    // Có bản cập nhật đã tải xong: deskway-update.exe thay file sau khi tiến trình này tắt, và lo cả việc mở lại.
    let restart = RESTART_AFTER_EXIT.load(std::sync::atomic::Ordering::SeqCst);
    let handled = update::at_exit(exe_path.as_deref(), restart);
    if restart && !handled {
        if let Some(exe) = exe_path {
            if let Err(e) = std::process::Command::new(&exe).spawn() {
                eprintln!("Không mở lại được {}: {e}", exe.display());
            }
        }
    }
    // Mọi việc cần ghi đã xong (phiên, cookie, cập nhật). Thoát thẳng, không chạy phần dọn của các
    // thư viện: CEF còn trang mở thì phần dọn đó có thể gọi ngược vào Deskway rồi treo hoặc tắt ngang.
    shell::leak_at_exit();
    {
        use std::io::Write;
        let _ = std::io::stdout().flush();
        let _ = std::io::stderr().flush();
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        TerminateProcess(GetCurrentProcess(), 0);
    }
    std::process::exit(0);
}


/// Lối vào cho bootstrap.exe của CEF (sandbox Windows, CEF M138+): Deskway.exe là bootstrap.exe đổi tên,
/// nạp Deskway.dll (thư viện này) và gọi hàm này với thông tin sandbox.
#[cfg(windows)]
#[no_mangle]
pub extern "C" fn RunWinMain(
    _instance: *mut std::ffi::c_void,
    _cmd_line: *const u16,
    _show: i32,
    sandbox_info: *mut std::ffi::c_void,
    _version_info: *mut std::ffi::c_void,
) -> i32 {
    run(sandbox_info as *mut u8);
    0
}
