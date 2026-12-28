# Deskway

Trình duyệt nhẹ cho Windows, lấy cảm hứng từ Arc, Zen và Opera One.
Vỏ viết bằng **Rust**, nhân **Chromium** qua CEF 158 (Chromium Embedded Framework), nên trang web hiển thị như Chrome và dùng được tiện ích của Chrome.

![Deskway trên Windows](docs/01-giao-dien.jpg)

Chạy thật (CEF 158 trên Linux, đảo tab và chia đôi màn hình VnExpress / Dân Trí, quảng cáo đã chặn):

![Chạy thật](docs/10-chay-that.jpg)

## Có gì

| Tính năng | Lấy ý từ | Ghi chú |
|---|---|---|
| Tab dọc ở thanh bên, cửa sổ không viền | Arc, Zen | Nút đóng/thu nhỏ/phóng to nằm trong thanh bên, kéo cửa sổ ở hàng trên cùng của thanh bên. Thanh bên nhạt đi khi cửa sổ không dùng. Mở lại đúng vị trí và cỡ cửa sổ lần trước |
| Đảo tab (tab islands) tự động | Opera One | Ctrl+bấm hay `target=_blank` từ một tab: tab mới vào cùng đảo. Đảo có màu, tên (bấm đúp để đổi), thu gọn, bỏ nhóm, đóng cả đảo. Đảo con lồng một tầng (chuột phải đầu đảo: Thêm đảo con, Lồng vào đảo…) |
| Tab ghim dạng ô vuông (Essentials) | Arc, Zen | Kéo tab lên khu ghim, hoặc Ctrl+Shift+P. Chuột phải ô ghim: Ghim ở mọi không gian (Essentials dùng chung, có chấm nhỏ ở góc), Về trang đã ghim |
| Không gian (Spaces / Workspaces) | Arc, Zen, Opera | Mỗi không gian có danh sách tab, biểu tượng và màu riêng; màu nhuộm cả thanh bên và khung quanh trang. Alt+1…9 hoặc Ctrl+Alt+→/← để đổi, Ctrl+lăn chuột hay vuốt ngang trên thanh bên cũng đổi (có hiệu ứng trượt). Cho cả không gian ngủ, hoặc các không gian khác ngủ |
| Thanh lệnh | Arc (Command Bar), Zen | Ctrl+L / Ctrl+T: gõ địa chỉ hoặc tìm (thanh bên thu gọn thì thanh lệnh nổi giữa màn hình như Zen), gợi ý từ tab đang mở, dấu trang, lịch sử, tab đã lưu trữ và công cụ tìm kiếm. Gõ tên việc để chạy lệnh (không dấu cũng được, vd "chia luoi"). Gõ phép tính (2+3*4) để ra kết quả, Enter chép. Gõ @yt, @wiki, @gh, @maps, @dich rồi chữ cần tìm để tìm thẳng trên trang đó |
| Chia màn hình | Arc, Zen | Ctrl+Shift+D chia đôi; Ctrl+Alt+G lưới đến 4 trang, Ctrl+Alt+V theo cột, Ctrl+Alt+H theo hàng, Ctrl+Alt+U thôi chia. Chuột phải tab: thêm vào hoặc bỏ khỏi màn hình chia |
| Xem nhanh liên kết | Arc (Peek), Zen (Glance) | Shift+bấm liên kết (đổi sang Alt hay Ctrl ở Cài đặt): trang mở trong khung nổi, trang phía sau tối đi. Cột nút bên phải: đóng, mở thành tab (Ctrl+O), chia đôi. Bấm ra ngoài hoặc Esc để đóng |
| Bảng web bên cạnh | Opera (Messengers) | Zalo, Messenger, Telegram (thêm trang tuỳ ý) mở ở khung bên phải mà không chiếm tab, vẫn giữ đăng nhập |
| Chặn quảng cáo sẵn | Opera, Brave | adblock-rust (bộ máy của Brave) với EasyList, EasyPrivacy, uBlock, ABPVN (cho trang Việt). Chặn mạng + ẩn khung quảng cáo. Bấm số trên thanh lệnh để tắt cho trang đó |
| Chặn quảng cáo YouTube | uBlock Origin | Xoá danh sách quảng cáo khỏi dữ liệu trình phát trước khi YouTube đọc, chặn yêu cầu quảng cáo, ẩn khung quảng cáo; nếu quảng cáo video vẫn lọt thì tự bấm bỏ qua hoặc tắt tiếng và tua hết |
| SponsorBlock | Tiện ích SponsorBlock | Tự bỏ qua đoạn tài trợ, tự quảng cáo, kêu gọi đăng ký; vạch màu trên thanh tiến trình; nút "Xem lại". Chỉ gửi 4 ký tự đầu mã băm của mã video, như tiện ích gốc |
| Ẩn phần tử trên trang | Arc (Boosts, Zap) | Chuột phải tab → "Ẩn phần tử…", bấm vào thứ muốn ẩn. Lần sau mở trang vẫn ẩn; khôi phục trong cài đặt |
| Tab lạnh | mới | Tab ẩn 30 giây được xả bộ nhớ đệm, đóng băng và nén bộ nhớ; bấm lại chạy tiếp ngay, không tải lại. Xem mục RAM |
| Tab ngủ | Arc, Opera, Edge | Tab không dùng quá 30 phút (đổi được) bị đóng tiến trình, giữ tiêu đề; bấm vào là tải lại. Tab đang phát nhạc, video thì không ngủ |
| Tự cập nhật | Chrome | Tải ở nền phần file đã đổi, kiểm chữ ký, cài khi tắt app. Mất điện giữa chừng hay bản mới không mở được thì tự về bản cũ. Hai kênh: Ổn định và Thử |
| Bộ cài | | Deskway-Setup.exe cài cho riêng tài khoản Windows (không cần quyền quản trị) vào %LOCALAPPDATA%\Programs\Deskway, có lối tắt menu Start, gỡ được trong Cài đặt của Windows. Dữ liệu ở %LOCALAPPDATA%\Deskway dùng chung với bản giải nén, gỡ thì hỏi trước khi xoá. Vẫn có file zip |
| Tự lưu trữ tab | Arc | Tuỳ chọn: tab không mở sau 12 giờ đến 30 ngày tự đóng, vẫn tìm lại được ở thanh lệnh |
| Biểu tượng loa, tắt tiếng tab | Chrome, Arc | Bấm biểu tượng loa ở tab để tắt hoặc bật tiếng |
| Khởi động lười | | Mở lại 50 tab cũ cũng chỉ tạo tiến trình cho tab đang xem |
| Nhập dữ liệu | | Từ Opera One/GX, Arc, Zen, Chrome, Edge, Brave, Vivaldi, Cốc Cốc: tab đang mở, tab ghim và nhóm tab (đọc file phiên SNSS), không gian và thư mục của Arc/Zen (thành đảo tab), dấu trang (cả Speed Dial của Opera, bỏ Thùng rác), lịch sử, danh sách tiện ích (bấm để cài lại). Màn hình nhập ghi rõ phần nào được, phần nào không và vì sao |
| Trang cài đặt riêng | Arc, Opera | Mở như một tab, chia 9 mục, có ô tìm cài đặt; gồm cả nhập dữ liệu, mật khẩu, cập nhật |
| Menu chuột phải | Chrome, Opera | Trên trang: mở liên kết ở tab mới, tab nền, chia đôi, xem nhanh; lưu và mở ảnh; video nổi; tìm và dịch chữ bôi đen; dịch trang; ẩn phần tử; tắt chặn quảng cáo ở trang; kiểm tra phần tử. Ở thanh bên: tab, đảo, không gian và vùng trống đều có menu riêng |
| Thêm tab trong đảo | | Nút + trên đầu đảo và mục trong menu chuột phải; kéo tab vào và ra khỏi đảo |
| Kéo chỉnh độ rộng thanh bên | Arc, Zen | Kéo mép phải, bấm đúp để về mặc định, nhớ độ rộng |
| Icon | | Chữ D bằng kính mờ trên nền than chì: thân chữ là ba tab dọc, tab đang mở có vạch cam. Vẽ ở lưới 1024, bản 16 đến 32 px vẽ riêng cho rõ trên thanh tác vụ (xem docs/11-icon-mau.png) |
| Mật khẩu | Mọi trình duyệt | Đăng nhập một trang https thì thanh bên hỏi lưu (Lưu, Không, Không bao giờ). Nhập file CSV mà Opera, Chrome, Edge, Firefox, Zen, Bitwarden tự xuất. Lưu mã hoá bằng DPAPI của Windows, tự điền ở trang https đúng tên miền, cả ô đăng nhập vẽ muộn. Không đọc thẳng mật khẩu của trình duyệt khác vì không phá lớp mã hoá của nó |
| Tiện ích Chrome | | Tiện ích chạy trong mọi tab (đã thử trên Windows và Linux bằng tiện ích có content script). Bấm liên kết Cửa hàng Chrome ở tab nào cũng mở trong cửa sổ kiểu Chrome, nơi nút "Thêm vào Chrome" chạy. Biểu tượng tiện ích nằm dưới thanh địa chỉ như Zen, bấm để mở bảng điều khiển của tiện ích |
| Tải xuống | | Tự lưu vào thư mục Tải xuống, tiến độ trong thanh bên, mở file hoặc mở thư mục |
| Hỏi quyền gọn | Arc | Trang xin camera, micro, vị trí…: thẻ hỏi trong thanh bên, có "Nhớ cho trang này" |
| Tìm trong trang | | Ctrl+F dùng chính thanh lệnh, hiện số kết quả |
| Thanh bên thu gọn | Zen (Compact mode) | Ctrl+Shift+S: thanh bên ẩn hẳn, trang rộng hết cỡ; rê chuột ra mép trái thì thanh bên hiện đè lên trang (trang không bị dàn lại), rời chuột thì ẩn |
| Trang nổi thành thẻ | Zen | Trang web cách mép cửa sổ 8 px, nền xung quanh cùng màu thanh bên; chia đôi màn hình thành hai thẻ cách nhau 8 px |
| Tên không gian, nút Dọn | Zen (Clear) | Tên không gian với đường kẻ mảnh; rê chuột hiện nút Dọn đóng các tab lẻ (giữ tab ghim và đảo tab), Ctrl+Shift+T mở lại |
| Thư viện | Chrome, Opera | Ctrl+H lịch sử theo ngày, có tìm và xoá từng mục; Ctrl+Shift+O dấu trang theo thư mục (cả dấu trang nhập từ Opera, Chrome, Arc, Zen); xoá dữ liệu duyệt (lịch sử theo khoảng thời gian, bộ nhớ đệm, cookie, dữ liệu trang) |
| Dấu trang | | Ctrl+D thêm hoặc bỏ, cũng có trong menu chuột phải của trang và của tab |
| In trang | | Ctrl+P |
| Trình duyệt mặc định | | Cài đặt > Chung > Đặt làm mặc định: đăng ký Deskway với Windows (không cần quyền quản trị), thêm lối tắt vào menu Start và mở đúng trang chọn ứng dụng mặc định của Windows |
| Kéo thả | Arc | Kéo tab vào đảo, ra danh sách, lên khu ghim, sang biểu tượng không gian khác |
| Chặn popup không do người bấm | | Popup đăng nhập (Google, Facebook) do người bấm vẫn mở thành cửa sổ nhỏ |
| Không gian riêng tư | Zen, Chrome | Ctrl+Shift+N: không lưu lịch sử, đăng nhập mất khi đóng. Không gian nào cũng có thể đăng nhập riêng (menu không gian) |
| Video tự nổi | Zen | Đang xem video mà đổi tab thì video nổi ở góc; quay lại thì thu về |
| Chế độ đọc, chụp màn hình trang | Zen, Edge | Menu chuột phải trang hoặc bảng lệnh; ảnh chụp lưu vào Tải xuống |
| Gợi ý mật khẩu mạnh | Chrome | Ở trang đăng ký, thanh bên hỏi dùng mật khẩu ngẫu nhiên 17 ký tự, điền sẵn và tự lưu khi đăng ký |
| Đổi phím tắt | Zen | Cài đặt > Phím tắt: bấm Đổi rồi bấm tổ hợp mới |
| Boosts | Zen, Arc | Chuột phải tab hoặc thanh lệnh "boost": phủ màu, nền tối cho trang chưa có chế độ tối, tương phản, độ sáng, độ đậm màu, phông chữ, CSS riêng. Áp ngay cho mọi tab của trang đó, nhớ cho lần sau |
| Thư mục sống | Zen (Live Folders) | Đảo tab theo dõi một nguồn tin RSS hoặc Atom: bài mới tự vào đầu đảo thành tab đang ngủ (không tốn RAM), 30 phút xem lại một lần, giữ 12 bài mới nhất |
| Nhiều cửa sổ | Zen, Chrome | Ctrl+N hoặc chuột phải biểu tượng không gian > Mở trong cửa sổ mới. Mỗi cửa sổ một không gian và thanh bên riêng; chọn không gian đang mở ở cửa sổ kia thì hai cửa sổ đổi cho nhau. Đóng cửa sổ thêm thì tab và không gian vẫn còn; đóng cửa sổ chính là đóng Deskway |
| Tab nóng lạnh | Riêng của Deskway | Tab đang dùng có chấm cam, để yên thì chấm nhạt dần, tab đã cho ngủ phủ lớp băng. Chân thanh bên ghi RAM các tab đang giữ (mỗi tab tự báo bộ nhớ riêng 5 giây một lần); bấm vào xem từng tab và cho ngủ. Tắt được ở Cài đặt > Tab và bộ nhớ |
| Tách tab ra cửa sổ riêng | Zen, Chrome | Chuột phải tab: tách ra cửa sổ riêng (để xem ở màn hình khác); đóng cửa sổ đó thì tab về lại cửa sổ chính |
| Liên kết từ ứng dụng khác | Zen (Little Zen) | Tuỳ chọn mở ở cửa sổ nhỏ riêng, đóng là xong; hoặc chọn không gian nhận liên kết (menu biểu tượng không gian) |
| Thanh bên chỉ còn biểu tượng | Zen | Cột 60 px, rê chuột vào thì hiện đầy đủ đè lên trang. Thanh bên đặt được ở bên phải |
| Emoji làm biểu tượng | Zen | Cho không gian và cho từng tab |
| Glance thêm chỗ | Zen | Shift+bấm ở trang Dấu trang; liên kết ra trang khác từ tab ghim (như Gmail) tự mở bằng Glance; chuột phải chữ bôi đen: Tìm xem nhanh |
| Chia sẻ trang | Zen, Edge | Menu tab hoặc thanh lệnh: mở bảng Chia sẻ của Windows để gửi qua ứng dụng khác, mail, Lân cận |
| Khoá không gian bằng Windows Hello | Zen | Menu biểu tượng không gian: mỗi lần mở Deskway, vào không gian khoá phải xác nhận mã PIN, vân tay hoặc khuôn mặt |
| Xem trước tab ghim | Arc | Rê chuột lên ô ghim: ảnh phần đầu trang chụp lần cuối tab hiện, kèm tiêu đề |
| Tự chỉnh giao diện | Zen (Mods) | Cài đặt > Chung: CSS riêng áp lên thanh bên |
| Chọn theme | | Cài đặt > Chung > Theme: Frost (mặc định) hoặc Calm Workspace, mỗi theme có sáng và tối, đổi ngay ở mọi cửa sổ |
| Chủ đề sáng / tối theo Windows, tiếng Việt toàn bộ | Deskmark | Cùng bảng màu than chì, phông Inter, Space Grotesk, JetBrains Mono với Deskmark |

