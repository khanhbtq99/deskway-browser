//! `deskway-update.exe`: thay file khi Deskway đã tắt, thử bản mới, và quay lại bản cũ nếu bản mới không chạy.
//!
//! Là chương trình riêng, không cần Deskway.dll hay libcef.dll, nên vẫn chạy được khi hai file đó đang dở dang.
//! Deskway chép nó ra `.update/helper` rồi mới chạy; thư mục cài suy từ chính chỗ nó đang đứng.
//!
//! - `apply`: đợi Deskway tắt, cài bản đã tải.
//! - `recover`: lần thay file trước bị ngắt (mất điện), trả về bản cũ. Windows tự chạy lệnh này ở lần đăng nhập
//!   kế tiếp (khoá RunOnce đặt ngay trước khi thay file, xoá ngay sau đó), kể cả khi Deskway.exe đang thiếu.
//! - `giveup`: bản mới đã thử mở nhiều lần không được, quay lại bản cũ.
//! - `verify <file kết quả>`: so thư mục cài với bản kê đã ký (dùng trong bài thử).
#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

#[path = "update_core.rs"]
#[allow(dead_code)]
mod update_core;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use update_core::*;

/// Chờ bản mới nạp thử (không cửa sổ). Lần đầu phần mềm diệt virus có thể quét 300 MB thư viện.
const HEALTH_SECS: u64 = 90;
/// Chờ thanh bên của bản mới hiện lên (bài thử rút ngắn bằng DESKWAY_UPDATE_WATCH_SECS).
const WATCH_SECS: u64 = 120;

struct Args {
    cmd: String,
    exe: String,
    pid: Option<u32>,
    restart: bool,
    rest: Vec<String>,
}

fn args() -> Args {
    let mut a = Args { cmd: String::new(), exe: String::new(), pid: None, restart: false, rest: vec![] };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        match x.as_str() {
            "--exe" => a.exe = it.next().unwrap_or_default(),
            "--pid" => a.pid = it.next().and_then(|p| p.parse().ok()),
            "--restart" => a.restart = true,
            _ if a.cmd.is_empty() => a.cmd = x,
            _ => a.rest.push(x),
        }
    }
    a
}

/// `<cài>/.update/helper/deskway-update.exe` → `<cài>`. Chạy thẳng từ thư mục cài thì là chính thư mục đó.
fn install_from(me: &Path) -> Option<PathBuf> {
    let dir = me.parent()?;
    let up = dir.parent();
    if dir.file_name()? == "helper" && up.and_then(|u| u.file_name()).map(|n| n == ".update").unwrap_or(false) {
        return up?.parent().map(|p| p.to_path_buf());
    }
    Some(dir.to_path_buf())
}

