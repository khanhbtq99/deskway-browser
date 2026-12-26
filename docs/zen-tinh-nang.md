# Tính năng của Zen và Deskway

So với Zen 1.28b (bản chạy thật trong máy thử, cùng trang cài đặt, phím tắt và chuỗi chữ của chính bản này).
Cập nhật: 24/12/2026.

Bản 0.2.8 đã phát hành; các dòng dưới là bản đang làm (0.2.9 trở đi).

Ký hiệu: **có** = có và đã chạy trên Windows · **một phần** = có nhưng kém Zen hoặc chưa thử trên Windows ·
**thiếu** = chưa có · **không làm được** = nhân Chromium (CEF) không cho, ghi cách gần nhất.

## 1. Không gian (Spaces) — Khánh dùng nhiều nhất

| Tính năng của Zen | Deskway | Ghi chú |
|---|---|---|
| Tạo, đổi tên, xoá không gian | có | Menu chuột phải biểu tượng không gian |
| Biểu tượng không gian | có | Bộ biểu tượng vẽ sẵn hoặc emoji; tab cũng đặt được emoji |
| Đổi bằng Alt+1…9 | có | Ctrl+Alt+số vẫn dùng được |
| Không gian kế tiếp, trước đó: Ctrl+Alt+→/← | có | |
| Vuốt ngang hoặc Ctrl+lăn chuột trên thanh bên để đổi, có hiệu ứng trượt | có | Ctrl+lăn chuột trên thanh bên đổi không gian (máy Windows thử đổi được); vuốt bàn di chuột chưa thử được trên máy ảo |
| Màu riêng cho từng không gian, nhuộm cả khung cửa sổ | một phần | Một màu, nhuộm nền thanh bên và khung quanh trang. Zen trộn nhiều màu thành dải chuyển; khung quanh trang của Deskway do CEF vẽ chỉ nhận một màu đặc, nên dải chuyển sẽ lệch màu ở chỗ giáp thanh bên |
| Tab ghim riêng từng không gian | có | |
| Essentials: ô tab ghim dùng chung mọi không gian | có | Chuột phải ô ghim > Ghim ở mọi không gian; ô dùng chung có chấm nhỏ ở góc, luôn dùng đăng nhập chung |
| Chuyển tab sang không gian khác | có | Menu tab, hoặc kéo tab thả lên biểu tượng không gian |
| Chuyển mọi tab trong cửa sổ sang một không gian | có | Menu biểu tượng không gian: chuyển mọi tab đang xem sang đây, đảo tab giữ nguyên |
| Cho cả không gian ngủ, cho các không gian khác ngủ | có | Menu không gian (máy Windows thử: tab đang chạy giảm từ 7 còn 5) |
| Hồ sơ riêng từng không gian (cookie, đăng nhập tách nhau) | có | Menu không gian > Đăng nhập riêng (máy Windows thử: cookie của không gian riêng và không gian thường tách hẳn, hồ sơ nằm riêng trên đĩa) |
| Khoá không gian bằng Windows Hello | có | Menu biểu tượng không gian hoặc thanh lệnh; mỗi lần mở Deskway, vào không gian khoá phải xác nhận mã PIN, vân tay hoặc khuôn mặt |
| Điều hướng liên kết từ ứng dụng khác vào không gian chọn sẵn | có | Menu biểu tượng không gian: Nhận liên kết từ ứng dụng khác ở đây |
| Nút Dọn tab chưa ghim, Ctrl+Shift+K | có | |
| Chia sẻ không gian, thư mục bằng đường dẫn | thiếu | Zen dùng máy chủ riêng |
| Đồng bộ không gian giữa các máy | thiếu | Cần tài khoản và máy chủ |

## 2. Glance (Shift+bấm) — Khánh dùng nhiều nhất

