# Việc chung

Danh sách việc. Mỗi việc ghi: ai làm (Claude, Codex, trống), nhánh, file được sửa, và thế nào là xong.
Mọi PR vào `fix-update`. Bản phát hành được dựng theo đợt, sau khi cả đợt qua các bài thử trên Windows.

Chia việc: Codex làm tính năng mới và việc viết mã, kiểm thử không cần Windows. Claude giữ việc cần chạy trên Windows,
nhân Chromium, lỗi sập, ghép, xem PR và phát hành. Hai bên không sửa cùng file cùng lúc; file nằm ở việc của người khác thì hỏi trước.

## File đang có người giữ
- `ui/sidebar.js`, `ui/settings.js`: giữ cho việc giao diện tiếng Anh (hàng đợi bên dưới, việc 1) đến khi nó gộp xong.

## Codex: nhận được ngay (làm song song được)

### Kiểm thử cho phần nhập dữ liệu từ trình duyệt khác
- Ai: Codex
- Nhánh: codex/kiem-thu-nhap
- File: `src/import.rs`, `src/snss.rs` (chỉ thêm kiểm thử trong `#[cfg(test)]`, không đổi cách chạy), file mẫu mới trong `tests/import/`
- Nội dung: kiểm thử việc đọc dấu trang, lịch sử, file phiên và thư mục Arc, gồm cả file hỏng, file rỗng, tên có dấu tiếng Việt. File mẫu tự tạo, không lấy dữ liệu thật của ai.
- Xong khi: `cargo test --release --features dox` qua, mỗi kiểu file có ít nhất một kiểm thử; lỗi tìm ra thì ghi trong PR, chưa sửa.

### Kiểm thử cho mô hình tab và phím tắt
- Ai: Codex
- Nhánh: codex/kiem-thu-tab
- File: `src/model.rs`, `src/keys.rs` (chỉ thêm kiểm thử trong `#[cfg(test)]`)
- Nội dung: chuyển tab giữa không gian, đảo tab lồng nhau, tab ghim, không gian riêng tư, đổi phím tắt bị trùng.
- Xong khi: `cargo test --release --features dox` qua; lỗi tìm ra thì ghi trong PR, chưa sửa.

## Codex: hàng đợi giao diện (mỗi lúc chỉ MỘT việc mở)
Các việc dưới đây cùng sửa `ui/sidebar.*`, `ui/settings.*`, nên làm lần lượt. Việc sau chỉ nhận khi PR của việc trước đã gộp vào `fix-update`.
Đang mở: **việc 1, giao diện tiếng Anh, PR 1** (nhận được ngay). Gói Microsoft Store đã gộp vào `fix-update`, nên PR 2 nhận được ngay khi PR 1 đã gộp. Việc kế tiếp sau việc 1: việc 2.

### 1. Giao diện tiếng Anh (3 PR nối nhau)
- Ai: Codex. Phần 1 nhận được ngay khi giao diện Calm Workspace đã ở `fix-update`. Phần 2 chờ thêm gói Microsoft Store (r3/store) gộp xong.
- Nhánh: `codex/tieng-anh-1`, `-2`, `-3`: 3 PR vào `fix-update`, PR sau làm khi PR trước đã gộp. Trong lúc đó không ai khác sửa `ui/sidebar.js` và `ui/settings.js`.
- Cách làm: câu tiếng Việt vẫn nằm trong mã và là khoá. Bọc nó bằng `T("...")` trong JS, `tr("...")` trong Rust. Đang dùng tiếng Việt thì hai hàm trả lại đúng câu đó. Câu có số hay tên thì dùng chỗ trống, ví dụ `T("Đã chặn {n} yêu cầu", { n })`, không ghép câu từ nhiều mảnh. Không thêm thư viện mới.
- Bảng tiếng Anh để ở file riêng, trang giao diện chỉ nạp khi đang dùng tiếng Anh. Người dùng tiếng Việt không tốn thêm RAM.

