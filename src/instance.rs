//! Mở Deskway khi một tiến trình Deskway cũ còn chạy mà không có cửa sổ (đóng chưa xong hay bị kẹt).
//! Trước đây người dùng phải End task. Giờ lần mở mới đợi một lúc; tiến trình cũ vẫn không hiện cửa sổ
//! thì dọn nó và mở lại.

#[cfg(windows)]
mod win {
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, FILETIME, HWND, LPARAM};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_TERMINATE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible};

    fn image_path(pid: u32) -> Option<String> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut n = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n);
            CloseHandle(h);
            (ok != 0).then(|| String::from_utf16_lossy(&buf[..n as usize]))
        }
    }

    /// Mọi tiến trình (pid, pid cha) đang chạy.
    fn processes() -> Vec<(u32, u32)> {
        let mut out = vec![];
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap as isize == -1 {
                return out;
            }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut e);
            while ok != 0 {
                out.push((e.th32ProcessID, e.th32ParentProcessID));
                ok = Process32NextW(snap, &mut e);
            }
            CloseHandle(snap);
        }
        out
    }

    /// Tiến trình chính của các Deskway khác cùng file chạy (tiến trình con có cha là Deskway, bỏ qua).
    pub fn other_main_pids(exe: &Path) -> Vec<u32> {
        let me = std::process::id();
        let exe = exe.to_string_lossy().to_lowercase();
        let all = processes();
        let ours: Vec<u32> = all
            .iter()
            .filter(|(p, _)| *p != me && image_path(*p).map(|s| s.to_lowercase() == exe).unwrap_or(false))
            .map(|(p, _)| *p)
            .collect();
        all.iter()
            .filter(|(p, parent)| ours.contains(p) && !ours.contains(parent))
            .map(|(p, _)| *p)
            .collect()
    }

    pub fn children_of(pid: u32, exe: &Path) -> Vec<u32> {
        let exe = exe.to_string_lossy().to_lowercase();
        processes()
            .into_iter()
            .filter(|(p, parent)| *parent == pid && image_path(*p).map(|s| s.to_lowercase() == exe).unwrap_or(false))
            .map(|(p, _)| p)
            .collect()
    }

    pub fn has_visible_window(pid: u32) -> bool {
        struct Find {
            pid: u32,
            found: bool,
        }
        unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
            let f = &mut *(l as *mut Find);
            let mut p = 0u32;
            GetWindowThreadProcessId(h, &mut p);
            if p == f.pid && IsWindowVisible(h) != 0 {
                f.found = true;
                return 0;
            }
            1
        }
        let mut f = Find { pid, found: false };
        unsafe {
            EnumWindows(Some(cb), &mut f as *mut Find as LPARAM);
        }
        f.found
    }

    /// Số giây tiến trình đã chạy.
    pub fn age_secs(pid: u32) -> Option<u64> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
            let (mut c, mut e, mut k, mut u) = (z, z, z, z);
            let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u);
            CloseHandle(h);
            if ok == 0 {
                return None;
            }
            let created = ((c.dwHighDateTime as u64) << 32 | c.dwLowDateTime as u64) / 10_000_000;
            // FILETIME tính từ 1601; đổi sang Unix.
            let created = created.checked_sub(11_644_473_600)?;
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            Some(now.saturating_sub(created))
        }
    }

    /// Bộ nhớ riêng (như cột "Bộ nhớ" của Task Manager) của Deskway và mọi tiến trình con, cháu, tính MB.
    pub fn app_private_mb() -> u32 {
        use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
        let me = std::process::id();
        let all = processes();
        let mut ours = vec![me];
        let mut i = 0;
        while i < ours.len() {
            let p = ours[i];
            for (c, parent) in &all {
                if *parent == p && !ours.contains(c) && *c != 0 {
                    ours.push(*c);
                }
            }
            i += 1;
        }
        let mut bytes: u64 = 0;
        for pid in ours {
            unsafe {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if h.is_null() {
                    continue;
                }
                let mut c: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
                c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
                if K32GetProcessMemoryInfo(h, &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, c.cb) != 0 {
                    bytes += c.PrivateUsage as u64;
                }
                CloseHandle(h);
            }
        }
        (bytes / (1024 * 1024)) as u32
    }

    pub fn kill(pid: u32) {
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if !h.is_null() {
                TerminateProcess(h, 1);
                CloseHandle(h);
            }
        }
    }
}

/// Lần mở này gặp Deskway cũ đang chạy (CEF đã gửi lệnh mở sang nó). Đợi nó hiện cửa sổ; nếu nó không có
/// cửa sổ nào sau vài giây và đã chạy đủ lâu (không phải đang khởi động dở) thì dọn nó rồi mở lại.
pub fn rescue_if_stuck(exe: Option<&std::path::Path>) {
    #[cfg(windows)]
    {
        let Some(exe) = exe else { return };
        let log = crate::settings::profile_dir().join("deskway-instance.log");
        let note = |m: &str| {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
                let _ = writeln!(f, "{} {m}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
            }
        };
        for _ in 0..16 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let others = win::other_main_pids(exe);
            if others.iter().any(|p| win::has_visible_window(*p)) {
                return; // Deskway cũ đã đưa cửa sổ lên.
            }
        }
        let others = win::other_main_pids(exe);
        if others.is_empty() {
            // Deskway cũ đã thoát trong lúc đợi (có thể nó đang tự mở lại): mở lại nếu chưa ai mở.
            std::thread::sleep(std::time::Duration::from_millis(1500));
            if win::other_main_pids(exe).is_empty() {
                note("tiến trình cũ đã thoát, mở lại");
                let _ = std::process::Command::new(exe).spawn();
            }
            return;
        }
        let mut killed = false;
        for p in others {
            if win::has_visible_window(p) || win::age_secs(p).map(|a| a < 25).unwrap_or(true) {
                continue;
            }
            note(&format!("tiến trình cũ {p} không có cửa sổ, dọn"));
            for c in win::children_of(p, exe) {
                win::kill(c);
            }
            win::kill(p);
            killed = true;
        }
        if killed {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let _ = std::process::Command::new(exe).spawn();
        }
    }
    #[cfg(not(windows))]
    let _ = exe;
}

/// RAM của cả Deskway (mọi tiến trình), MB; 0 khi không đọc được.
pub fn app_private_mb() -> u32 {
    #[cfg(windows)]
    {
        win::app_private_mb()
    }
    #[cfg(not(windows))]
    {
        0
    }
}