| Tính năng của Zen | Deskway | Ghi chú |
|---|---|---|
| Shift+bấm liên kết mở khung xem nhanh trên trang | có | |
| Nền tối phủ trang phía sau, bấm ra ngoài để đóng | có | |
| Cột nút cạnh khung: đóng, mở thành tab, chia đôi | có | |
| Ctrl+O mở thành tab, Esc đóng | có | Mở thành tab giữ đúng trang đang xem nhưng tải lại trang |
| Hiệu ứng khung bung ra từ chỗ liên kết | không làm được | Khung là một cửa sổ con của CEF, di chuyển từng khung hình làm trang dàn lại liên tục. Gần nhất: hiện thẳng, không hiệu ứng |
| Mục "Xem nhanh" trong menu chuột phải liên kết | có | |
| Glance cho dấu trang, cho liên kết ra trang khác từ tab ghim | có | Shift+bấm ở trang Dấu trang; liên kết ra trang khác từ tab ghim (tắt được trong Cài đặt) |
| Chọn phím kích hoạt (Shift, Alt, Ctrl) | có | Cài đặt > Chung > Phím xem nhanh liên kết (máy Windows thử: Alt+bấm mở xem nhanh) |
| Tìm chữ bôi đen trong Glance | có | Chuột phải chữ bôi đen: Tìm xem nhanh (Glance), hoặc tìm ở tab mới |

## 3. Thanh bên và bố cục

| Tính năng của Zen | Deskway | Ghi chú |
|---|---|---|
| Tab dọc ở thanh bên, cửa sổ không viền | có | |
| Trang nổi thành thẻ cách mép cửa sổ | một phần | Có khoảng cách 8 px; góc chưa bo tròn được (CEF không cho bo góc khung trang) |
| Chế độ thu gọn: thanh bên ẩn, rê mép trái thì hiện | có | |
| Kéo chỉnh độ rộng thanh bên | có | |
| Thanh bên chỉ còn biểu tượng | có | Cột 60 px, rê chuột vào thì hiện đầy đủ đè lên trang (chạy trên Windows) |
| Thanh bên bên phải | có | Cài đặt hoặc thanh lệnh (chạy trên Windows) |
| Hiện thoáng thanh công cụ khi đổi tab ở chế độ thu gọn | có | Thanh bên thu gọn hiện thoáng khi đổi không gian hoặc đổi tab bằng phím rồi tự ẩn (máy Windows thử) |
| Kéo cửa sổ từ mép trên của trang | có | Kéo ở dải hở 8 px phía trên trang (máy Windows thử kéo được cửa sổ) |
| Nền cửa sổ Mica, Acrylic của Windows 11 | thiếu | Đã xem lại: RAM gần như không đổi, nhưng CEF vẽ khung cửa sổ và thanh bên bằng màu đặc, muốn thấy Mica phải làm cả cửa sổ trong suốt và tự vẽ lại khung; công sức lớn so với lợi ích, để sau |
| Làm mờ cửa sổ không dùng | có | Thanh bên nhạt đi khi cửa sổ không dùng |
| Vòng quay báo trang đang tải | có | |
| Thanh địa chỉ nổi giữa màn hình | một phần | Thanh bên thu gọn: Ctrl+L, Ctrl+T mở thanh lệnh nổi giữa màn hình, có gợi ý (máy Windows thử; tắt được ở Cài đặt); thanh bên mở đầy đủ thì thanh lệnh vẫn nằm trong thanh bên |

## 4. Tab

