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
- Nhánh: r3/theme
- File: `src/shell.rs` (góc bo khung trang, đổi màu nền), `ui/settings.js` (phần Giao diện), `ci/win-bar.ps1`
- Xong khi: bấm Sáng, Tối, Theo Windows qua lại nhiều lần ngay trong trang Cài đặt, cả khi đang chia màn hình, có hai cửa sổ, có tab ngủ, trong không gian riêng tư, mà Deskway không tắt.

### Gói AI điều khiển trình duyệt
- Ai: Claude
- Nhánh: ai-addon
- File: `src/ai/`, `addon-ai/`, `ui/ai*`, `assets/ai-page.js`, `tests/ai/`, `.github/workflows/ai-test.yml`
- Xong khi: ghép được với `fix-update` sau đợt 2, các bài `ai-test.yml` qua trên Windows và Linux, phát hành riêng.

### Trang lỗi tiếng Việt
- Ai: Codex
- Nhánh: codex/trang-loi
- File: `ui/error.html` (mới), `src/ui.rs` (nhúng trang), `src/handlers.rs` (chỉ phần xử lý tải trang lỗi, `on_load_error`)
- Nội dung: khi trang không mở được thì hiện trang lỗi tiếng Việt thay cho trang lỗi tiếng Anh của Chromium, cho các trường hợp: mất mạng, tên miền sai hoặc không tồn tại, hết thời gian chờ, lỗi chứng chỉ bảo mật. Mỗi trang nói ngắn chuyện gì xảy ra và người dùng có thể làm gì.
- Có nút "Thử lại" (tải lại đúng địa chỉ đó).
- Lỗi chứng chỉ: KHÔNG có nút vào tiếp hay bỏ qua cảnh báo.
- Cùng kiểu với `ui/blocked.html` (bố cục, chữ, màu), có cả nền sáng và nền tối theo cài đặt.
- Bỏ qua lỗi do người dùng tự huỷ (ERR_ABORTED) và trang tải bị chặn quảng cáo.
- Xong khi: `cargo test --release --features dox` qua, biên dịch không có `error[E...]`, `node --check` qua; PR nói rõ những trường hợp nào chưa thử trên Windows. Claude thử trên Windows khi ghép vào đợt.

## Còn trống

### Tìm tab đang mở
- Ai: trống
- File: `ui/sidebar.js`, `ui/sidebar.css`, `src/keys.rs` (phím tắt mới)
- Nội dung: một phím tắt mở ô tìm theo tên và địa chỉ của mọi tab trong mọi không gian (cả tab ngủ), Enter thì chuyển tới tab đó. Không tạo tiến trình mới, không làm thức tab ngủ khi chỉ tìm.
- Xong khi: tìm được tab ngủ và tab ở không gian khác, phím mũi tên chọn được, Esc đóng.

### Trợ năng bàn phím cho thanh bên
- Ai: trống
- File: `ui/sidebar.html`, `ui/sidebar.js`, `ui/sidebar.css`
- Nội dung: mọi nút trong thanh bên có nhãn `aria-label` tiếng Việt; Tab đi qua các nút theo thứ tự hợp lý; vòng sáng khi nút đang nhận bàn phím nhìn rõ ở cả nền sáng và tối.
- Xong khi: đi hết thanh bên chỉ bằng bàn phím được, không có nút nào thiếu nhãn.

### Gợi ý một lần cho tính năng mới
- Ai: trống, làm sau khi có màn chào lần đầu
- File: `ui/sidebar.js`, `ui/sidebar.css`, `src/settings.rs` (nhớ gợi ý đã xem)
- Nội dung: lần đầu dùng chia màn hình, xem nhanh (Shift+click), mặt bàn thì hiện một gợi ý ngắn, đóng rồi thì không hiện lại.