PR 1: phần nền và các trang nhỏ
- File: `ui/i18n.js` (mới, hàm `T`), `ui/en.js` (mới, bảng tiếng Anh), `src/i18n.rs` (mới, hàm `tr` và bảng cho Rust), `src/lib.rs` (khai mô-đun, `locale` và `accept_language_list` của CEF theo tiếng đang chọn), `src/ui.rs` (nhúng file), `src/settings.rs` (thêm `language`), `Cargo.toml` (chỉ được bật thêm tính năng của `windows-sys` để hỏi ngôn ngữ của Windows), `tools/check-i18n.py` (mới), `ui/newtab.html`, `ui/library.*`, `ui/blocked.html`, `ui/safety.js`, `ui/error.html`
- `language` là "vi" hoặc "en". Hồ sơ mới (chưa có `settings.json`) theo ngôn ngữ của Windows: tiếng Việt thì "vi", còn lại "en". Hồ sơ đã có từ trước mà chưa có trường này thì luôn là "vi", không tự đổi. Có kiểm thử cho cả ba trường hợp.
- `tools/check-i18n.py`: quét các file đã chuyển, báo lỗi (mã thoát 1) khi một câu trong `T()` hay `tr()` thiếu bản tiếng Anh, khi chỗ trống của hai bản không khớp, hoặc khi còn câu tiếng Việt chưa bọc. Danh sách file đã chuyển nằm trong script, mỗi PR thêm file của mình vào. Codex không sửa `.github/workflows/`; Claude nối script này vào CI.

PR 2: Cài đặt và phần Rust
- File: `ui/settings.*`, `src/shell.rs`, `src/handlers.rs`, `src/import.rs`, `src/keys.rs`, `src/update.rs` (chỉ bọc câu chữ hiện cho người dùng, không đổi cách chạy), thêm vào hai bảng tiếng Anh
- Thêm ô chọn "Ngôn ngữ" ở Cài đặt > Chung: Tiếng Việt, English. Đổi xong thì báo cần khởi động lại Deskway.
- Bản Microsoft Store (`crate::store::packaged()` là true): Cài đặt > Cập nhật chỉ ghi phiên bản và câu "Microsoft Store tự cập nhật Deskway", ẩn nút Kiểm tra, Kênh cập nhật và Tự tải bản mới. Bản thường giữ nguyên.
- Không dịch nhật ký, lời in ra cho CI, tên lệnh và chuỗi mà bài thử trong `ci/` tìm đúng chữ. Phân vân thì để nguyên và ghi trong PR.

PR 3: thanh bên
- File: `ui/sidebar.*` (khoảng 300 câu), thêm vào bảng tiếng Anh
- Nút và menu tiếng Anh thường dài hơn: chọn từ ngắn, không đổi bố cục.

- Xong khi: `cargo test --release --features dox` qua, `node --check` qua, `python3 tools/check-i18n.py` báo 0 lỗi; mở thử các trang trong `ui/` ở cả hai tiếng không lẫn tiếng Việt trong bản tiếng Anh; PR ghi rõ những gì chưa thử trên Windows. Claude thử trên Windows và đo RAM ở cả hai tiếng khi ghép.

### 2. Đầu bảng Zalo, Messenger, Telegram (chỉ theme Calm Workspace)
- Ai: Codex. Thứ tự 2: nhận khi giao diện tiếng Anh đã gộp xong
- Nhánh: codex/dau-bang
- Nội dung: đầu bảng có tên ứng dụng, nút ghim, mở thành tab đầy đủ, đóng. Không làm trạng thái đăng nhập.
- Ghim: trang thu hẹp lại và nằm cạnh bảng, không bị che; nhớ trong cài đặt. Bỏ ghim: bảng nổi trên trang như bây giờ. Cửa sổ quá hẹp thì vẫn để nổi.
- Mở tab: mở địa chỉ đang xem của bảng thành tab mới, rồi đóng bảng.
- Bắt đầu từ `src/shell.rs`: toggle_panel, layout_panel, close_panels, focus_window, pane_rects và mọi chỗ gọi nó (place_panes, place_div, SplitRatio), drag_zone, Command::Pop. `src/protocol.rs`: lệnh mới cạnh Panel. `src/settings.rs`: trường ghim, có mặc định để file cũ vẫn đọc được.
- Gợi ý vẽ: cửa sổ con như "dw-div" (splitDivSync, popOpen, popShow trong `ui/sidebar.js`). Mã đặt ở file mới `ui/panes.js`, nhúng trong `src/ui.rs` và `ui/sidebar.html`; CSS ở cuối `ui/calm.css`. Đóng bảng thì gửi pop_close để trả RAM.