Phím tắt: Ctrl+T tab mới · Ctrl+L thanh lệnh · Ctrl+F tìm trong trang · Ctrl+D dấu trang · Ctrl+H lịch sử · Ctrl+Shift+O dấu trang · Ctrl+P in · Ctrl+W đóng · Ctrl+Shift+T mở lại tab vừa đóng · Ctrl+Tab / Ctrl+Shift+Tab · Ctrl+1…9 · Alt+1…9 hoặc Ctrl+Alt+1…9 đổi không gian · Ctrl+Alt+→/← không gian kế, trước · Ctrl+Shift+K dọn tab chưa ghim · Alt+←/→ · Ctrl+R, F5 · Ctrl+Shift+D chia đôi · Ctrl+Alt+G/V/H/U chia lưới, cột, hàng, thôi chia · Ctrl+Shift+N không gian riêng tư · Ctrl+Alt+Shift+C chép địa chỉ dạng Markdown · Ctrl+Shift+P ghim · Ctrl+Shift+S thu gọn · Ctrl+Shift+C chép địa chỉ · Ctrl+= / Ctrl+- / Ctrl+0 phóng to · F11 toàn màn hình · F12 công cụ nhà phát triển · Shift+bấm liên kết để xem nhanh, Ctrl+O mở thành tab, Esc đóng.

