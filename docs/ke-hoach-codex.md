# Kế hoạch sửa lỗi cho Codex (từ hai báo cáo thử Deskway v0.2.163)

Viết ngày 29/12/2026, đã soát với mã trên nhánh `fix-update` (commit `3da2395`). Báo cáo của Codex và của muse đều được gộp vào đây và vào kế hoạch của muse; mỗi lỗi chỉ thuộc một bên.
Thứ tự việc của Codex cũng ghi ở `docs/viec-chung.md`. Quy định chung vẫn theo `AGENTS.md`.

## Thứ tự

1. **C1. Sửa trang Cài đặt** (làm ngay, trước mọi việc khác).
2. **Tiếng Anh phần 3, thanh bên** (đã ghi trong `docs/viec-chung.md`, việc 1).
3. **C2. Hai theme dùng chung một bộ mục Cài đặt.** Chờ chủ dự án chọn bố cục gốc; `docs/viec-chung.md` sẽ ghi lựa chọn đó. Chưa có lựa chọn thì làm phần 3 trước.
4. **C3. Lỗi cũ ở mô hình tab, nhập dữ liệu và phím tắt.**

Mỗi việc một PR, nhánh `codex/<tên-việc>`, PR vào `fix-update`. Chữ mới cho người dùng: bọc `T()` hoặc `tr()`/`trf()` và có bản tiếng Anh, `python3 tools/check-i18n.py` báo 0 lỗi. Muse cũng thêm câu vào `ui/en.js` và `src/i18n.rs`: thêm câu của mình vào cuối bảng để ít vướng nhau.

## C1. Sửa trang Cài đặt

Tệp được sửa: `ui/settings.js`, `ui/settings.html`, `ui/calm-settings.css` nếu cần, `ui/en.js`, `src/shell.rs` (chỉ `Command::Import`, thêm một trường), `tools/check-i18n.py` nếu cần.

1. **Mọi công tắc không bấm được (P0, đã xác nhận).** Commit `5e3a81e` (26/12, có từ bản 0.2.101) đã thay nhánh `[data-sw]` trong hàm xử lý bấm chuột của `ui/settings.js` bằng một nhánh `[data-seg]` thứ hai (nay ở dòng 368 và 369). Trang Cài đặt không nạp `sidebar.js`, nên 21 công tắc (ở `rows()`, `memory()`, `adblock()`, `passwords()`, `ui/safety.js`, mục Cập nhật) không gửi lệnh nào.
   - Đưa lại nhánh: `if ((el = at("[data-sw]"))) return send({ cmd: "settings", patch: { [el.dataset.sw]: !S.settings[el.dataset.sw] } });`
   - Giữ **một** nhánh `[data-seg]` (bản đổi "true"/"false" thành kiểu boolean), xoá bản trùng.
   - Rà mọi `data-sw` trong `ui/settings.js` và `ui/safety.js` (có `auto_update` trong mục Cập nhật): khoá nào không phải trường của `Settings` trong `src/settings.rs` thì ghi trong PR, không tự đổi tên.