| Tính năng của Zen | Deskway | Ghi chú |
|---|---|---|
| Thư mục tab (lồng nhau, thư mục con, gỡ thư mục) | có | Đảo tab có màu (Zen không có) và đảo con lồng một tầng: chuột phải đầu đảo > Thêm đảo con, Lồng vào đảo…, Đưa ra khỏi đảo cha |
| Thư mục sống (RSS, pull request GitHub) | một phần | RSS và Atom có (chạy trên Windows); pull request GitHub cần mã truy cập GitHub của Khánh |
| Đổi tên, đổi biểu tượng một tab | có | Menu tab: Đổi tên tab, Dùng emoji làm biểu tượng tab |
| Tab ghim trở về trang đã ghim, sửa địa chỉ ghim | có | Chuột phải ô ghim: Về trang đã ghim, Lấy trang này làm trang ghim (máy Windows thử về lại đúng trang ghim) |
| Đóng tab thì về tab dùng gần nhất | có | |
| Ctrl+Tab theo thứ tự dùng gần nhất | có | Bật ở Cài đặt > Chung (máy Windows thử đúng thứ tự) |
| Hỏi trước khi đóng nhiều tab | một phần | Hỏi khi đóng từ 4 tab trở lên (Đóng các tab khác, Đóng tab bên dưới); máy Windows thử chưa bấm được vào menu này |
| Đóng tab khi bấm Lùi mà không còn trang trước | có | Với tab mở từ liên kết; tắt được ở Cài đặt |
| Nhân bản tab, mở lại tab vừa đóng, tắt tiếng tab | có | |
| Kéo thả tab | có | |
| Xem trước nội dung khi rê chuột lên tab ghim (Gmail, Lịch, Notion, Figma) | một phần | Rê chuột lên ô ghim: ảnh phần đầu trang chụp lần cuối tab hiện, kèm tiêu đề (chạy trên Windows); chưa phải nội dung sống |
| Tab ngủ, nén bộ nhớ tab ẩn | có | Deskway mạnh hơn: tab lạnh nén bộ nhớ mà không tải lại |

## 5. Chia đôi màn hình

| Tính năng của Zen | Deskway | Ghi chú |
|---|---|---|
| Hai trang cạnh nhau | có | |
| Lưới, xếp dọc, xếp ngang, 3-4 trang, kéo đổi chỗ | có | 2 đến 4 trang theo cột, hàng hoặc lưới; kéo một tab thả lên tab đang chia để đổi chỗ, hoặc menu tab (máy Windows thử đổi chỗ được) |
| Phím tắt Ctrl+Alt+G/V/H/U, chia đôi trống | có | Chưa có ô trống |
| Mở liên kết sang ô chia đôi | có | Menu chuột phải |

## 6. Thanh địa chỉ, tìm kiếm, công cụ trang

| Tính năng của Zen | Deskway | Ghi chú |
|---|---|---|
| Bảng lệnh: gõ tên hành động (tạo không gian, chia đôi…) | có | Gõ không dấu cũng được; có thêm máy tính (gõ 2+3*4) |
| Gợi ý từ bộ máy tìm kiếm | có | Có, tắt được; không gửi ở không gian riêng tư (máy Windows thử: gợi ý hiện khi gõ) |
| Từ khoá bộ máy tìm kiếm, phím Tab để tìm trong một trang | có | @yt, @wiki, @gh, @maps, @dich, @g, @b, @ddg, @img; phím Tab chọn (gợi ý @yt hiện đúng trên Windows) |
| Chép địa chỉ Ctrl+Shift+C | có | |
| Chép địa chỉ dạng Markdown | có | Ctrl+Alt+Shift+C |
| Bảng thông tin trang (quyền, tiện ích của trang) | có | Bấm số quảng cáo đã chặn ở thanh lệnh: kết nối, quyền đã nhớ (quên được), chặn quảng cáo, phần tử đã ẩn, Boost, xoá cookie |
| Chế độ đọc | có | Menu chuột phải hoặc bảng lệnh |
| Chụp màn hình trang | có | Lưu vào Tải xuống |
| Chia sẻ trang | có | Menu tab hoặc thanh lệnh: mở bảng Chia sẻ của Windows (gửi qua Zalo, mail, Lân cận...) |
| Dịch trang | có | |
| Ẩn phần tử trên trang (Zap) | có | |
| Boosts: đổi màu, phông, CSS cho từng trang | có | Phủ màu, nền tối, tương phản, độ sáng, độ đậm màu, phông, CSS riêng; áp ngay |