## Kiến trúc

```
Deskway.exe (Rust)
├── Cửa sổ CEF Views (không viền), bố cục ngang
│   ├── Thanh bên: 1 BrowserView chạy ui/sidebar.html (HTML/CSS/JS thuần, ~1.000 dòng, không thư viện)
│   │      └─ gửi lệnh JSON qua window.deskway.send() → tiến trình chính (chỉ trang này có cầu nối)
│   └── Khung nội dung: mỗi tab đang thức là 1 BrowserView kiểu Alloy; chỉ tab đang xem hiện
├── Cửa sổ kiểu Chrome riêng: Cửa hàng Chrome, chrome://extensions, bảng điều khiển tiện ích
├── src/model.rs     mô hình tab / đảo / không gian / ghim (thuần Rust, có kiểm thử)
├── src/blocker.rs   adblock-rust, tải danh sách nền, lưu bộ máy đã biên dịch (nạp lại ~3 ms)
├── src/shell.rs     tab sống/ngủ, phím tắt, lệnh từ thanh bên, lưu phiên
├── src/handlers.rs  handler CEF: popup, tiêu đề, favicon, chặn yêu cầu trên luồng IO, tải xuống, quyền
├── src/import.rs    đọc dữ liệu Arc (StorableSidebar.json), Zen (mozlz4), Opera/Chrome (Bookmarks, History)
├── src/app.rs       cờ Chromium, cầu nối JS cho thanh bên, chèn mô-đun YouTube trước mã của trang
└── assets/youtube.js chặn quảng cáo YouTube + SponsorBlock
```

