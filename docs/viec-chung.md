# Việc chung

Danh sách việc đang làm và việc còn trống. Mỗi việc ghi: ai đang làm (Claude, Codex, trống), nhánh, file được sửa, và thế nào là xong.
Nhận việc trống: ghi tên mình vào việc đó trong PR. Hai bên không sửa cùng file cùng lúc; file nằm ở việc của người khác thì hỏi trước.
Mọi PR vào `fix-update`. Bản phát hành được dựng theo đợt, sau khi cả đợt qua các bài thử trên Windows.

## Đang làm

### Thanh lệnh nổi: khung bo tròn lệch so với ô nhập
- Ai: Claude
- Nhánh: fix-update (đã có bản sửa, đang thử trên Windows)
- File: `src/shell.rs` (phần thanh lệnh nổi), `ci/win-bar.ps1`
- Xong khi: mở thanh lệnh nhiều lần (đang tải trang, trang lỗi, đổi cỡ cửa sổ, đổi tab, nền sáng và tối) mà khung luôn nằm đúng dưới ô nhập; bài `ci/win-bar.ps1` báo 0 lần lệch.

### Đổi nền sáng tối trong Cài đặt không được làm sập
- Ai: Claude
- Nhánh: fix-update (bản sửa đã có trong đợt 2, đang thử thêm trên Windows)
- File: `src/shell.rs` (góc bo khung trang, đổi màu nền), `ci/win-bar.ps1`, `ci/win-r2-merge.ps1`
- Xong khi: bấm Sáng, Tối, Theo Windows qua lại nhiều lần ngay trong trang Cài đặt, cả khi đang chia màn hình, có hai cửa sổ, có tab ngủ, trong không gian riêng tư, mà Deskway không tắt.

### Chọn giao diện: Frost và Calm Workspace
- Ai: Claude
- Nhánh: r3/theme
- File: `ui/sidebar.*`, `ui/settings.*`, `ui/newtab.html`, `ui/library.*`, `ui/blocked.html`, `ui/safety.js`, `src/settings.rs`, phần vẽ khung trang trong `src/shell.rs`
- Nội dung: đặt tên giao diện hiện có là Frost, thêm giao diện thứ hai Calm Workspace, cho chọn trong Cài đặt.
- Xong khi: cả hai giao diện đúng ở mọi trang của Deskway, nền sáng và tối, đổi qua lại không sập; ghép vào `fix-update` ở đợt sau.

### Gói AI điều khiển trình duyệt
- Ai: Claude
- Nhánh: ai-addon
- File: `src/ai/`, `addon-ai/`, `ui/ai*`, `assets/ai-page.js`, `tests/ai/`, `.github/workflows/ai-test.yml`
- Xong khi: ghép được với `fix-update` sau đợt 2, các bài `ai-test.yml` qua trên Windows và Linux, phát hành riêng.

### Gói Microsoft Store
- Ai: Claude
- Nhánh: r3/store
- File: `src/store.rs` (mới), `installer/store/`, `ci/win-store.ps1`, `.github/workflows/store.yml`, `tools/gen-store-assets.py`; vài dòng rẽ nhánh "đang ở trong gói" trong `src/update.rs`, `src/default_browser.rs`, `src/settings.rs`, `src/lib.rs`
- Xong khi: gói .msix cài, mở, duyệt, giữ dữ liệu, nâng bản và gỡ sạch trên Windows (`ci/win-store.ps1` báo 0 lỗi), bản thường và bộ tự cập nhật giữ nguyên; ghép vào `fix-update` ở đợt sau. Nộp lên Store là việc của chủ dự án.

