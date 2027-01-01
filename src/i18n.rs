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
    if english() { english_text(key) } else { key }
}

fn english_text(key: &str) -> &str {
    match key {
        "Thư viện" => "Library",
        "Trang bắt đầu" => "Start page",
        "Cài đặt" => "Settings",
        "âm thanh màn hình" => "screen audio",
        "chia sẻ màn hình" => "screen sharing",
        "vị trí" => "location",
        "thông báo" => "notifications",
        "bộ nhớ tạm" => "clipboard",
        "tải nhiều file" => "multiple downloads",
        "phông chữ máy" => "local fonts",
        "thiết bị MIDI" => "MIDI devices",
        "quản lý cửa sổ" => "window management",
        "đọc ghi file" => "read and write files",
        "khoá bàn phím" => "keyboard lock",
        "khoá chuột" => "pointer lock",
        "mạng nội bộ" => "local network",
        "cảm biến" => "sensors",
        "quyền khác" => "other permissions",
        "Không chụp được trang này" => "Could not capture this page",
        "Máy không còn Windows Hello nên Deskway mở không gian này không cần xác nhận. Bỏ khoá trong menu biểu tượng không gian nếu không cần nữa" => "Windows Hello is no longer available, so Deskway opened this space without verification. Remove the lock from the space icon menu if no longer needed",
        "Thư mục sống" => "Live folder",
        "lỗi bất ngờ khi tải bản mới" => "unexpected error while downloading an update",
        "Đóng (Esc)" => "Close (Esc)",
        "Mở thành tab (Ctrl+O)" => "Open as tab (Ctrl+O)",
        "Không thể mở thành tab ở không gian dùng đăng nhập khác" => "Cannot open as a tab in a space with another sign-in profile",
        "Chia đôi với tab đang xem" => "Split with current tab",
        "Đảo con" => "Nested tab group",
        "Riêng tư" => "Private",
        "Đã thêm dấu trang. Xem tất cả: Ctrl+Shift+O" => "Bookmark added. View all: Ctrl+Shift+O",
        "Đã bỏ dấu trang" => "Bookmark removed",
        "lịch sử" => "history",
        "bộ nhớ đệm" => "cache",
        "dữ liệu trang (khi mở lại Deskway)" => "site data (on restart)",
        "Chưa chọn gì để xoá" => "Nothing selected to delete",
        "Đang tạo bản xem trước khi in…" => "Preparing print preview…",
        "Xem trước khi in: {t}" => "Print preview: {t}",
        "Không gian {n}" => "Space {n}",
        "Mở không gian {name} trong Deskway" => "Open space {name} in Deskway",
        "Không hỏi được Windows Hello ({e}), Deskway mở không gian này không cần xác nhận" => "Could not prompt Windows Hello ({e}); Deskway opened this space without verification",
        "Không đọc được nguồn tin: {e}" => "Could not read feed: {e}",
        "Ảnh chụp {name} {n}.png" => "Screenshot {name} {n}.png",
        "Ảnh chụp {name}.png" => "Screenshot {name}.png",
        "Không mở được bảng Chia sẻ ({e}). Đã chép địa chỉ trang" => "Could not open the Share panel ({e}). Copied page address",
        "Không đặt được mở cùng Windows: {e}" => "Could not change startup with Windows: {e}",
        "Không lưu được: {e}" => "Could not save: {e}",
        "Không đọc được file: {e}" => "Could not read file: {e}",
        "Không đăng ký được: {e}" => "Could not register: {e}",
        "Đã xoá {items}" => "Deleted {items}",
        "Đã lưu mật khẩu cho {host}" => "Saved password for {host}",
        "Không lưu được mật khẩu: {e}" => "Could not save password: {e}",
        "Đã xong. Phần tử ẩn sẽ ẩn mỗi lần mở trang này" => "Done. The element will stay hidden whenever you open this page",
        "Không ẩn phần tử nào" => "No element was hidden",
        "Chưa xác nhận Windows Hello, không gian vẫn khoá" => "Windows Hello not verified; the space remains locked",
        "Chia màn hình tối đa 4 trang" => "Split view supports up to 4 pages",
        "Không có tab lẻ nào để dọn" => "No ungrouped tabs to clear",
        "Đã đặt trang này làm trang ghim" => "This page is now the pinned page",
        "Chỉ lồng được một tầng: đảo con không chứa đảo khác" => "Only one nesting level is supported: a nested group cannot contain another group",
        "Đã xoá cookie của trang này. Tải lại trang để đăng nhập lại" => "Cookies for this site were cleared. Reload to sign in again",
        "Máy chưa cài Windows Hello (mã PIN, vân tay hoặc khuôn mặt). Cài trong Cài đặt Windows > Tài khoản > Tuỳ chọn đăng nhập" => "Windows Hello (PIN, fingerprint or face) is not configured. Set it up in Windows Settings > Accounts > Sign-in options",
        "Đã khoá không gian bằng Windows Hello" => "Space locked with Windows Hello",
        "Đã đăng ký với Windows. Trong cửa sổ vừa mở, chọn Deskway cho HTTP và HTTPS" => "Registered with Windows. In the window that opened, select Deskway for HTTP and HTTPS",
        "Trang này không thêm dấu trang được" => "This page cannot be bookmarked",
        "Đã điền mật khẩu mạnh. Bấm đăng ký là Deskway lưu lại" => "Filled a strong password. Submit the registration to save it",
        "Bảng web mở ở cửa sổ chính" => "Web panels open in the main window",
        "Đã nhập {added} mật khẩu" => "Imported {added} passwords",
        "Đã nhập {added} mật khẩu, cập nhật {replaced}" => "Imported {added} passwords, updated {replaced}",
        "Đã nhập {added} mật khẩu, bỏ qua {skipped} dòng không phải trang web" => "Imported {added} passwords, skipped {skipped} non-web rows",
        "Đã nhập {added} mật khẩu, cập nhật {replaced}, bỏ qua {skipped} dòng không phải trang web" => "Imported {added} passwords, updated {replaced}, skipped {skipped} non-web rows",
        "Đã xoá hết mật khẩu đã lưu" => "Deleted all saved passwords",
        "Mở liên kết trong tab mới" => "Open link in new tab",
        "Mở trong tab nền" => "Open in background tab",
        "Mở bên cạnh (chia đôi)" => "Open beside (split view)",
        "Xem nhanh" => "Preview",
        "Chép địa chỉ liên kết" => "Copy link address",
        "Tải liên kết về máy" => "Download link",
        "Mở ảnh trong tab mới" => "Open image in new tab",
        "Lưu ảnh về máy" => "Save image",
        "Chép địa chỉ ảnh" => "Copy image address",
        "Xem trong cửa sổ nổi" => "Picture-in-picture",
        "Tải về máy" => "Download",
        "Chép" => "Copy",
        "Tìm xem nhanh (Glance)" => "Search in Glance",
        "Dịch đoạn này" => "Translate selection",
        "Lùi" => "Back",
        "Tiến" => "Forward",
        "Tải lại" => "Reload",
        "Chép địa chỉ trang" => "Copy page address",
        "Dịch trang sang tiếng Việt" => "Translate page into Vietnamese",
        "Chia đôi với tab này" => "Split with this tab",
        "Ghim tab" => "Pin tab",
        "Thêm hoặc bỏ dấu trang" => "Add or remove bookmark",
        "In…" => "Print…",
        "Chụp màn hình trang" => "Capture page screenshot",
        "Chế độ đọc" => "Reader mode",
        "Ẩn phần tử trên trang…" => "Hide element on page…",
        "Bật lại chặn quảng cáo ở trang này" => "Enable ad blocking on this site",
        "Tắt chặn quảng cáo ở trang này" => "Disable ad blocking on this site",
        "Xem mã nguồn" => "View source",
        "Kiểm tra phần tử" => "Inspect element",
        "Deskway – Tiện ích" => "Deskway – Extensions",
        "Tìm “{selection}”" => "Search for “{selection}”",
        "Mở {url}" => "Open {url}",
        "Đã chặn trang tự tải file trong lúc AI điều khiển" => "Blocked an automatic download while AI is in control",
        "Tab mới" => "New tab",
        "Thanh lệnh" => "Command bar",
        "Đóng tab" => "Close tab",
        "Mở lại tab vừa đóng" => "Reopen closed tab",
        "Tab kế tiếp" => "Next tab",
        "Tab trước đó" => "Previous tab",
        "Tải lại trang" => "Reload page",
        "Tải lại trang (phím thứ hai)" => "Reload page (second shortcut)",
        "Không gian kế tiếp" => "Next space",
        "Không gian trước đó" => "Previous space",
        "Dọn tab chưa ghim" => "Clear unpinned tabs",
        "Không gian riêng tư" => "Private space",
        "Cửa sổ mới" => "New window",
        "Mặt bàn" => "Desk",
        "Bảng AI" => "AI panel",
        "Chia đôi màn hình" => "Split view",
        "Chia lưới" => "Grid split",
        "Chia cột" => "Column split",
        "Chia hàng" => "Row split",
        "Thôi chia màn hình" => "Exit split view",
        "Thu gọn thanh bên" => "Collapse sidebar",
        "Chép địa chỉ" => "Copy address",
        "Chép địa chỉ dạng Markdown" => "Copy address as Markdown",
        "Tìm trong trang" => "Find in page",
        "Lịch sử" => "History",
        "Dấu trang" => "Bookmarks",
        "In trang" => "Print page",
        "Phóng to" => "Zoom in",
        "Thu nhỏ" => "Zoom out",
        "Về cỡ 100%" => "Reset zoom",
        "Toàn màn hình" => "Full screen",
        "Công cụ nhà phát triển" => "Developer tools",
        "Hồ sơ" => "Profile",
        "chưa có dấu trang nào" => "no bookmarks yet",
        "chưa có lịch sử" => "no history yet",
        "Tiện ích" => "Extensions",
        "Không gian và tab" => "Spaces and tabs",
        "Tab đang mở" => "Open tabs",
        "Không gian làm việc (Workspaces) của Opera: chưa đọc được, tab của mọi không gian được gom theo cửa sổ." => "Opera workspaces are not supported yet; tabs from all workspaces are grouped by window.",
        "Dấu trang và lịch sử" => "Bookmarks and history",
        "không tìm thấy phiên Zen" => "Zen session not found",
        "Mật khẩu" => "Passwords",
        "không đọc thẳng được vì được mã hoá; nhập bằng file CSV ở mục Mật khẩu bên dưới" => "cannot read directly because passwords are encrypted; import a CSV file under Passwords below",
        "Cookie và phiên đăng nhập" => "Cookies and signed-in sessions",
        "được mã hoá theo máy, cần đăng nhập lại các trang" => "encrypted on this device; sign in to sites again",
        "không thấy file phiên" => "session file not found",
        "trình duyệt kia đang mở và khoá file này; đóng hẳn nó rồi bấm Nhập lại" => "the other browser has locked this file; close it completely and import again",
        "không thấy file" => "file not found",
        "không có quyền đọc file" => "permission to read the file denied",
        "Chưa sắp xếp" => "Unsorted",
        "Thư mục" => "Folder",
        "không phải file mozlz4" => "not a mozlz4 file",
        "không thấy thư mục {path}" => "folder not found: {path}",
        "{n} dấu trang" => "{n} bookmarks",
        "{n} trang hay vào" => "{n} frequently visited pages",
        "{n} tiện ích (cài lại bằng một cú bấm)" => "{n} extensions (one-click reinstall)",
        "{n} không gian" => "{n} spaces",
        "không đọc được thanh bên Arc: {e}" => "could not read Arc sidebar: {e}",
        "{tabs} tab, {islands} đảo tab, {windows} cửa sổ" => "{tabs} tabs, {islands} tab groups, {windows} windows",
        "{n} tiện ích Firefox (tìm bản Chrome cùng tên)" => "{n} Firefox extensions (look for Chrome equivalents)",
        "Cửa sổ {n}" => "Window {n}",
        "file dấu trang hỏng: {e}" => "corrupt bookmarks file: {e}",
        "địa chỉ cập nhật phải là https" => "update address must use HTTPS",
        "máy chủ không gửi gì" => "server sent no data",
        "bản này chưa có khoá kiểm chữ ký" => "this version does not have a signature verification key",
        "chưa đặt địa chỉ cập nhật" => "update address is not configured",
        "một Deskway khác đang tải bản mới, hoặc không ghi được vào thư mục cài" => "another Deskway instance is downloading, or the installation folder is not writable",
        "địa chỉ file cập nhật phải là https" => "update file address must use HTTPS",
        "đường dẫn lạ trong bản kê" => "unexpected path in manifest",
        "máy chủ trả lời {status}" => "server returned {status}",
        "không ghi được {path}: {e}" => "could not write {path}: {e}",
        "file {path} tải về không khớp mã băm" => "downloaded file {path} does not match its hash",
        "chưa tải xong {path}: {reason}" => "download incomplete for {path}: {reason}",
        "Bản {to} không chạy được trên máy này nên Deskway đã quay lại bản {from}. Dữ liệu vẫn nguyên." => "Version {to} could not run on this PC, so Deskway reverted to version {from}. Your data is unchanged.",
        "Tìm tab đang mở" => "Search open tabs",
        "Tab không còn mở hoặc đã bị khoá" => "Tab closed or locked",
        "Dịch trên máy" => "On-device translation",
        "Đóng" => "Close",
        "Hiện bản gốc" => "Show original",
        "Đang chuẩn bị bản dịch…" => "Preparing translation…",
        "Đang dịch…" => "Translating…",
        "Đã dịch sang tiếng Việt" => "Translated into Vietnamese",
        "Không dịch được. Hãy thử lại." => "Could not translate. Try again.",
        "Đã dừng dịch" => "Translation stopped",
        "Đoạn chọn quá dài, hãy chọn ngắn hơn" => "Selection too long. Select a shorter passage.",
        "Trang đã là tiếng Việt" => "The page is already in Vietnamese",
        "Chưa có mô hình cho ngôn ngữ này" => "No model for this language yet",
        "Tải mô hình dịch từ kho Mozilla ({mb} MB)? Chữ trên trang chỉ được dịch trên máy." => "Download translation models from Mozilla ({mb} MB)? Page text is translated only on this device.",
        "Đang tải mô hình dịch…" => "Downloading translation models…",
        "Không tải được mô hình dịch. Hãy thử lại." => "Could not download translation models. Try again.",
        "Mô hình dịch đã bị xoá. Hãy dịch lại." => "Translation models were deleted. Please translate again.",
        "Không đọc được mô hình dịch. Hãy thử lại." => "Could not read translation models. Try again.",
        "Đã xoá mô hình dịch" => "Translation models deleted",
        "Không xoá được mô hình dịch" => "Could not delete translation models",
        "micro" => "microphone",
        "trang" => "page",
        // muse (M4): danh sách chặn quảng cáo tải hụt, tên file ảnh chụp.
        "Chưa tải được {n} danh sách chặn quảng cáo. Deskway sẽ thử lại khi mở lần sau" => "Could not download {n} ad-blocking lists. Deskway will try again next time it opens",
        "Ảnh chụp {name} {stamp}.png" => "Screenshot {name} {stamp}.png",
        "Đổi chỗ trang" => "Swap pane",
        "Thu về một trang" => "Return to a single page",
        "Bỏ trang khỏi màn hình chia" => "Remove pane from split",
        "Không dùng được thư mục đã chọn. Lưu vào Tải xuống của hệ thống." => "The selected folder is unavailable. Using the system Downloads folder.",
        "Không ghi được vào thư mục Tải xuống." => "Could not write to the Downloads folder.",
        "Không đặt được tên file tải xuống." => "Could not save the download: the file name is not valid.",
        "Không ghi được vào thư mục này. Hãy chọn thư mục khác." => "Cannot write to this folder. Choose another folder.",
        "Chọn thư mục tải xuống" => "Choose download folder",
        "Đã lưu ảnh {name} vào {dir}" => "Saved screenshot {name} to {dir}",
        "Đang ghi trong 3 phút. Cuộn trackpad như lúc bị lỗi, xong thì bấm Mở thư mục" => "Recording for 3 minutes. Scroll with the trackpad the way it fails, then press Open folder",
        "Không ghi được tệp: {reason}" => "Couldn't write the file: {reason}",
        "Không xoá được cookie của trang này" => "Could not clear cookies for this site",
        "Đã xoá {n} cookie của trang trong hồ sơ đang dùng. Tải lại trang nếu cần" => "{n} cookies for this site cleared in the current profile. Reload if needed",
        "Đã xoá lịch sử" => "History cleared",
        "dữ liệu trang" => "site data",
        "Sẽ xoá {items} ở mọi không gian khi mở lại Deskway" => "{items} will be cleared in every space on restart",
        "Không đặt được lịch xoá {items}" => "Could not schedule deletion of {items}",
        "Chưa xoá hết dữ liệu duyệt. Deskway sẽ thử lại khi mở lại" => "Some browsing data could not be cleared. Deskway will retry on restart",
        "Nhập địa chỉ web hợp lệ và mật khẩu không trống." => "Enter a valid website address and a non-empty password.",
        "Tài khoản này đã có. Mở chi tiết để sửa mật khẩu." => "This account already exists. Open its details to edit the password.",
        "Không đọc được file CSV mật khẩu." => "Could not read the password CSV file.",
        "Không lưu được thay đổi trong kho mật khẩu." => "Could not save changes to the password vault.",
        "Tài khoản không còn hoặc đã thay đổi. Hãy mở lại danh sách." => "This account is missing or has changed. Reopen the list.",
        "Kho mật khẩu đã thay đổi trong lúc xác nhận. Hãy thử lại." => "The password vault changed during verification. Please try again.",
        "Đang có yêu cầu Windows Hello khác. Hãy chờ rồi thử lại." => "Another Windows Hello request is active. Wait and try again.",
        "Windows Hello chưa khả dụng. Hãy thiết lập mã PIN, vân tay hoặc khuôn mặt trong Windows." => "Windows Hello is unavailable. Set up a PIN, fingerprint or face recognition in Windows.",
        "Chưa xác nhận Windows Hello. Mật khẩu vẫn được bảo vệ." => "Windows Hello was not confirmed. Your password remains protected.",
        "Không xác nhận được Windows Hello. Mật khẩu vẫn được bảo vệ." => "Could not verify Windows Hello. Your password remains protected.",
        "Không thể chép an toàn mà không lưu vào lịch sử clipboard." => "Could not copy safely without recording clipboard history.",
        "Không thực hiện được yêu cầu mật khẩu." => "Could not complete the password request.",
        "Đã thêm mật khẩu." => "Password added.",
        "Đã xoá mật khẩu." => "Password deleted.",
        "Đã sửa mật khẩu." => "Password updated.",
        "Đã nhập {added} mật khẩu, cập nhật {replaced}, bỏ qua {skipped} dòng" => "Imported {added} passwords, updated {replaced}, skipped {skipped} rows",
        "Xác nhận để xem mật khẩu trong Deskway" => "Verify to view a password in Deskway",
        "Xác nhận để chép mật khẩu trong Deskway" => "Verify to copy a password in Deskway",
        "Xác nhận để sửa mật khẩu trong Deskway" => "Verify to edit a password in Deskway",
        "Xác nhận để thay mật khẩu đã lưu khi nhập file" => "Verify to replace saved passwords during import",
        "Xác nhận thao tác mật khẩu trong Deskway" => "Verify password action in Deskway",
        "Đã chép mật khẩu, không lưu lịch sử. Tự xoá khỏi clipboard sau 30 giây nếu chưa chép nội dung khác." => "Password copied without saving to history. Automatically cleared from the clipboard after 30 seconds if unchanged.",
        _ => key,
    }
}