fn main() {
    let a = args();
    let Some(me) = std::env::current_exe().ok() else { return };
    let Some(install) = install_from(&me) else { return };
    let keys = trusted_keys();
    if a.cmd == "verify" {
        let out = match verify_install(&install, &keys) {
            Ok((version, bad)) => serde_json::json!({ "version": version, "bad": bad, "pending": journal(&install).is_some() }),
            Err(e) => serde_json::json!({ "error": e, "pending": journal(&install).is_some() }),
        };
        if let Some(f) = a.rest.first() {
            let _ = std::fs::write(f, out.to_string());
        }
        return;
    }
    if !matches!(a.cmd.as_str(), "apply" | "recover" | "giveup") {
        return;
    }
    // Giữ khoá ngay từ đầu: người dùng mở lại Deskway lúc này thì nó đợi.
    let Some(apply_lock) = lock_wait(&install, APPLY_LOCK, 60) else { return };
    if let Some(pid) = a.pid {
        os::wait_exit(pid, 30);
    }
    let Some(guard) = lock_wait(&install, LOCK, 60) else { return };
    let mut st = Steps::from_env();
    let exe_name = if a.exe.is_empty() { journal(&install).map(|j| j.exe).unwrap_or_default() } else { a.exe.clone() };
    let exe = safe_rel(&exe_name).map(|r| install.join(r));

    let mut trial = false;
    let ok = match a.cmd.as_str() {
        "apply" => {
            os::arm_recovery(&me);
            match repair(&install, &mut st).and_then(|_| apply(&install, &exe_name, VERSION, &keys, &mut st)) {
                Ok(j) => {
                    log(&install, &format!("đã thay file từ {} lên {} ({} file)", j.from, j.to, j.ops.len()));
                    let exe = install.join(&j.exe);
                    match health(&install, &exe, &j.to) {
                        Ok(()) => {
                            os::refresh_icons();
                            trial = true;
                            true
                        }
                        Err(e) => back(&install, &e, 3, &mut st),
                    }
                }
                Err(e) => {
                    log(&install, &format!("chưa cài được bản mới: {e}"));
                    // Còn nhật ký dở nghĩa là chưa trả lại được bản cũ.
                    journal(&install).is_none_or(|j| j.phase == Phase::Trial)
                }
            }
        }
        "recover" => match repair(&install, &mut st) {
            Ok(()) => true,
            Err(e) => {
                log(&install, &format!("chưa sửa được: {e}"));
                false
            }
        },
        _ => match journal(&install).map(|j| j.phase) {
            Some(Phase::Trial) => back(&install, "bản mới không mở lên được", 3, &mut st),
            Some(_) => repair(&install, &mut st).is_ok(),
            None => true,
        },
    };
    if ok {
        os::disarm_recovery();
    }
    drop(guard);
    drop(apply_lock);
    if !ok {
        // Không tự mở lại (sẽ lặp mãi). Nhật ký và mọi file vẫn còn, lần mở sau thử sửa tiếp.
        if a.restart {
            os::tell("Deskway chưa hoàn tất được lần cập nhật vừa rồi.\n\nThử khởi động lại máy rồi mở Deskway. Nếu vẫn không được, cài lại bằng Deskway-Setup.exe. Tab, mật khẩu và cài đặt của bạn không bị ảnh hưởng.");
        }
        std::process::exit(1);
    }
    if !a.restart {
        return;
    }
    let Some(exe) = exe else { return };
    let child = match start(&exe) {
        Ok(c) => c,
        Err(e) => {
            log(&install, &format!("không mở được Deskway: {e}"));
            if trial && fall_back(&install, "không chạy được file mới", &mut st) {
                let _ = start(&exe);
            }
            return;
        }
    };
    if trial {
        if let Some(why) = watch(&install, child) {
            if fall_back(&install, &why, &mut st) {
                let _ = start(&exe);
            }
        }
    }
}

fn start(exe: &Path) -> std::io::Result<Child> {
    let mut c = Command::new(exe);
    if let Some(d) = exe.parent() {
        c.current_dir(d);
    }
    c.spawn()
}

/// Còn dấu vết của lần thay file bị ngắt thì trả về bản cũ trước.
fn repair(install: &Path, st: &mut Steps) -> Result<(), Fail> {
    match journal(install) {
        Some(j) if j.phase != Phase::Trial => {
            let j = rollback(install, st)?;
            record_failure(install, &j.to, 1);
            log(install, &format!("lần cập nhật lên {} bị ngắt giữa chừng, đã trả về bản {}", j.to, j.from));
            Ok(())
        }
        _ => Ok(()),
    }
}

fn back(install: &Path, why: &str, points: u32, st: &mut Steps) -> bool {
    match give_up(install, why, points, st) {
        Ok(_) => true,
        Err(e) => {
            log(install, &format!("chưa quay lại được bản cũ: {e}"));
            false
        }
    }
}

/// Quay lại bản cũ khi đã nhả khoá (lúc đang theo dõi bản mới).
fn fall_back(install: &Path, why: &str, st: &mut Steps) -> bool {
    let Some(_a) = lock_wait(install, APPLY_LOCK, 30) else { return false };
    let Some(_g) = lock_wait(install, LOCK, 30) else { return false };
    if journal(install).map(|j| j.phase) != Some(Phase::Trial) {
        return false;
    }
    back(install, why, 3, st)
}

/// Nạp thử bản mới: Deskway.exe, Deskway.dll và libcef.dll phải nạp được cùng nhau và báo đúng phiên bản.
fn health(install: &Path, exe: &Path, version: &str) -> Result<(), String> {
    let out = update_dir(install).join("health.txt");
    let _ = std::fs::remove_file(&out);
    // Nhân ghi debug.log vào thư mục cài khi nạp không được: đọc lấy lý do rồi dọn, trừ khi file có sẵn từ trước.
    let debug = install.join("debug.log");
    let had_debug = debug.exists();
    // Bản hỏng thì Windows không hiện hộp lỗi, chỉ báo mã lỗi về đây.
    let quiet = os::quiet_errors(None);
    let spawned = Command::new(exe).arg("--update-health").arg(&out).current_dir(install).spawn();
    os::quiet_errors(Some(quiet));
    let mut c = spawned.map_err(|e| format!("bản mới không chạy được: {e}"))?;
    let t = Instant::now();
    let code = loop {
        match c.try_wait() {
            Ok(Some(s)) => break s.to_string(),
            Ok(None) if t.elapsed().as_secs() < HEALTH_SECS => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                os::kill_tree(&mut c);
                break "quá lâu".into();
            }
        }
    };
    let got = std::fs::read_to_string(&out).unwrap_or_default();
    let _ = std::fs::remove_file(&out);
    if !had_debug {
        if let Ok(b) = std::fs::read(&debug) {
            log(install, String::from_utf8_lossy(&b).trim());
            let _ = std::fs::remove_file(&debug);
        }
    }
    if got.trim() == version {
        Ok(())
    } else {
        Err(format!("bản mới nạp thử không được ({code})"))
    }
}