2. **Tìm cài đặt hiện cả hàng không khớp (đã xác nhận).** Trong `applyQuery`, biến `any` vừa là "tên mục khớp" vừa tích luỹ, nên sau hàng khớp đầu tiên mọi hàng sau đều hiện. Tách `sectionHit` (tên mục khớp, không đổi) khỏi `any`; mỗi hàng hiện khi `sectionHit || hàng đó khớp`.
3. **Tìm không ra kết quả thì lỗi (đã xác nhận).** `navState` lấy `[0]` của `find(...)` khi không còn mục nào hiện. Khi không còn mục nào: bỏ chọn ở cột trái và hiện dòng "Không tìm thấy cài đặt nào" ở giữa trang.
4. **Dòng phím tắt không lọc được (đã xác nhận).** Các dòng phím tắt dùng `.row-k`, không phải `.row`. Cho `applyQuery` lọc cả `.row-k`.
5. **Ô "Tự chỉnh giao diện (CSS)" mất chữ khi đang gõ.** `render()` dựng lại cả trang mỗi lần Rust gửi trạng thái. Khi ô CSS đang được gõ, giữ nguyên chữ và vị trí con trỏ (ví dụ chỉ gửi khi rời ô hoặc sau 600 ms ngừng gõ, và không ghi đè ô khi nó đang có focus).
6. **Xoá một mật khẩu đã lưu không hỏi.** Nhánh `[data-pw-rm]` (dòng 398) gửi lệnh xoá ngay. Hỏi một câu ngắn có tên trang và tên đăng nhập trước khi gửi.
7. **Bỏ được trang trong danh sách "Không hỏi lưu mật khẩu".** `never_save_passwords` hiện chỉ đọc. Thêm nút "Hỏi lại" cho từng trang, gửi `settings` với danh sách mới.
8. **Kết quả nhập dữ liệu thiếu từng phần (đã xác nhận).** `Command::Import` trong `src/shell.rs` (khoảng dòng 5040) gửi `source`, `summary`, `notes`, `extensions` mà không gửi `report`, nên trang Cài đặt không hiện dòng nào (ví dụ "file lịch sử đang bị khoá"). Thêm `"report": imp.report` vào gói gửi đi. Kiểm tra kiểu của `report` khớp với chỗ đọc ở `ui/settings.js` dòng 183.
9. Khoá cài đặt `extension_bar` (báo cáo nói không còn dùng): kiểm, nếu không còn chỗ nào đọc thì ghi trong PR để Claude quyết định, không tự xoá khỏi `src/settings.rs`.

**Xong khi.** Thử bằng Chromium headless với dữ liệu mẫu ở cả Frost và Calm Workspace: bấm từng công tắc gửi đúng một lệnh `settings` đảo giá trị; tìm "Công cụ tìm kiếm" chỉ còn hàng đó; tìm chuỗi vô nghĩa không lỗi và có dòng "Không tìm thấy"; tìm "Ctrl" lọc được dòng phím tắt; gõ CSS trong lúc trạng thái được đẩy về không mất chữ; báo cáo nhập có dòng lỗi khi file lịch sử hỏng. Ghi số khẳng định qua và hỏng trong PR. Claude thêm bài bấm chuột thật vào bài thử Windows khi gộp.

## C2. Hai theme dùng chung một bộ mục Cài đặt (chờ chủ dự án chọn bố cục)

**Hiện trạng.** `render()` dựng hai trang khác nhau:
- Frost: 10 mục. Mục "Chung" chứa cả 23 dòng (trình duyệt mặc định, ngôn ngữ, theme, sáng tối, thanh địa chỉ, công cụ tìm kiếm, gợi ý tìm kiếm, mở lại tab, mở cùng Windows, thanh lệnh nổi, Ctrl+Tab, lùi hết trang thì đóng tab, thanh bên phải, CSS, phím xem nhanh, Glance từ tab ghim, cửa sổ nhỏ, chỉ biểu tượng, thu thanh bên khi chia, video nổi, thu gọn, độ rộng). Thứ tự: Chung, Tab và bộ nhớ, Chặn quảng cáo, An toàn, Mật khẩu, Nhập dữ liệu, Bảng web, Tiện ích, Cập nhật, Phím tắt.
- Calm Workspace: 12 mục, gom theo việc: Chung (4 dòng), Giao diện (9 dòng), Tab và không gian (8 dòng cộng phần bộ nhớ), Riêng tư (chặn quảng cáo, SponsorBlock, gợi ý tìm kiếm), An toàn, Mật khẩu, Tải xuống (dòng hỏi trước khi giữ file nguy hiểm, mà Frost để ở An toàn), Phím tắt, Bảng web, Tiện ích, Nhập dữ liệu, Cập nhật.
- Câu chữ khác nhau: dòng sáng tối tên "Giao diện" ở Frost, "Sáng hay tối" ở Calm; mục chặn quảng cáo tên "Chặn quảng cáo" ở Frost, "Riêng tư" ở Calm; dòng `tab_temps` tên "Tab nóng lạnh" ở Frost, "Dòng RAM ở chân thanh bên" ở Calm (dòng này đúng là khác nhau vì hai theme hiện RAM khác nhau: giữ hai câu, chỉ khác câu chữ).