Vì sao chọn CEF chứ không phải WebView2 hay tự fork Chromium:

- **WebView2** (Edge) nhẹ khi cài vì dùng chung bộ chạy của Windows, nhưng không cài được tiện ích từ Cửa hàng Chrome (chỉ nạp được thư mục tiện ích giải nén với một phần API), và Google chặn đăng nhập trong khung nhúng. Không hợp với một trình duyệt hằng ngày.
- **Fork Chromium** như Arc, Opera, Brave: làm được mọi thứ nhưng một bản dựng mất nhiều giờ trên máy rất mạnh và cần cả đội để theo kịp bản vá bảo mật mỗi tuần.
- **CEF** dùng đúng mã Chromium, có hệ thống tiện ích của Chrome và trang `chrome://extensions`, cập nhật theo Chromium (CEF 158 ứng với Chromium 158), và crate `cef` của nhóm Tauri cho dùng trực tiếp từ Rust.

CEF chỉ cho một BrowserView "kiểu Chrome" trong mỗi cửa sổ, nên tab và thanh bên dùng kiểu Alloy (nhẹ, không thanh công cụ của Chrome), còn Cửa hàng Chrome và trang quản lý tiện ích mở trong một cửa sổ kiểu Chrome riêng. Tiện ích cài ở đó dùng chung hồ sơ nên chạy trong mọi tab.

