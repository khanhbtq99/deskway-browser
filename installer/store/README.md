# Gói Microsoft Store

Đường đã chọn: **MSIX** (Microsoft ký, lưu và cập nhật miễn phí). Nộp bộ cài `.exe` thì phải mua chứng chỉ ký và ký mọi file.

- `AppxManifest.xml`: bản kê. Tên gói và nhà phát hành lấy ở Partner Center > Product identity.
- `make-msix.ps1`: đóng gói từ `dist/Deskway` (cùng file chạy với bản thường), bỏ chương trình cập nhật ra.
  Phiên bản `0.2.140` thành `1.2.140.0`, vì Store không nhận số đầu là 0 và giữ số cuối.
- `Assets/`: ô biểu tượng, vẽ lại bằng `python3 tools/gen-store-assets.py`.
- `src/store.rs`: Deskway tự biết đang ở trong gói rồi tắt tự cập nhật, để dữ liệu ở thư mục riêng của gói
  (`%LOCALAPPDATA%\Packages\<tên họ>\LocalState\Deskway`, Windows xoá khi gỡ) và không ghi registry.
- `ci/win-store.ps1`, `.github/workflows/store.yml`: thử trên Windows thật, kèm bộ kiểm tra của Microsoft (WACK) và đo RAM.

## Luật của Store cần giữ (Microsoft Store Policies 7.20)
- 10.2.1: nhân Chromium không cũ hơn bản mới nhất quá 2 phiên bản lớn, vá lỗi bảo mật nhanh. Chrome ra bản lớn mỗi hai tuần.
- 10.2.2: không tải mã về để đổi hay thêm chức năng ngoài phần đã mô tả. Gói AI phải nằm sẵn trong gói Store.
- 10.5.1: có trang chính sách riêng tư, sửa trước khi thêm tính năng gửi dữ liệu.
- 10.7: chỉ khai những tiếng mà giao diện có đủ.
- 11.16: có AI tạo nội dung thì phải khai trong phần giới thiệu và có nút báo nội dung xấu.
