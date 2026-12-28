//! Phím tắt đổi được (như Zen): tên lệnh, nhãn, mã lệnh của cửa sổ, tổ hợp mặc định.

use crate::shell::acc;

/// (tên lưu trong cài đặt, nhãn hiện ở trang cài đặt, mã lệnh, tổ hợp mặc định)
pub const SHORTCUTS: &[(&str, &str, i32, &str)] = &[
    ("new_tab", "Tab mới", acc::NEW_TAB, "Ctrl+T"),
    ("focus_bar", "Thanh lệnh", acc::FOCUS_BAR, "Ctrl+L"),
    ("close_tab", "Đóng tab", acc::CLOSE_TAB, "Ctrl+W"),
    ("reopen", "Mở lại tab vừa đóng", acc::REOPEN, "Ctrl+Shift+T"),
    ("next", "Tab kế tiếp", acc::NEXT, "Ctrl+Tab"),
    ("prev", "Tab trước đó", acc::PREV, "Ctrl+Shift+Tab"),
    ("reload", "Tải lại trang", acc::RELOAD, "Ctrl+R"),
    ("reload_f5", "Tải lại trang (phím thứ hai)", acc::RELOAD_F5, "F5"),
    ("back", "Lùi", acc::BACK, "Alt+Left"),
    ("forward", "Tiến", acc::FORWARD, "Alt+Right"),
    ("space_next", "Không gian kế tiếp", acc::SPACE_NEXT, "Ctrl+Alt+Right"),
    ("space_prev", "Không gian trước đó", acc::SPACE_PREV, "Ctrl+Alt+Left"),
    ("clear_space", "Dọn tab chưa ghim", acc::CLEAR_SPACE, "Ctrl+Shift+K"),
    ("private", "Không gian riêng tư", acc::PRIVATE, "Ctrl+Shift+N"),
    ("new_window", "Cửa sổ mới", acc::NEW_WINDOW, "Ctrl+N"),
    ("desk", "Mặt bàn", acc::DESK, "Ctrl+Shift+E"),
    ("ai", "Bảng AI", acc::AI, "Ctrl+Shift+A"),
    ("split", "Chia đôi màn hình", acc::SPLIT, "Ctrl+Shift+D"),
    ("split_grid", "Chia lưới", acc::SPLIT_GRID, "Ctrl+Alt+G"),
    ("split_cols", "Chia cột", acc::SPLIT_COLS, "Ctrl+Alt+V"),
    ("split_rows", "Chia hàng", acc::SPLIT_ROWS, "Ctrl+Alt+H"),
    ("unsplit", "Thôi chia màn hình", acc::UNSPLIT, "Ctrl+Alt+U"),
    ("pin", "Ghim tab", acc::PIN, "Ctrl+Shift+P"),
    ("compact", "Thu gọn thanh bên", acc::COMPACT, "Ctrl+Shift+S"),
    ("copy_url", "Chép địa chỉ", acc::COPY_URL, "Ctrl+Shift+C"),
    ("copy_md", "Chép địa chỉ dạng Markdown", acc::COPY_MD, "Ctrl+Alt+Shift+C"),
    ("find", "Tìm trong trang", acc::FIND, "Ctrl+F"),
    ("bookmark", "Thêm hoặc bỏ dấu trang", acc::BOOKMARK, "Ctrl+D"),
    ("history", "Lịch sử", acc::HISTORY, "Ctrl+H"),
    ("bookmarks", "Dấu trang", acc::BOOKMARKS, "Ctrl+Shift+O"),
    ("print", "In trang", acc::PRINT, "Ctrl+P"),
    ("zoom_in", "Phóng to", acc::ZOOM_IN, "Ctrl+="),
    ("zoom_out", "Thu nhỏ", acc::ZOOM_OUT, "Ctrl+-"),
    ("zoom_reset", "Về cỡ 100%", acc::ZOOM_RESET, "Ctrl+0"),
    ("fullscreen", "Toàn màn hình", acc::FULLSCREEN, "F11"),
    ("devtools", "Công cụ nhà phát triển", acc::DEVTOOLS, "F12"),
];

/// Nhãn chỉ dịch khi gửi ra giao diện; tên lệnh và tổ hợp vẫn giữ nguyên.
pub fn localized_label(key: &str) -> &str {
    crate::i18n::tr(key)
}