## RAM: ba tầng cho mỗi tab

Phần lớn RAM của trình duyệt nhân Chromium là **tiến trình render của từng trang**, không phải phần vỏ, nên viết vỏ bằng Rust chưa đủ. Các cách quen thuộc (cờ Chromium, gộp tiến trình) đo trên máy ảo chỉ giảm 0 đến 12%. Deskway chia tab thành ba tầng theo lúc dùng gần nhất:

1. **Đang mở**: tab chạy bình thường.
2. **Tab lạnh** (cách mới, sau 30 giây bị ẩn, đổi được): Deskway báo cho Chromium trong tiến trình của tab là máy thiếu bộ nhớ (bỏ ảnh đã giải mã, bộ nhớ đệm phông, mã JavaScript đã biên dịch), dọn rác V8, đóng băng trang (hẹn giờ, JavaScript, hoạt hình dừng hẳn), rồi chính tiến trình render đẩy bộ nhớ của nó ra vùng nén của hệ điều hành (Windows: `SetProcessWorkingSetSize`, đi vào Memory Compression của Windows 10/11; Linux: `madvise(MADV_PAGEOUT)` vào zram). Bấm lại tab: rã đông và chạy tiếp, **không tải lại**, giữ vị trí cuộn, chữ đang gõ, trạng thái trang. Tab đang phát nhạc không bị làm lạnh.
3. **Tab ngủ** (sau 30 phút, hoặc khi vượt số tab thức tối đa): đóng hẳn tiến trình, bấm vào thì tải lại.

Số đo trên máy ảo Linux của GitHub (Xvfb, không GPU, cùng 6 trang: VnExpress, Dân Trí, YouTube, Wikipedia, GitHub và một tab trống). RAM là tổng PSS của mọi tiến trình **cộng phần zram đang chiếm**, để không tính "giảm" khi chỉ đẩy bộ nhớ đi chỗ khác trong RAM:

| Khi ẩn 5 trong 6 tab | 6 tab mở | Sau khi ẩn | Giảm | Mở lại tab |
|---|---|---|---|---|
| Không làm gì | 1.260–1.280 MB | như cũ | 0% | tức thì |
| Chỉ xả bộ nhớ đệm và đóng băng | 1.240 MB | 1.207 MB | 3% | tức thì |
| **Tab lạnh đầy đủ** | 1.282–1.292 MB | 778–782 + 157 nén = **935–938 MB** | **27%** | 12 ms, không tải lại |
| Tab lạnh + chế độ "Tiết kiệm" | 1.081 MB | 590–625 + 157 nén = **747–782 MB** | 39–42% so với mặc định | 17 ms, không tải lại |
| Tab ngủ | 1.277 MB | 751 MB | 41% | phải tải lại trang |
| Chrome, 6 tab | 960–1.130 MB | | | |
| Zen (Firefox), 6 tab | 2.230–2.380 MB | | | |

Nói gọn: tab lạnh lấy lại khoảng hai phần ba số RAM mà tab ngủ lấy được, nhưng tab vẫn sống và mở lại ngay. Đã kiểm tra trên máy ảo: sau khi đóng băng, hẹn giờ trong trang chạy 0 lần trong 5 giây; mở lại sau 60 giây, trang chạy tiếp sau 12 ms, biến JavaScript đặt trước đó vẫn còn và trang không tải lại. Số 12 ms đo trên tab trống; trang nặng sẽ lâu hơn một chút vì phải lấy bộ nhớ từ vùng nén về. Trên Windows, vùng nén là của chính Windows nên con số trong Task Manager (bộ nhớ riêng) sẽ giảm mạnh hơn; cần đo trên máy thật.