/// Thay một lượt để tên do người dùng đặt không bị dịch tiếp.
pub fn format(key: &str, values: &[(&str, &str)]) -> String {
    substitute(tr(key), values)
}

fn substitute(mut rest: &str, values: &[(&str, &str)]) -> String {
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
    // Bài thử trên máy Windows tiếng Anh: đặt ngôn ngữ Windows giả cho hồ sơ mới (ví dụ 0x042a là tiếng Việt).
    if let Some(v) = test_language() {
        return v;
    }
    // Không có tham số hay con trỏ đầu vào.
    unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }
}

/// DESKWAY_TEST_WINDOWS_LANG (ví dụ "0x042a" hay "1066"): chỉ để bài thử chọn ngôn ngữ của hồ sơ mới.
#[cfg(windows)]
fn test_language() -> Option<u16> {
    let v = std::env::var("DESKWAY_TEST_WINDOWS_LANG").ok()?;
    let v = v.trim();
    match v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
        Some(h) => u16::from_str_radix(h, 16).ok(),
        None => v.parse().ok(),
    }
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

#[test]
fn translated_settings_and_messages() {
    // Không đổi OnceLock của phiên, vì các bài khác cần tiếng Việt mặc định.
    assert_eq!(english_text("Cài đặt"), "Settings");
    assert_eq!(english_text("Đóng tab"), "Close tab");
    assert_eq!(english_text("chưa có lịch sử"), "no history yet");
    assert_eq!(substitute(english_text("Mở {url}"), &[("url", "https://example.test/{x}")]), "Open https://example.test/{x}");
    assert_eq!(substitute(english_text("Đã nhập {added} mật khẩu, cập nhật {replaced}, bỏ qua {skipped} dòng không phải trang web"), &[("added", "4"), ("replaced", "3"), ("skipped", "2")]), "Imported 4 passwords, updated 3, skipped 2 non-web rows");
}