/// Theo dõi lần mở đầu của bản mới. Trả về lý do nếu phải quay lại bản cũ.
fn watch(install: &Path, mut c: Child) -> Option<String> {
    let limit = std::env::var("DESKWAY_UPDATE_WATCH_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(WATCH_SECS);
    let t = Instant::now();
    loop {
        // Bản mới tự xoá nhật ký khi thanh bên đã hiện.
        if journal(install).is_none() {
            return None;
        }
        match c.try_wait() {
            // Tắt đàng hoàng khi chưa kịp ghi nhận: để lần mở sau quyết định.
            Ok(Some(s)) if s.success() => return None,
            Ok(Some(s)) => return Some(format!("bản mới tắt ngang ({s})")),
            _ => {}
        }
        if t.elapsed().as_secs() >= limit {
            os::kill_tree(&mut c);
            std::thread::sleep(Duration::from_secs(1));
            return Some("bản mới không hiện giao diện".into());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(windows)]
mod os {
    use std::path::Path;
    use std::process::{Child, Command};
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};

    const RUN_ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
    /// Dấu ! ở đầu: Windows chỉ xoá mục này sau khi lệnh chạy xong.
    const NAME: &str = "!DeskwayRecover";

    pub fn wait_exit(pid: u32, secs: u32) {
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if !h.is_null() {
                WaitForSingleObject(h, secs * 1000);
                CloseHandle(h);
            }
        }
    }

    pub fn arm_recovery(me: &Path) {
        let cmd = format!("\"{}\" recover", me.display());
        // Windows bỏ qua lệnh RunOnce dài hơn 260 ký tự. Lúc đó còn đường thứ hai: Deskway tự sửa khi được mở.
        if cmd.encode_utf16().count() > 260 {
            return;
        }
        if let Ok((k, _)) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(RUN_ONCE) {
            let _ = k.set_value(NAME, &cmd);
        }
    }

    pub fn disarm_recovery() {
        if let Ok(k) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey_with_flags(RUN_ONCE, winreg::enums::KEY_SET_VALUE) {
            let _ = k.delete_value(NAME);
        }
    }

    /// None: tắt hộp lỗi cho tiến trình con sắp mở, trả về chế độ cũ. Some: đặt lại chế độ cũ.
    pub fn quiet_errors(back: Option<u32>) -> u32 {
        use windows_sys::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SEM_NOOPENFILEERRORBOX};
        unsafe { SetErrorMode(back.unwrap_or(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX)) }
    }

    pub fn kill_tree(c: &mut Child) {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &c.id().to_string()]).creation_flags(0x0800_0000).status();
        let _ = c.kill();
        let _ = c.wait();
    }

    /// Bản mới có thể đổi icon của Deskway.exe: báo Explorer vẽ lại.
    pub fn refresh_icons() {
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) }
    }

    pub fn tell(msg: &str) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK};
        if std::env::var_os("DESKWAY_UPDATE_SELFTEST").is_some() {
            return;
        }
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        unsafe {
            MessageBoxW(std::ptr::null_mut(), w(msg).as_ptr(), w("Deskway").as_ptr(), MB_OK | MB_ICONWARNING);
        }
    }
}

#[cfg(not(windows))]
mod os {
    use std::path::Path;
    use std::process::Child;

    pub fn wait_exit(pid: u32, secs: u32) {
        for _ in 0..secs * 10 {
            let alive = std::fs::read_to_string(format!("/proc/{pid}/stat")).map(|s| !s.contains(") Z")).unwrap_or(false);
            if !alive {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    pub fn arm_recovery(_me: &Path) {}
    pub fn disarm_recovery() {}
    pub fn quiet_errors(_back: Option<u32>) -> u32 {
        0
    }
    pub fn kill_tree(c: &mut Child) {
        let _ = c.kill();
        let _ = c.wait();
    }
    pub fn refresh_icons() {}
    pub fn tell(msg: &str) {
        eprintln!("{msg}");
    }
}