Những phần khác giữ RAM thấp: khởi động lười (mở lại 50 tab cũ chỉ tạo tiến trình cho tab đang xem), giới hạn số tab thức cùng lúc (mặc định 8), vỏ không có Node/Electron, chặn quảng cáo ở tiến trình chính (bộ máy 91 nghìn dòng lọc tốn khoảng 12 MB, 1,5 micro giây mỗi yêu cầu). Chế độ "Tiết kiệm" bật chế độ máy yếu của Chromium (bộ nhớ đệm nhỏ hơn). Cửa sổ hiện sau khoảng 0,6 giây, thanh bên sẵn sàng sau khoảng 1 giây trên máy ảo không GPU.

## Tự cập nhật

Deskway tự kiểm tra bản mới khi mở và mỗi 6 giờ (tắt được trong cài đặt):

1. Đọc `manifest.json` và `manifest.json.sig` của kênh đang chọn. Chữ ký Ed25519 phải khớp khoá công khai nhúng lúc biên dịch (khoá chính hoặc khoá dự phòng), nên dù chỗ chứa bản cập nhật bị chiếm cũng không đẩy được file lạ vào máy.
2. So mã SHA-256 từng file, **chỉ tải file đã đổi**. Thư viện Chromium (khoảng 300 MB) chỉ đổi khi nâng CEF; bản thường chỉ tải `Deskway.dll` và vài file nhỏ. Tải thẳng ra đĩa, đứt mạng hay tắt Deskway thì lần sau tải tiếp.
3. Khi tắt Deskway, hoặc bấm "Khởi động lại để cập nhật": `deskway-update.exe` đợi Deskway tắt, kiểm lại chữ ký, **băm lại mọi file** rồi mới thay. Mỗi bước có ghi nhật ký; file bản mới đã bỏ thì xoá.
4. Nạp thử bản mới, rồi mở nó. Bản mới không nạp được, tắt ngang hoặc không hiện giao diện thì quay lại bản cũ và không tự cài lại bản đó (bấm Kiểm tra trong Cài đặt để thử lại).
5. Mất điện lúc đang thay file: Windows chạy `deskway-update.exe recover` ở lần đăng nhập kế tiếp (mục RunOnce, chỉ có trong lúc cập nhật) và trả về đúng bản cũ, kể cả khi `Deskway.exe` đang thiếu.

Giới hạn: phần mềm độc hại đã chạy được bằng tài khoản Windows của người dùng thì sửa thẳng được thư mục cài, chữ ký không chống được chuyện đó.

### Kênh thử và kênh ổn định

