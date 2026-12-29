//! Phím tắt đổi được (như Zen): tên lệnh, nhãn, mã lệnh của cửa sổ, tổ hợp mặc định.

use crate::shell::acc;
use std::collections::{BTreeMap, HashSet};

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
    ("tab_search", "Tìm tab đang mở", acc::TAB_SEARCH, "Ctrl+Shift+F"),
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
    let combo = combo.trim();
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

/// Cùng một mã phím/modifier luôn có cùng cách viết như trong trang Cài đặt.
fn canonical(combo: &str) -> String {
    let Some((key, sh, ct, al)) = parse(combo) else { return String::new() };
    let key = match key {
        0x30..=0x39 | 0x41..=0x5A => (key as u8 as char).to_string(),
        0x70..=0x7B => format!("F{}", key - 0x6F),
        _ => {
            let names = ["Tab", "Left", "Up", "Right", "Down", "Enter", "Space",
                "Backspace", "Delete", "Insert", "Home", "End", "PageUp", "PageDown",
                "=", "-", ",", ".", "/", ";", "[", "]", "\\", "'", "`"];
            names.into_iter().find(|n| key_code(&n.to_ascii_lowercase()) == Some(key))
                .unwrap_or_default().to_string()
        }
    };
    let mut parts = Vec::with_capacity(4);
    if ct != 0 { parts.push("Ctrl"); }
    if al != 0 { parts.push("Alt"); }
    if sh != 0 { parts.push("Shift"); }
    parts.push(&key);
    parts.join("+")
}

/// Khi nạp: ưu tiên phím tuỳ chỉnh hơn mặc định. Khi sửa: lệnh vừa đổi
/// (kể cả đặt lại mặc định) thắng lệnh cũ. Nếu có nhiều thay đổi trùng nhau,
/// dùng thứ tự SHORTCUTS cố định vì file không ghi thời điểm gán từng phím.
pub fn normalize(over: &mut BTreeMap<String, String>, previous: Option<&BTreeMap<String, String>>) {
    for (name, _, _, _) in SHORTCUTS {
        if let Some(combo) = over.get_mut(*name) {
            *combo = canonical(combo);
        }
    }
    let mut bindings: Vec<_> = SHORTCUTS.iter().map(|(name, _, _, def)| {
        let combo = over.get(*name).map(String::as_str).unwrap_or(def);
        let parsed = parse(combo);
        let changed = previous.is_some_and(|old| {
            parsed != parse(old.get(*name).map(String::as_str).unwrap_or(def))
        });
        let custom = parsed != parse(def);
        (*name, parsed, changed, custom)
    }).collect();
    // sort_by_key ổn định: các lệnh cùng ưu tiên giữ thứ tự bảng.
    bindings.sort_by_key(|(_, _, changed, custom)| (!*changed, !*custom));
    let mut seen = HashSet::new();
    for (name, parsed, _, _) in bindings {
        if let Some(key) = parsed {
            if !seen.insert(key) {
                over.insert(name.into(), String::new());
            }
        }
    }
}

/// Tổ hợp đang dùng cho mỗi lệnh: tổ hợp người dùng đặt (chuỗi rỗng là tắt), không thì mặc định.
pub fn effective(over: &BTreeMap<String, String>) -> Vec<(&'static str, &'static str, i32, String)> {
    let mut normalized = over.clone();
    normalize(&mut normalized, None);
    SHORTCUTS
        .iter()
        .map(|(name, label, id, def)| (*name, *label, *id, normalized.get(*name).cloned().unwrap_or_else(|| def.to_string())))
        .collect()
}

