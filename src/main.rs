//! Deskway chạy thẳng (không qua bootstrap.exe): Linux, bản thử, công cụ dòng lệnh. Sandbox Chromium tắt ở đường này.
#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

fn main() {
    deskway_core::run(std::ptr::null_mut());
}