### Trang lỗi tiếng Việt
- Ai: Codex
- Nhánh: codex/trang-loi
- File: `ui/error.html` (mới), `src/ui.rs` (nhúng trang), `src/handlers.rs` (chỉ phần xử lý tải trang lỗi, `on_load_error`)
- Màu và chữ: chép kiểu từ `ui/blocked.html` vào `ui/error.html`, không sửa `ui/blocked.html` (file đó đang thuộc việc chọn giao diện).
- Nội dung: khi trang không mở được thì hiện trang lỗi tiếng Việt thay cho trang lỗi tiếng Anh của Chromium, cho các trường hợp: mất mạng, tên miền sai hoặc không tồn tại, hết thời gian chờ, lỗi chứng chỉ bảo mật. Mỗi trang nói ngắn chuyện gì xảy ra và người dùng có thể làm gì.
- Có nút "Thử lại" (tải lại đúng địa chỉ đó).
- Lỗi chứng chỉ: KHÔNG có nút vào tiếp hay bỏ qua cảnh báo.
- Cùng kiểu với `ui/blocked.html` (bố cục, chữ, màu), có cả nền sáng và nền tối theo cài đặt.
- Bỏ qua lỗi do người dùng tự huỷ (ERR_ABORTED) và trang tải bị chặn quảng cáo.
- Xong khi: `cargo test --release --features dox` qua, biên dịch không có `error[E...]`, `node --check` qua; PR nói rõ những trường hợp nào chưa thử trên Windows. Claude thử trên Windows khi ghép vào đợt.

## Còn trống

### Tìm tab đang mở
- Ai: trống, chờ việc chọn giao diện gộp xong mới nhận (cùng file `ui/sidebar.*`)
- File: `ui/sidebar.js`, `ui/sidebar.css`, `src/keys.rs` (phím tắt mới)
- Nội dung: một phím tắt mở ô tìm theo tên và địa chỉ của mọi tab trong mọi không gian (cả tab ngủ), Enter thì chuyển tới tab đó. Không tạo tiến trình mới, không làm thức tab ngủ khi chỉ tìm.
- Xong khi: tìm được tab ngủ và tab ở không gian khác, phím mũi tên chọn được, Esc đóng.

### Trợ năng bàn phím cho thanh bên
- Ai: trống, chờ việc chọn giao diện gộp xong mới nhận (cùng file `ui/sidebar.*`)
- File: `ui/sidebar.html`, `ui/sidebar.js`, `ui/sidebar.css`
- Nội dung: mọi nút trong thanh bên có nhãn `aria-label` tiếng Việt; Tab đi qua các nút theo thứ tự hợp lý; vòng sáng khi nút đang nhận bàn phím nhìn rõ ở cả nền sáng và tối.
- Xong khi: đi hết thanh bên chỉ bằng bàn phím được, không có nút nào thiếu nhãn.

### Gợi ý một lần cho tính năng mới
- Ai: trống, chờ việc chọn giao diện gộp xong và có màn chào lần đầu mới nhận
- File: `ui/sidebar.js`, `ui/sidebar.css`, `src/settings.rs` (nhớ gợi ý đã xem)
- Nội dung: lần đầu dùng chia màn hình, xem nhanh (Shift+click), mặt bàn thì hiện một gợi ý ngắn, đóng rồi thì không hiện lại.

### Kiểm thử cho phần nhập dữ liệu từ trình duyệt khác
- Ai: trống
- File: `src/import.rs`, `src/snss.rs` (chỉ thêm kiểm thử trong `#[cfg(test)]`, không đổi cách chạy), file mẫu mới trong `tests/import/`
- Nội dung: thêm kiểm thử cho việc đọc dấu trang, lịch sử, file phiên và thư mục Arc, gồm cả file hỏng, file rỗng, tên có dấu tiếng Việt. File mẫu phải tự tạo, không lấy dữ liệu thật của ai.
- Xong khi: `cargo test --release --features dox` qua, có ít nhất một kiểm thử cho mỗi kiểu file; nếu tìm ra lỗi thì ghi trong PR, chưa sửa.

### Kiểm thử cho mô hình tab và phím tắt
- Ai: trống
- File: `src/model.rs`, `src/keys.rs` (chỉ thêm kiểm thử trong `#[cfg(test)]`)
- Nội dung: thêm kiểm thử cho chuyển tab giữa không gian, đảo tab lồng nhau, tab ghim, và việc đổi phím tắt bị trùng.
- Xong khi: `cargo test --release --features dox` qua; nếu tìm ra lỗi thì ghi trong PR, chưa sửa.