/// Tổ hợp tự chọn để vào cụm nút chia màn hình. Không tranh phím của lệnh khác.
pub fn pane_focus_combo(over: &BTreeMap<String, String>) -> Option<&'static str> {
    let bindings = effective(over);
    ["F6", "Shift+F6", "Ctrl+F6"].into_iter().find(|combo| {
        let target = parse(combo);
        !bindings.iter().any(|(_, _, _, c)| parse(c) == target)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owners(settings: &BTreeMap<String, String>, combo: &str) -> Vec<&'static str> {
        effective(settings).into_iter()
            .filter(|(_, _, _, c)| parse(c).is_some() && parse(c) == parse(combo))
            .map(|(name, _, _, _)| name)
            .collect()
    }

    #[test]
    fn pane_focus_uses_only_free_shortcuts() {
        let mut over = BTreeMap::new();
        assert_eq!(pane_focus_combo(&over), Some("F6"));
        over.insert("new_tab".into(), "f6".into());
        assert_eq!(pane_focus_combo(&over), Some("Shift+F6"));
        over.insert("reload".into(), "shift+f6".into());
        assert_eq!(pane_focus_combo(&over), Some("Ctrl+F6"));
        over.insert("close_tab".into(), "control+F6".into());
        assert_eq!(pane_focus_combo(&over), None);
    }

    #[test]
    fn shortcut_override_takes_default_and_normalizes_aliases() {
        let mut overrides = BTreeMap::new();
        assert_eq!(owners(&overrides, "Ctrl+W"), vec!["close_tab"]);
        overrides.insert("new_tab".into(), "control + w".into());
        normalize(&mut overrides, None);
        assert_eq!(owners(&overrides, "Ctrl+W"), vec!["new_tab"]);
        assert_eq!(overrides["new_tab"], "Ctrl+W");
        assert_eq!(overrides["close_tab"], "");
        assert_eq!(canonical("shift + ALT + control + Left"), "Ctrl+Alt+Shift+Left");
        assert_eq!(canonical("control++ "), "Ctrl+=");
        assert_eq!(canonical("f01"), "F1");
        assert_eq!(canonical("Ctrl+J+K"), "");
    }

    #[test]
    fn reassignment_and_reset_disable_old_owner() {
        let mut old = BTreeMap::from([("new_tab".into(), "Ctrl+W".into()), ("close_tab".into(), String::new())]);
        let mut next = old.clone();
        next.remove("close_tab"); // Đặt lại mặc định: Ctrl+W.
        normalize(&mut next, Some(&old));
        assert_eq!(owners(&next, "Ctrl+W"), vec!["close_tab"]);
        assert_eq!(next["new_tab"], "");
        old = next;
        let mut next = old.clone();
        next.insert("reload".into(), "control+w".into());
        normalize(&mut next, Some(&old));
        assert_eq!(owners(&next, "Ctrl+W"), vec!["reload"]);
        assert_eq!(next["close_tab"], "");
        let again = next.clone();
        normalize(&mut next, None);
        assert_eq!(next, again);
    }

    #[test]
    fn duplicate_custom_bindings_have_one_deterministic_owner() {
        let mut over = BTreeMap::from([
            ("reload".into(), "alt + shift + F7".into()),
            ("new_tab".into(), "SHIFT+ALT+f7".into()),
        ]);
        assert_eq!(owners(&over, "Alt+Shift+F7"), vec!["new_tab"]);
        normalize(&mut over, None);
        assert_eq!(over["new_tab"], "Alt+Shift+F7");
        assert_eq!(over["reload"], "");
        // Gán về reload sau đó: lệnh được đổi gần nhất thắng.
        let mut next = over.clone();
        next.insert("reload".into(), "alt+shift+F7".into());
        normalize(&mut next, Some(&over));
        assert_eq!(next["new_tab"], "");
        assert_eq!(owners(&next, "Alt+Shift+F7"), vec!["reload"]);
    }

    #[test]
    fn settings_load_patch_and_reload_persist_single_owner() {
        use crate::settings::Settings;
        let dir = std::env::temp_dir().join(format!("dw-key-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut settings = Settings::default();
        settings.keys.insert("new_tab".into(), "control + w".into());
        settings.save(&dir);
        let mut settings = Settings::load(&dir);
        assert_eq!(settings.keys["new_tab"], "Ctrl+W");
        assert_eq!(settings.keys["close_tab"], "");
        // Giao diện gửi cả map, đặt lại mặc định bằng cách bỏ khoá.
        let mut keys = settings.keys.clone();
        keys.remove("close_tab");
        settings.patch(&serde_json::json!({ "keys": keys }));
        assert_eq!(settings.keys["new_tab"], "");
        assert_eq!(owners(&settings.keys, "Ctrl+W"), vec!["close_tab"]);
        let mut keys = settings.keys.clone();
        keys.insert("reload".into(), "control + w".into());
        settings.patch(&serde_json::json!({ "keys": keys }));
        assert_eq!(settings.keys["close_tab"], "");
        assert_eq!(settings.keys["reload"], "Ctrl+W");
        settings.save(&dir);
        let loaded = Settings::load(&dir);
        assert_eq!(loaded.keys, settings.keys);
        assert_eq!(owners(&loaded.keys, "Ctrl+W"), vec!["reload"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tab_search_shortcut_can_be_reassigned_or_disabled() {
        assert_eq!(owners(&BTreeMap::new(), "Ctrl+Shift+F"), vec!["tab_search"]);
        let overrides = BTreeMap::from([("tab_search".into(), "Alt+F7".into())]);
        assert!(owners(&overrides, "Ctrl+Shift+F").is_empty());
        assert_eq!(owners(&overrides, "Alt+F7"), vec!["tab_search"]);
        let disabled = BTreeMap::from([("tab_search".into(), String::new())]);
        assert!(owners(&disabled, "Ctrl+Shift+F").is_empty());
    }

    #[test]
    fn defaults_parse_and_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for (name, _, _, def) in SHORTCUTS {
            let k = parse(def).unwrap_or_else(|| panic!("{name}: {def}"));
            assert_eq!(canonical(def), *def);
            assert!(seen.insert(k), "trùng phím {def}");
        }
        assert_eq!(parse("Ctrl+Shift+K"), Some((0x4B, 1, 1, 0)));
        assert_eq!(parse("Alt+Left"), Some((0x25, 0, 0, 1)));
        assert_eq!(parse("F5"), Some((0x74, 0, 0, 0)));
        assert_eq!(parse("K"), None);
        assert_eq!(parse("Ctrl+Shift+K+J"), None);
    }
}