**Việc cần làm.** Dựng cả hai theme từ **một** danh sách mục chung: cùng mục, cùng thứ tự, cùng tên mục, cùng dòng, cùng câu chữ; theme chỉ đổi màu và kiểu dáng (qua `calm-settings.css`). Bố cục gốc theo lựa chọn chủ dự án ghi ở `docs/viec-chung.md`. Đề xuất của Claude là cách gom theo việc của Calm Workspace, vì mục "Chung" của Frost dài 23 dòng rất khó tìm. Xoá `NAV_CALM`, `calmGeneral`, `calmLook`, `calmTabs`, `calmDownloads` hoặc gộp vào danh sách chung. Địa chỉ mục (`#general`, `#memory`...) giữ nguyên để các liên kết `deskway://settings#...` không hỏng.

**Xong khi.** Kiểm thử bằng Chromium headless: ở hai theme, danh sách id mục, thứ tự mục, danh sách khoá `data-sw`, `data-seg`, `data-sel` và chữ của mọi `h2` giống hệt nhau. Ảnh hai theme cạnh nhau trong PR.

## C3. Lỗi cũ ở mô hình tab, nhập dữ liệu và phím tắt

Tệp được sửa: `src/model.rs`, `src/import.rs`, `src/keys.rs`, `src/shell.rs` (chỉ `Command::Duplicate`). Không đụng `src/handlers.rs`, `src/app.rs` (muse đang sửa).

1. **Nhân bản tab tự gom vào đảo (đã xác nhận).** `Command::Duplicate` gọi `open_tab(url, Some(tab), true)`, rồi `place_near_opener` gói tab gốc và tab mới vào một đảo mới. Thêm hàm `duplicate_tab` trong `src/model.rs`: tab mới nằm ngay sau tab gốc ở đúng chỗ của tab gốc, không tạo đảo mới. Kiểm thử: tab lẻ, tab trong đảo, tab ghim.
2. **`temp_copy` dùng lại file -wal của hồ sơ trước** (bài `temp_copy_should_not_reuse_sidecar_from_previous_profile` đang bị bỏ qua). Mỗi lần nhập dùng một thư mục tạm riêng và xoá -wal, -shm cũ. Bỏ `#[ignore]` khỏi bài thử đó.
3. **Phím tắt trùng nhau.** Bảo vệ ở tầng Rust: khi nạp hay đổi phím tắt, chuẩn hoá cách viết (`control + w`, `Ctrl+W`) rồi không cho hai lệnh dùng cùng một tổ hợp; lệnh cũ mất phím như giao diện đang làm.
4. **Đảo một tab.** `group()` cho tạo đảo một tab nhưng `Session::check()` coi đảo dưới hai tab là sai. Chọn một quy tắc: Claude đề xuất cho phép đảo một tab (người dùng có thể tạo đảo rồi mới thêm tab), sửa `check()` cho khớp, và ghi trong PR.

**Xong khi.** `cargo test --release --features dox` qua hết, không còn bài nào bị bỏ qua vì lỗi này.

## Không đụng tới

- `src/handlers.rs`, `src/app.rs`, `assets/reader.js`, `ui/newtab.html`: muse đang sửa.
- `ci/*.ps1`, `.github/workflows/`: Claude.
- Việc hỏi trước khi xoá cookie, bỏ bảng web, đóng cả đảo trong `ui/sidebar.js`: muse làm sau khi PR tiếng Anh phần 3 gộp. Trong phần 3 chỉ dịch, không đổi cách các nút đó chạy.
