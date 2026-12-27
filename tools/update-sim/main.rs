//! Deskway giả cho bài thử `ci/update-sim.py`: dùng đúng mã khởi động và ghi nhận của tự cập nhật, không có CEF.
//! "Deskway.dll" cạnh nó là file chữ: dòng đầu là phiên bản, dòng hai là cách cư xử (ok, nohealth, crash, hang).
#[path = "../../src/update_core.rs"]
#[allow(dead_code)]
mod update_core;
use std::process::Command;
use update_core::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("keygen") => {
            let (sk, pk) = keygen();
            println!("{sk} {pk}");
            return;
        }
        Some("sign") => {
            // sign <thư mục> <phiên bản> <danh sách bỏ, cách nhau bằng dấu phẩy>; khoá trong SIM_KEY.
            let removed: Vec<String> = a.get(4).map(|s| s.split(',').filter(|x| !x.is_empty()).map(str::to_string).collect()).unwrap_or_default();
            sign_dir(a[2].as_ref(), &a[3], "", "", &removed, &std::env::var("SIM_KEY").unwrap()).unwrap();
            return;
        }
        _ => {}
    }
    let exe = std::env::current_exe().unwrap();
    let install = exe.parent().unwrap().to_path_buf();
    let dll = std::fs::read_to_string(install.join("Deskway.dll")).unwrap_or_default();
    let (version, mode) = dll.split_once('\n').unwrap_or((dll.as_str(), "ok"));
    let (version, mode) = (version.trim(), mode.trim());
    if a.get(1).map(String::as_str) == Some("--update-health") {
        // Deskway.exe và Deskway.dll khác bản thì không nạp được, như thật.
        if mode == "nohealth" || std::fs::read_to_string(install.join("libcef.dll")).unwrap_or_default().trim() != version {
            std::process::exit(3);
        }
        std::fs::write(&a[2], version).unwrap();
        return;
    }
    let say = |m: &str| {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(std::env::var("SIM_LOG").unwrap()).unwrap();
        writeln!(f, "{version} {m}").unwrap();
    };
    let state = at_startup(&install, version);
    if matches!(state, Startup::Repair | Startup::GiveUp) {
        say(if state == Startup::Repair { "repair" } else { "giveup" });
        let copy = helper_copy(&install).unwrap();
        let cmd = if state == Startup::Repair { "recover" } else { "giveup" };
        Command::new(copy).arg(cmd).arg("--exe").arg(exe.file_name().unwrap()).arg("--pid").arg(std::process::id().to_string()).arg("--restart").spawn().unwrap();
        return;
    }
    match mode {
        "crash" => {
            say("crash");
            std::process::exit(87);
        }
        "hang" => std::thread::sleep(std::time::Duration::from_secs(600)),
        _ => {}
    }
    commit(&install);
    say("open");
}