## 7. Cửa sổ, media, khác

| Tính năng của Zen | Deskway | Ghi chú |
|---|---|---|
| Cửa sổ riêng tư | có | Là không gian riêng tư (Ctrl+Shift+N): không lưu lịch sử, đăng nhập mất khi đóng |
| Nhiều cửa sổ | có | Ctrl+N hoặc menu không gian > Mở trong cửa sổ mới: mỗi cửa sổ một không gian, thanh bên riêng; chọn không gian đang ở cửa sổ kia thì hai cửa sổ đổi cho nhau; đóng cửa sổ thêm thì tab vẫn còn. Tách một tab ra cửa sổ riêng cũng được (máy Windows thử cả hai) |
| Little Zen: cửa sổ nhỏ cho liên kết từ ứng dụng khác | có | Bật ở Cài đặt; đóng cửa sổ nhỏ là đóng tab (chạy trên Windows) |
| Video nổi | có | Menu chuột phải |
| Tự bật video nổi khi rời tab đang phát | có | |
| Phát nội dung có DRM (Netflix, Spotify web) | không làm được | CEF không kèm Widevine; muốn có phải xin giấy phép Google. Gần nhất: mở trang đó bằng trình duyệt khác |
| Thư viện: lịch sử, dấu trang, tải xuống | có | |
| Hiệu ứng tải xuống | có | Mũi tên rơi vào nút tải xuống, kèm tiến độ trong thanh bên |
| Đổi phím tắt | có | Cài đặt > Phím tắt (máy Windows thử: phím mới ăn ngay, không cần mở lại) |
| Mods (giao diện cộng đồng) | một phần | Cài đặt > Tự chỉnh giao diện (CSS) áp lên thanh bên; chưa có kho mod chung |
| Đặt làm trình duyệt mặc định | có | |
| Mở cùng Windows | có | Cài đặt > Chung (máy Windows thử: bật thì ghi vào danh sách khởi động, tắt thì gỡ) |
| Tự cập nhật | có | |
| Lưu mật khẩu khi đăng nhập | có | Thêm gợi ý mật khẩu mạnh ở trang đăng ký, tự lưu (như Chrome) |
| Nhập dữ liệu trình duyệt khác | có | Kể cả từ Zen |
| Kiểm tra chính tả | một phần | Chromium gạch chân chữ sai, chuột phải để xem gợi ý sửa (tiếng Anh chạy trên Windows); chưa bật được từ điển tiếng Việt |

## Deskway có mà Zen không có

Cài tiện ích từ Cửa hàng Chrome, đảo tab, máy tính và tìm nhanh @ ở thanh lệnh, gợi ý mật khẩu mạnh, chặn quảng cáo sẵn (cả YouTube), SponsorBlock, bảng web Zalo/Messenger/Telegram, tab lạnh nén bộ nhớ.

## Đếm

Tính trên 82 tính năng của Zen ở trên: **có 54**, **một phần 23**, **thiếu 3**, **không làm được 2**.
Các dòng "chờ thử trên Windows" chuyển sang "có" khi máy Windows chạy qua.


## Cần tài khoản, máy chủ hay giấy phép (để Khánh quyết)

- Đồng bộ không gian, tab, mật khẩu giữa các máy: cần tài khoản và một máy chủ để giữ dữ liệu.
- Chia sẻ không gian hay thư mục bằng đường dẫn: cần máy chủ.
- Phát Netflix, Spotify web (DRM Widevine): cần giấy phép của Google.
- Thư mục sống lấy pull request GitHub: cần khoá truy cập GitHub của chính Khánh.
- Mods giao diện cộng đồng: cần một kho mod (của Zen hoặc tự dựng).
- Bỏ cảnh báo SmartScreen khi cài: cần chứng chỉ ký mã trả phí.
