//! Ngôn ngữ cố định trong một phiên, không cần khoá khi dịch.
use std::sync::OnceLock;
static ENGLISH: OnceLock<bool> = OnceLock::new();

pub fn init(english: bool) {
    let _ = ENGLISH.set(english);
}

pub fn english() -> bool {
    ENGLISH.get().copied().unwrap_or(false)
}

pub fn tr(key: &str) -> &str {
    if !english() {
        return key;
    }
    match key {
        "Thư viện" => "Library",
        "Trang bắt đầu" => "Start page",
        _ => key,
    }
}

/// Thay một lượt để tên do người dùng đặt không bị dịch tiếp.
pub fn format(key: &str, values: &[(&str, &str)]) -> String {
    let mut rest = tr(key);
    let mut result = String::new();
    while let Some((before, tail)) = rest.split_once('{') {
        result.push_str(before);
        let Some((name, after)) = tail.split_once('}') else {
            result.push('{');
            rest = tail;
            break;
        };
        if let Some((_, value)) = values.iter().find(|(k, _)| *k == name) {
            result.push_str(value);
        } else {
            result.push('{');
            result.push_str(name);
            result.push('}');
        }
        rest = after;
    }
    result + rest
}

#[cfg(windows)]
pub fn windows_language() -> u16 {
    // Không có tham số hay con trỏ đầu vào.
    unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }
}

#[cfg(not(windows))]
pub fn windows_language() -> u16 {
    0
}

#[test]
fn substitute_once() {
    assert_eq!(format("{a} {b}", &[("a", "{b}"), ("b", "42")]), "{b} 42");
    assert_eq!(tr("Thư viện"), "Thư viện");
}