/// "Ctrl+Shift+K" → (mã phím Windows, shift, ctrl, alt). Phải có Ctrl hoặc Alt, trừ phím F.
pub fn parse(combo: &str) -> Option<(i32, i32, i32, i32)> {
    let (mut sh, mut ct, mut al) = (0, 0, 0);
    let mut key = None;
    for part in combo.split('+').map(str::trim) {
        let p = part.to_ascii_lowercase();
        match p.as_str() {
            "ctrl" | "control" => ct = 1,
            "shift" => sh = 1,
            "alt" => al = 1,
            "" => {
                // "Ctrl++" : phím cộng.
                if key.is_none() && combo.ends_with("++") {
                    key = Some(0xBB);
                }
            }
            _ => {
                if key.is_some() {
                    return None;
                }
                key = Some(key_code(&p)?);
            }
        }
    }
    let key = key?;
    let is_f = (0x70..=0x7B).contains(&key);
    if !is_f && ct == 0 && al == 0 {
        return None;
    }
    Some((key, sh, ct, al))
}

fn key_code(p: &str) -> Option<i32> {
    let b = p.as_bytes();
    if b.len() == 1 {
        let c = b[0];
        return match c {
            b'a'..=b'z' => Some((c - b'a') as i32 + 0x41),
            b'0'..=b'9' => Some((c - b'0') as i32 + 0x30),
            b'=' => Some(0xBB),
            b'-' => Some(0xBD),
            b',' => Some(0xBC),
            b'.' => Some(0xBE),
            b'/' => Some(0xBF),
            b';' => Some(0xBA),
            b'[' => Some(0xDB),
            b']' => Some(0xDD),
            b'\\' => Some(0xDC),
            b'\'' => Some(0xDE),
            b'`' => Some(0xC0),
            _ => None,
        };
    }
    if let Some(n) = p.strip_prefix('f').and_then(|n| n.parse::<i32>().ok()) {
        return (1..=12).contains(&n).then_some(0x6F + n);
    }
    Some(match p {
        "tab" => 0x09,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "enter" => 0x0D,
        "space" => 0x20,
        "backspace" => 0x08,
        "delete" => 0x2E,
        "insert" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        _ => return None,
    })
}

/// Tổ hợp đang dùng cho mỗi lệnh: tổ hợp người dùng đặt (chuỗi rỗng là tắt), không thì mặc định.
pub fn effective(over: &std::collections::BTreeMap<String, String>) -> Vec<(&'static str, &'static str, i32, String)> {
    SHORTCUTS
        .iter()
        .map(|(name, label, id, def)| (*name, *label, *id, over.get(*name).cloned().unwrap_or_else(|| def.to_string())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_override_collides_with_default_until_previous_binding_is_disabled() {
        let mut overrides = std::collections::BTreeMap::new();
        let owners = |settings: &std::collections::BTreeMap<String, String>| {
            effective(settings)
                .into_iter()
                .filter(|(_, _, _, combo)| parse(combo) == Some((0x57, 0, 1, 0)))
                .map(|(name, _, _, _)| name)
                .collect::<Vec<_>>()
        };
        assert_eq!(owners(&overrides), vec!["close_tab"]);
        overrides.insert("new_tab".into(), "control + w".into());
        assert_eq!(owners(&overrides), vec!["new_tab", "close_tab"]);
        overrides.insert("close_tab".into(), String::new());
        assert_eq!(owners(&overrides), vec!["new_tab"]);
    }

    #[test]
    fn defaults_parse_and_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for (name, _, _, def) in SHORTCUTS {
            let k = parse(def).unwrap_or_else(|| panic!("{name}: {def}"));
            assert!(seen.insert(k), "trùng phím {def}");
        }
        assert_eq!(parse("Ctrl+Shift+K"), Some((0x4B, 1, 1, 0)));
        assert_eq!(parse("Alt+Left"), Some((0x25, 0, 0, 1)));
        assert_eq!(parse("F5"), Some((0x74, 0, 0, 0)));
        assert_eq!(parse("K"), None);
        assert_eq!(parse("Ctrl+Shift+K+J"), None);
    }
}