- Mỗi lần đẩy lên `main`, sau khi mọi bài thử qua, GitHub Actions đăng một **bản thử** (pre-release) lên [deskway-releases](https://github.com/khanhbtq99/deskway-releases) và trỏ kênh thử vào nó. Chỉ máy chọn Cài đặt > Cập nhật > Kênh cập nhật > **Thử** nhận bản này.
- Muốn mọi máy nhận: Actions > **Duyệt bản ổn định** > Run workflow (để trống phiên bản là lấy bản thử mới nhất). Workflow kiểm chữ ký, kiểm đủ file rồi chuyển đúng những file đã thử thành bản mới nhất, không dựng lại.
- Chạy workflow Build bằng tay (kể cả chế độ quick) không bao giờ phát hành.
- Đã duyệt nhầm một bản lỗi: máy không tự hạ phiên bản, nên đẩy bản sửa lên `main` rồi duyệt bản đó.

### Khoá ký

| Tên trong repo (Settings > Secrets and variables > Actions) | Loại | Là gì |
|---|---|---|
| `DESKWAY_UPDATE_KEY` | Secret | Khoá bí mật chính, ký mọi bản |
| `DESKWAY_UPDATE_PUBKEY` | Variable | Khoá công khai chính |
| `DESKWAY_UPDATE_PUBKEY_SPARE` | Variable | Khoá công khai dự phòng, có thể để trống và thêm sau. Khoá bí mật của nó cất ngoài GitHub |
| `RELEASES_TOKEN` | Secret | Fine-grained token chỉ cho `deskway-releases`, quyền Contents: Read and write |

Tạo khoá trong PowerShell: `& "$env:LOCALAPPDATA\Programs\Deskway\Deskway.exe" --update-keygen`. Bản phát hành đã có khoá chính nên lệnh này tạo khoá dự phòng; chỉ khi muốn tạo khoá chính mới thì thêm `--main`. Khoá ghi vào thư mục người dùng (`%USERPROFILE%`).

Khoá chính bị mất hoặc lộ:

1. Đặt khoá bí mật dự phòng làm secret `DESKWAY_UPDATE_KEY`, khoá công khai của nó làm `DESKWAY_UPDATE_PUBKEY`.
2. Tạo khoá dự phòng mới, đặt vào `DESKWAY_UPDATE_PUBKEY_SPARE`.
3. Phát hành và duyệt ngay. Máy nào đã có khoá dự phòng thì tự lên bản này, và từ đó không tin khoá cũ nữa.

Máy còn ở bản chưa có khoá dự phòng (tới 0.2.115) chỉ tin khoá chính: khi đổi khoá phải cài lại một lần bằng `Deskway-Setup.exe`.

### Thêm hay bỏ file trong gói

Bỏ một file khỏi gói thì ghi đường dẫn của nó vào `installer/removed-files.txt`, để máy đang có file đó xoá theo.

### Thử phần cập nhật

`tools/update-sim` dựng `deskway-update` thật cùng một Deskway giả, không cần CEF; `ci/update-sim.py` cắt ngang nó ở từng bước. `ci/win-update.ps1` thử với Deskway thật trên Windows, từ bản 0.2.115 đã phát hành.

## Biên dịch trên Windows

Cần: Windows 10/11 64-bit, [Rust](https://rustup.rs) (stable), Visual Studio 2022 Build Tools có "Desktop development with C++", CMake và Ninja (có sẵn trong Build Tools hoặc `winget install Kitware.CMake Ninja-build.Ninja`).

```powershell
# 1. Tải CEF 158 (một lần, khoảng 300 MB giải nén)
cargo install export-cef-dir --version 158.1.1 --locked
export-cef-dir --force "$env:USERPROFILE\.local\share\cef"
$env:CEF_PATH = "$env:USERPROFILE\.local\share\cef"
$env:PATH = "$env:PATH;$env:CEF_PATH"

# 2. Biên dịch
cargo build --release

# 3. Chạy (thư viện CEF phải tìm thấy qua PATH hoặc nằm cạnh file chạy)
.\target\release\deskway.exe
```

Để có thư mục gửi đi được, chép `target\release\deskway.exe`, `target\release\deskway-update.exe` cùng mọi file `.dll`, `.pak`, `.dat`, `.bin`, `.json` và thư mục `locales` trong `CEF_PATH` vào cùng một thư mục (bản này chạy không có sandbox; gói phát hành dùng `bootstrap.exe` của CEF làm `Deskway.exe` và `deskway_core.dll` làm `Deskway.dll`). File `.github/workflows/build-windows.yml` làm đúng việc này trên GitHub Actions và xuất ra `Deskway-windows-x64.zip`.

Kiểm thử phần không cần CEF (chạy được trên mọi máy):

```powershell
cargo test --release --features dox
```

Hồ sơ người dùng nằm ở `%LOCALAPPDATA%\Deskway` (phiên tab `session.json`, cài đặt `settings.json`, danh sách lọc `adblock\`, dữ liệu Chromium `User Data\`). Đặt biến `DESKWAY_PROFILE` để dùng thư mục khác. Biến `DESKWAY_CHROMIUM_FLAGS` thêm cờ Chromium tuỳ ý.

## Cảnh báo trang lừa đảo và file nguy hiểm

`src/safety.rs` (danh sách, so khớp, phân loại file), `src/guard.rs` (nối với CEF), `ui/blocked.html`, `ui/safety.js`.

- So khớp trên máy. Deskway chỉ tải danh sách về, không gửi địa chỉ đang xem cho ai.
- Danh sách quốc tế: [HaGeZi Threat Intelligence Feeds, bản medium](https://github.com/hagezi/dns-blocklists) (GPL-3.0), tải mỗi ngày từ nơi phát hành, không đóng gói trong Deskway.
- Trang giả ở Việt Nam: `assets/vn-scam.txt`, lấy từ [PhishFinder](https://github.com/DevVoid-echoi/PhishFinder) (MIT, giấy phép ở đầu file), làm mới mỗi ngày.
- Địa chỉ nhái ngân hàng, bưu chính, cơ quan nhà nước: luật trong `lookalike()`. Đổi luật thì chạy lại `real_safety` để đếm cảnh báo nhầm.
- Danh sách thiếu, hỏng hay quá cũ: vẫn duyệt web, Cài đặt › An toàn hiện lần cập nhật cuối và lỗi.
- Xem thử trang cảnh báo: mở `canh-bao-thu.deskway.test`.
- Thử trên Windows: `ci/win-safety.ps1`, chỉ dùng trang giả lập `*.localhost`.
- Chưa phủ: cửa sổ kiểu Chrome dùng cho Cửa hàng Chrome và tiện ích.

## Nhân Chromium và video MP4

CEF chính thức không có bộ giải mã H.264 và AAC (lý do bản quyền), nên video MP4 (Facebook, TikTok) không phát. Từ bản 0.2.10x, Deskway dùng bản CEF dựng sẵn có các bộ giải mã này của [vetra-browser/cef-builds](https://github.com/vetra-browser/cef-builds), cùng phiên bản CEF 158.0.7 (Chromium 158.0.8127.108), bản Windows x64 "minimal":

- Ghim đúng một file: tag `158.0.7+g8900448+chromium-158.0.8127.108-r2`, SHA-256 `5c3465bce753e882a1aa8f79066d2b85043c5c488b189e6f0f4ae119f077c3d8`. Mỗi lần dựng, CI kiểm SHA-256 và chứng nhận nguồn gốc (`gh attestation verify`, commit dựng `787db3476705596fd5750305feab36b98f9d546b`, workflow `build-platform.yml` trên máy GitHub). Không bao giờ lấy bản "mới nhất".
- Khác CEF chính thức: cờ dựng `proprietary_codecs=true` (còn lại trùng mặc định của CEF) và một bản vá 8 file trong `media/` của Chromium. H.264 (và HEVC nếu máy có) giải bằng bộ giải mã phần cứng của Windows qua card đồ hoạ; AAC giải bằng Media Foundation của Windows. Không có bộ giải mã H.264/AAC phần mềm: máy không có giải mã H.264 phần cứng sẽ không phát được video MP4; Web Audio không giải được AAC.
- Giấy phép: Chromium và CEF theo giấy phép BSD; FFmpeg đi kèm dựng kiểu "Chromium" (LGPL 2.1, không có bộ giải mã có bằng sáng chế); bộ giải mã H.264/AAC là của Windows. Danh sách đầy đủ trong `licenses/CREDITS-Chromium.html` của gói cài và `THIRD-PARTY.md`.
- Chọn nhân ở `ci/engine.txt`: `vetra` hoặc `official`. Đổi về `official` rồi phát hành là máy người dùng tự cập nhật về nhân chính thức; hai nhân cùng phiên bản nên hồ sơ (tab, cookie, đăng nhập) dùng chung, đã thử đổi qua lại hai chiều.
- Dự phòng nếu nguồn này ngừng cập nhật: tự dựng theo đúng công thức công khai của họ trên máy GitHub miễn phí.

## Đã kiểm tra và chưa kiểm tra

Mỗi lần đẩy lên `main`, trước khi đăng bản thử:
- Kiểm thử Rust (mô hình tab, đọc dữ liệu trình duyệt khác, chặn quảng cáo, lưu file an toàn, cập nhật).
- Bộ cập nhật trên Linux và Windows, cắt ngang ở từng bước.
- Trên Windows thật: sandbox của từng tiến trình, tự cập nhật từ 0.2.115, cài đè và gỡ, phím tắt và chuột thật, đóng mở lại 12 lần, MP4, RAM.
- Trên Linux: trang thật, đăng nhập và tự điền, tiện ích, so RAM với Chrome và Zen.

Chưa kiểm tra được trên máy của GitHub (không có card đồ hoạ, không có tài khoản): video H.264 thật, đăng nhập Google, YouTube thật, passkey, in ra máy in.

## Thiết kế giao diện

Hai theme: **Frost** là giao diện gốc trong `ui/sidebar.css`, `ui/settings.css`, `ui/newtab.html`; **Calm Workspace** là các file `ui/calm*.css` chồng lên, chỉ được nạp khi đang chọn. Tên và cách áp theme ở `ui/look.js`. Phần vẽ bằng Rust (bán kính góc trang, viền trang đang tập trung khi chia màn hình, nhãn vùng thả) theo trường `look` trong cài đặt.

Giao diện làm lại theo skill [unslop](https://github.com/heydamir/unslop) của Damir Sokolovsky (giấy phép CC BY 4.0, chép trong `.claude/skills/unslop`): bỏ nền chuyển màu tím, emoji làm biểu tượng, chữ in hoa giãn cách, ánh sáng phát quang; giữ vỏ màu xám than chì và màu mực như Deskmark, màu chỉ dùng cho chấm của đảo tab và trạng thái. Dấu riêng của Deskway là vạch thẻ phân trang 2 px ở mép trái tab đang mở. Phông Inter, Space Grotesk và JetBrains Mono (SIL OFL 1.1) đi kèm trong `ui/fonts`, chỉ phần Latin và tiếng Việt (khoảng 135 KB).

## Giấy phép

Mã của Deskway theo giấy phép MIT (`LICENSE`). Phần mềm và dữ liệu của bên thứ ba: `THIRD-PARTY.md`.