### 3. Nút trên từng trang khi chia màn hình (chỉ theme Calm Workspace)
- Ai: Codex. Thứ tự 3: nhận khi việc đầu bảng đã gộp xong
- Nhánh: codex/nut-chia
- Nội dung: nút đóng và đổi chỗ trên mỗi trang, chỉ hiện khi rê chuột hoặc khi bàn phím đang ở đó. Không làm toàn màn hình.
- Đóng: bỏ trang khỏi màn hình chia, tab vẫn còn ở thanh bên. Nếu là trang đang chọn thì chọn trang kế trước khi gọi SplitRemove. Đổi chỗ: SplitMove với by = 1.
- Không chiếm chỗ hay cướp cú bấm của trang. Gợi ý: chỉ hiện khi con trỏ chạm mép trên của trang, rời đi thì ẩn. cursor_dip cho vị trí chuột; chỉ hỏi vị trí khi đang chia màn hình.
- Vẽ bằng nút native theo cách open_peek làm với GlanceButton; ảnh nút có sẵn ở nhánh r4/panel-split (`assets/panes`, `tools/gen-panes.py`). Không dùng cửa sổ con HTML: trên Windows nó đục và vuông góc. Nền màu phải nằm trong ảnh.
- Hành động của nút chạy sau 30 ms bằng post_ui_delayed (xem GlanceButton): huỷ nút ngay trong cú bấm làm Deskway sập.
- Bàn phím: một phím đưa vào nút (F6 đang trống trong `src/keys.rs`), Tab để chuyển, Enter để bấm, Esc về trang.

### Chung cho việc 2 và 3
- Frost phải y như cũ, kể cả danh sách phím tắt trong Cài đặt (`src/protocol.rs`, "shortcuts").
- Không thêm hay gỡ lớp nổi trong lúc xếp bố cục (on_layout_changed). Làm như schedule_corner_build.
- Viền trang và góc bo nằm ở place_corners; đừng để nút hay bảng bị chúng đè.
- Xong khi: `cargo test --release --features dox` qua, biên dịch không có `error[E...]`, `node --check` qua. Ghi trong PR là chưa thử trên Windows.
- Claude thử trên Windows khi gộp: chuột thật, sáng và tối, 100% và 125%, 2 và 4 trang, hai chỗ đặt thanh địa chỉ, thanh bên bên phải, hai cửa sổ; đổi theme và cỡ cửa sổ khi bảng mở; bấm liên tiếp để tìm chỗ sập; RAM. Không chụp mã QR đăng nhập Zalo.

### 4. Tìm tab đang mở
- Ai: Codex. Thứ tự 4.
- File: `ui/sidebar.js`, `ui/sidebar.css`, `src/keys.rs` (phím tắt mới)
- Nội dung: một phím tắt mở ô tìm theo tên và địa chỉ của mọi tab trong mọi không gian (cả tab ngủ), Enter thì chuyển tới tab đó. Không tạo tiến trình mới, không làm thức tab ngủ khi chỉ tìm.
- Xong khi: tìm được tab ngủ và tab ở không gian khác, phím mũi tên chọn được, Esc đóng.

### 5. Trợ năng bàn phím cho thanh bên
- Ai: Codex. Thứ tự 5.
- File: `ui/sidebar.html`, `ui/sidebar.js`, `ui/sidebar.css`
- Nội dung: mọi nút trong thanh bên có nhãn `aria-label`; Tab đi qua các nút theo thứ tự hợp lý; vòng sáng khi nút nhận bàn phím nhìn rõ ở nền sáng và tối, cả hai theme.
- Xong khi: đi hết thanh bên chỉ bằng bàn phím được, không có nút nào thiếu nhãn.

### 6. Gợi ý một lần cho tính năng mới
- Ai: Codex. Thứ tự 6.
- File: `ui/sidebar.js`, `ui/sidebar.css`, `src/settings.rs` (nhớ gợi ý đã xem)
- Nội dung: lần đầu dùng chia màn hình, xem nhanh (Shift+click), mặt bàn thì hiện một gợi ý ngắn, đóng rồi thì không hiện lại.

## Claude: đợt đang làm
- Ghép theme Frost và Calm Workspace (đã ghép vào `fix-update`), sửa lỗi cũ ở cả hai theme.
- Gói Microsoft Store đã gộp (bản thường chỉ thêm phép kiểm có phải gói Store).
- Các bản sửa đã có: thanh lệnh nổi, trang lỗi, riêng tư không để lại dấu vết, liên kết lúc Deskway đang tắt, thư viện C++ đi kèm.
- Đo RAM với hồ sơ đã dùng, thử đầy đủ trên Windows, rồi hỏi trước khi phát hành.

## Đã xong
- Trang lỗi tiếng Việt (PR #4): ghép vào `fix-update`, thêm lỗi kết nối chung.
