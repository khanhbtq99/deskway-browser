# Việc chung

Danh sách việc. Mỗi việc ghi: ai làm (Claude, Codex, trống), nhánh, file được sửa, và thế nào là xong.
Mọi PR vào `fix-update`. Bản phát hành được dựng theo đợt, sau khi cả đợt qua các bài thử trên Windows.
PR chỉ chạy phần nhanh (thử Rust, dựng bản, Linux); dấu xanh trên PR chưa có nghĩa là đã qua bài thử Windows. Bài thử Windows đầy đủ chạy khi Claude gộp.

Chia việc: Codex làm tính năng mới và việc viết mã, kiểm thử không cần Windows. Claude giữ việc cần chạy trên Windows,
nhân Chromium, lỗi sập, ghép, xem PR và phát hành. Hai bên không sửa cùng file cùng lúc; file nằm ở việc của người khác thì hỏi trước.

## Bàn giao 30/12: Codex làm chính

- Claude dừng sửa mã; Codex tiếp nhận dự án đến khi chủ repo báo lại. Các mục giữ file và hàng đợi bên dưới là lịch sử, không còn chia người giữ trong đợt này.
- Bản ổn định vẫn là 0.2.220. Đợt chưa đăng đã gộp PR 21–25; nhánh `codex/tiep-nhan` tách đúng từ `shots` tại `469a8a1`, không lấy từ `main` hay `fix-update`.
- **Việc 1 (đã kiểm chứng Windows):** `fffa8f6` từng đạt 33/34 nhóm Windows. Lượt [52648166878](https://github.com/khanhbtq99/deskway-browser/actions/runs/52648166878) tại `469a8a1` cho dot6 62 đạt/1 sai: lần đầu gõ ở cửa sổ 2. Log giữ cùng ID tài liệu, nhưng IPC nhảy 1 → 0 → 1 đúng nhịp hỏi tiện ích 15 giây. Mọi IPC từ thanh bên cũ trước đây gọi `focus_window`, làm `show_active` xin focus cho trang. Không phải tải lại sidebar.
- Commit sửa `6d75687`: xử lý IPC thụ động ở cửa sổ nguồn mà không đổi cửa sổ đang dùng; phản hồi gợi ý local/mạng về đúng thanh bên, trạng thái bố cục/popup theo từng cửa sổ. Bài dot6 ép `askExts()` của cửa sổ khác xen giữa chữ gõ thật và kiểm tra đủ `chu`, gợi ý, HWND/ID cửa sổ và ID tài liệu. Không thêm khoảng ngủ để che lỗi. RAM chỉ thêm vài trường trạng thái mỗi cửa sổ, không thêm tiến trình hay bộ hẹn giờ.
- Đã chạy `cargo test --release --features dox --locked`: 177 + 18 bài qua, gồm kiểm thử phân loại IPC thụ động; `python3 tools/check-i18n.py`: 0 lỗi; `git diff --check`: qua; `cargo build --release --features dox --locked`: không có lỗi Rust `error[E...]`, chỉ thiếu ký hiệu CEF khi link như AGENTS.md. Kết quả Windows tại `c81d47c`:
- [Build #237](https://github.com/khanhbtq99/deskway-browser/actions/runs/52675474987) (dot6, soft=true): log 74 đạt, 0 sai, đúng HWND, giữ cả chữ và gợi ý khi cửa sổ kia hỏi tiện ích.
- [Build #238](https://github.com/khanhbtq99/deskway-browser/actions/runs/52682902703) (groups trống, soft=false): 19/19 job chạy đạt. Do nhánh khác `shots`, kế hoạch mặc định chỉ chọn 13 nhóm Windows; chạy thêm danh sách đủ nhóm.
- [Build #239](https://github.com/khanhbtq99/deskway-browser/actions/runs/52690704625) (28 nhóm Windows, soft=false): 33/34 job chạy đạt (27/28 nhóm Windows và 6/6 job nền; publish bỏ qua). Dot6 lại 74/74; riêng `bar` sai hai bước do `expired.badssl.com` trả trang lỗi kết nối thay vì trang chứng chỉ. Không lấy dấu xanh chung làm bằng chứng từng job.
- RAM #239 (Windows, nhóm ram): hồ sơ mới 681–684 MB khi mở đủ 6 tab, 252–260 MB sau ẩn 5; hồ sơ đã dùng 738–791 MB, còn 235–254 MB, mở lại 17–19 ms, giữ trạng thái. Linux PSS + zram: 1199 → 868 MB tab lạnh đầy đủ; máy yếu 1095 → 758 MB; dịch trang Windows 224 → 443 → 196 MB.
- Sửa riêng bài thử `bar` để dùng HTTPS loopback với chứng chỉ thật đã hết hạn, tạo và dọn trong thư mục tạm; không đổi trust store hoặc mã app, giữ đúng hai bước kiểm tra cảnh báo và màu. Đã kiểm chứng fixture trên Linux và Windows.
- [Build #240](https://github.com/khanhbtq99/deskway-browser/actions/runs/52699078730) tại `e601f26`: 34/34 job đạt, 28/28 nhóm Windows + 6/6 job nền, publish bỏ qua, soft=false. Dot6 74/74; bar 0 sai. RAM Windows 6 tab: hồ sơ mới 690–692 MB, sau ẩn 5 tab còn 247–254 MB; hồ sơ đã dùng 750–779 MB, còn 227–240 MB, giữ trạng thái, mở lại 16–27 ms. Linux lạnh đầy đủ 1137 → 786 MB (gồm zram). Dịch Windows 228 → 478 → 200 MB.
- Chủ repo duyệt riêng bản thử `e601f26`; main đã fast-forward đúng commit, [Build #241](https://github.com/khanhbtq99/deskway-browser/actions/runs/52707276317) đạt và phát hành 0.2.241, manifest kênh Thử xác minh đúng 0.2.241. Kênh ổn định vẫn 0.2.220.
- **Việc 2 (đang sửa, chưa xác nhận):** đã nhận trace từ 0.2.241. Trong 50,1 giây có 1773 WM_SIZE, 886 lần Deskway đặt lại mép trên của trang từ 8 sang 44 DIP; 73/73 DM_POINTERHITTEST kèm đặt lại khung trong 50 ms. CEF BoxLayout và place_panes của Deskway giành kích thước khi thanh địa chỉ nằm trên trang; Chromium DirectManipulation dừng vùng cuộn mỗi khi kích thước đổi. Chủ repo đã tự chuyển thanh địa chỉ sang Trong thanh bên và báo hết hiện tượng, xác nhận đường tái hiện. Không cần tắt cờ DirectManipulation.
- Commit sửa `97d658e`: dùng lề động trên Panel (đồng bộ mép trên, bên trái/phải và bảng ghim); BoxLayout là bên duy nhất đặt bounds khi chỉ hiện một trang. Không dựng lại LayoutManager, không thêm tiến trình/hẹn giờ. Bài thử trace220 bổ sung trang cuộn cục bộ, bánh xe thật, sáu lượt xếp lại không đổi kích thước và kiểm tra HWND trang không có WM_SIZE/lệch lề. Chế độ chia hàng/lưới vẫn dùng xếp tay, cần soát riêng; chưa xác nhận trackpad vật lý cho bản sửa. Kiểm tra i18n: 0 lỗi; git diff --check qua; đang chạy kiểm thử Rust và sẽ chạy Build Windows.
- Chỉ kết luận khi chủ repo thử bản đã sửa với thanh địa chỉ Trên trang; chưa phát hành phiên bản tiếp theo nếu không duyệt đúng commit.
- [Build #242](https://github.com/khanhbtq99/deskway-browser/actions/runs/52718629854) tại `d4c0042`: 34/34 job chạy đạt (28/28 nhóm Windows + 6/6 job nền, publish bỏ qua). Rust 178 + 18 bài; i18n 0 lỗi. Trace220 cuộn 2000px, 20 dòng bánh xe thật, sáu lần xếp lại vẫn đúng khung, 0 WM_SIZE và 0 lần đặt trang bằng tay. RAM Windows: hồ sơ mới 683 MB (6 tab), sau ẩn 5 tab 238–253 MB; hồ sơ đã dùng 706–779 MB, còn 232–243 MB; mở lại 14–17 ms và giữ trạng thái. Chưa phát hành, vẫn cần chủ repo thử trackpad vật lý sau khi có bản thử.
- **Trải nghiệm tab ngủ:** chủ repo báo ảnh trang nhòe khi đánh thức tab. Nguyên nhân: `shrink_thumb` thu ảnh còn 480 px để xem trước, nhưng `wake_cover_update` phóng ra cả khung trang, có thể che nội dung thật đến 3 giây và giữ nút nhận cú bấm. Build #242 ghi 8 lần phủ/gỡ trong nhóm wake.
- Commit `500e621`: bỏ lớp phủ và nút của nó, hiện BrowserView thật ngay; vòng quay tab đang tải sẵn có vẫn hoạt động. Giữ nguyên ảnh nhỏ cho mặt bàn/tab ghim, phục hồi vị trí cuộn, rã đông/đóng tiến trình và giới hạn RAM. Bỏ giải mã JPEG khi đánh thức, không thêm RAM hoặc hẹn giờ. Có thể thấy nền trang trong lúc website chưa vẽ; không đánh tráo bằng ảnh mờ.
- Thêm bài thử màn hình thật vào `ci/win-wake.ps1`: xác nhận ảnh thu nhỏ đỏ đã tồn tại, cho tab ngủ, đổi trang thành xanh với DOM dựng chậm rồi mở lại; không được thấy điểm đỏ của ảnh cũ, phải thấy trang mới xanh. `git diff --check` qua, `python3 tools/check-i18n.py` 0 lỗi. Đang chạy Rust/Build, bài mới chưa xác nhận trên Windows. Gom cùng đợt trackpad và chỉ phát hành khi chủ repo duyệt đúng commit cuối.
- [Build #243](https://github.com/khanhbtq99/deskway-browser/actions/runs/52726964966) tại `d0cbafc`: 34/34 job đạt, 28 Windows + 6 nền; publish bỏ qua. Wake: 0 ảnh phủ/0 mẫu đỏ, 64 mẫu xanh; vị trí cuộn 2500→2482 px, thời gian hình ổn định trung vị 2029 ms, nền trắng có thể xuất hiện khi tải. Trace220: 20 wheel, 2000 px, 0 WM_SIZE; tabclick 18/18, dot6 74/74; 196 bài Rust, i18n 0. RAM 6 tab hồ sơ mới 662–671 MB → 248–260 MB sau ẩn 5; hồ sơ đã dùng 720–777 → 227–244 MB; rã đông 10–18 ms, giữ trạng thái.
- Chủ repo duyệt đúng `d0cbafc` lúc 18:07; main fast-forward, [Build #244](https://github.com/khanhbtq99/deskway-browser/actions/runs/52737259071) 18/18 job đạt; 0.2.244 phát hành thử, manifest beta và chữ ký trùng bản version. Bản ổn định vẫn 0.2.220. Lúc 20:32 chủ repo xác nhận bản thử đã dùng được, chốt hai lỗi trackpad và ảnh nhòe (trường hợp một trang/đánh thức tab).
- **Đợt UX mới theo chủ repo (20:37):** xử lý thẻ hỏi tải xuống/lưu mật khẩu, trợ năng phím, mẹo lần đầu và kiểm tra riêng cuộn khi chia. Không đụng kho mật khẩu, mã cập nhật, workflow, khóa ký, hồ sơ thật; chưa duyệt phát hành đợt này.
- `c23d948`: thẻ đăng nhập/điền/tạo mật khẩu có mã theo browser/tab, mỗi loại giới hạn 16 yêu cầu, dedupe nội dung trùng, kiểm tra mã và tab trước mặt đúng cửa sổ, dọn khi browser đóng/ngủ; biểu mẫu cũ bỏ thẻ điền/tạo khi chuyển trang. Phần lưu mật khẩu giữ nguyên, không sửa vault. Thẻ file nguy hiểm lọc theo tab/cửa sổ gốc trước khi lấy ba thẻ; khi tab gốc đóng giữ thẻ ở cửa sổ nguồn (hoặc chính), danh sách tải xuống vẫn dùng chung. Không thay điều kiện cảnh báo hay giữ/bỏ file. Thêm kiểm thử stale-ID/khác tab, hai tab lưu thử, và thẻ file thật trên trang cục bộ. Chưa chạy Windows.
- `98faba0`: sửa trợ năng thanh bên (Tab, Enter/Space, Shift+F10, Esc, nhãn nút và focus rõ, phục hồi focus khi vẽ lại); Chromium 8/8 (hai theme, sáng/tối, Việt/Anh), 49 điều khiển qua Tab, kéo thả 2/2, giữ phím qua vẽ lại; không thêm thư viện/tiến trình/polling. Chưa thử native CEF/Windows.
- Mẹo một lần: inline ở thanh bên hoặc mặt bàn, không phủ trang, nhãn Việt/Anh, cờ 3 bit trong cài đặt, chỉ ghi khi sidebar hiện tại nhận IPC hợp lệ, không ghi riêng tư/không lấy focus. Chromium 8/8: chia/xem nhanh/mặt bàn, bỏ mẹo, cập nhật lại, không lặp, không lưu riêng tư; không thêm hẹn giờ hoặc tiến trình.
- `aac994c`: bài trace220 thêm 2 hàng, lưới 3/4 và 4 hàng, hai nơi đặt thanh địa chỉ, từng tab cuộn riêng, sáu lần relayout và 0 WM_SIZE. PowerShell parse và helper test giả đạt. Mã chia hàng/lưới hiện vẫn phối hợp CEF BoxLayout ngang và đặt tay, có khả năng tranh kích thước; bài mới có thể phát hiện lỗi thật. Không nới bài để xanh; chạy chẩn đoán trước, sửa riêng nếu đỏ. Chưa kết luận cuộn khi chia trên Windows/trackpad vật lý.
- [Build #245](https://github.com/khanhbtq99/deskway-browser/actions/runs/52764087295) tại `2951447` (chẩn đoán soft=true): Rust 198/198 (180 lõi +18 updater), dot6 74/74, tabclick 18/18, tiếng Anh 0 sai. Nhóm trace220 báo 25 sai thực tế: 2 hàng có 84 WM_SIZE/mỗi HWND, 4 lưới 60 mỗi ô, 3 lưới 60 mỗi ô, 4 hàng 76 mỗi ô dù khung cuối vẫn đúng và bánh xe vẫn cuộn. CEF BoxLayout ngang và place_panes đặt lại khung chia giành nhau, đúng cùng nguyên nhân lỗi trackpad. RAM hồ sơ mới 683–685 MB (6 tab) → 253–255 MB sau ẩn 5; đã dùng 747–781 → 238–252 MB, rã đông 15–23ms giữ trạng thái. Safety: 4 phép sai sau bước bấm Bỏ file ở tab nguồn; bốn bước đầu xác nhận thẻ đúng tab/không hiện tab khác/cú bấm cũ bị từ chối/về tab nguồn vẫn thấy đều đạt. UI hoàn tất 1 phép sai duy nhất: 28c4 (bấm Không ở thẻ tab mới); 28c, 28c2, 28c3 và 28c5 đạt. Cùng lỗi tìm nút trong document cha. Chưa lấy dấu xanh soft làm đạt Windows.
- Sửa bài thử thẻ hỏi: phát hiện #cards được chuyển sang document popup native (dw-perm), test dùng document.querySelector của cửa sổ cha không tìm thấy nút nên không bấm, làm file chờ còn lại và ảnh hưởng ba kiểm tra sau. Dùng hàm $ tìm cả popup, kiểm tra có nút thật rồi click và xác nhận thẻ biến mất; không bỏ bất kỳ assertion hoặc nới thời gian. Test login cũng dùng đúng nút và kiểm tra kết quả. Gắn mẹo vào #pinned của sidebar thật, tránh mẹo vô tình nằm trong popup #cards. Chưa chạy lại trên Windows.
- Sửa gốc bố cục: sửa gốc chia màn hình: hai Panel dọc cố định mỗi cửa sổ, BoxLayout ngang ngoài; trang đơn/cột nằm trực tiếp, hàng trong Panel trái, lưới 3/4 dùng hai Panel. CEF lấy preferred size từ bounds nếu delegate trả trống, nên BrowserView/Panel có preferred 1px rồi chia flex; tỉ lệ cặp trang giữ giới hạn MIN_PANE. Chỉ đổi cha và flex khi cần ở ngoài callback; regrid chỉ cập nhật lớp nổi theo kích thước thật, bỏ đặt BrowserView thủ công và bỏ hẹn 20/150ms; đổi cửa sổ mang theo trạng thái riêng, ngủ/tách/đóng dọn đúng parent. Không tạo tiến trình, không thêm timer chạy mãi; hai Panel nhẹ/cửa sổ. Không phục hồi focus từ layout cửa sổ nền. Hai bài Rust mới về thứ tự 3/4 ô và chia flex/giới hạn; 200/200 Rust qua tại patch của luồng sửa. Cần kiểm chứng Windows trên đúng commit ghép bằng nguyên bài trace220 (không sửa điều kiện đạt), UI/safety, dot6, tabclick, reopen, r2ui, RAM trước khi xin duyệt phát hành.
- [Build thử #246](https://github.com/khanhbtq99/deskway-browser/actions/runs/52773703851) tại `ec70e12` (soft=true): trace220 0 SAI; ở tất cả cách chia 2/3/4 ô, hai chỗ thanh địa chỉ, mỗi trang cuộn riêng đúng và không có WM_SIZE hay đặt BrowserView bằng tay. Rust 200/200, dot6 74/74 (dịch 233→730→209 MB), tabclick 18/18, reopen 12/12, r2merge 0 sai, tiếng Anh 0 sai. RAM 6 tab hồ sơ mới 673–685→251–259 MB khi ẩn 5; hồ sơ đã dùng 749–780→238–240 MB, rã đông 17–26 ms giữ trạng thái. R2ui 59 đạt, 2 sai: kéo vách chia ngang ở cả hai theme không đổi kích thước (662→662). CEF SetFlexForView chỉ ghi thuộc tính flex; Chromium LayoutManagerBase không huỷ cache proposed layout ở thuộc tính này. Sau khi thật sự đổi flex, huỷ cache Panel sở hữu layout đúng một lần, ở ngoài callback. Trace giữ nguyên bài thử cũ. Safety 4 sai dây chuyền do bấm nút bỏ file trong bài thử: selector số `[data-id=151]` không hợp lệ CSS (thiếu ngoặc kép), khiến JS chưa bấm được. UI 28c, 28c2–5 đều đạt, duy nhất 28c6 sai ở cú bấm Không của tab đầu sau khi quay lại. R2ui bấm chuột thật các nút quyền trong cùng popup đạt; đổi bài UI/safety sang chuột Windows thật vào giữa nút có mã đã trích đúng, kiểm tra hit-test, sự kiện trusted và thẻ biến mất; ghi rõ vị trí và kết quả, không ghi mật khẩu. Rust 200/200, i18n 0 và cú pháp 5 tệp PowerShell đều qua trên patch kết hợp. Chưa chạy lại Windows sau hai sửa này; không nới điều kiện đạt.
- 31/12: mã sửa cuối `ae1f3a4b16ca8b5fa563873f6deada1ae346fb90` (tree `264b6622aebdc90dc13e72f20630aa3db878a1ed`) đã ở `codex/tiep-nhan`. [Build #247](https://github.com/khanhbtq99/deskway-browser/actions/runs/52801038878), soft=true: kiểm tra log thực tế, cả 4 nhóm Windows và 6 nhóm nền đạt; R2ui 61/61 (kéo vách 150px: trang 662→812 ở cả hai theme, đúp cân 662), trace220 0 sai (0 WM_SIZE và 0 lần đặt bounds thủ công khi cuộn/xếp lại, chia 2/3/4 ô với hai vị trí thanh địa chỉ), safety 0 sai, UI 0 sai (28c đến 28c6 đạt, chuột thật trusted true vào đúng nút), Rust 200/200. Job publish bỏ qua.
- [Build #248](https://github.com/khanhbtq99/deskway-browser/actions/runs/52851323203) chạy lại đúng commit `ae1f3a4` với danh sách đủ 28 nhóm Windows, quick=false, soft=false: **34/34 job chạy đạt**, gồm 28/28 Windows và 6/6 nền; publish bỏ qua. R2ui 61/61, trace220 0 sai, safety 0 sai, UI 0 sai (thẻ hỏi bấm chuột thật đúng tab), dot6 74/74, tabclick 18/18, reopen 12/12, switch 48/48, tiếng Anh 0 sai; Rust 182 + 18 = 200 bài.
- RAM Windows #248 nhóm ram: hồ sơ mới 668–680 MB khi mở 6 tab → 247–250 MB sau ẩn 5; lần khởi tạo hồ sơ dùng 676 → 252 MB; hồ sơ đã dùng 757–768 → 232–242 MB. Rã đông 17–21 ms, 7/7 giữ trạng thái. Dịch trang 225 → 470 → 197 MB (dot6), cửa sổ thứ hai tăng 18 MB trong UI. So với #246, RAM sau ẩn tab tương đương hoặc thấp hơn. Linux lạnh đầy đủ 1103 → 768 MB (gồm zram); máy yếu 1091 → 761 MB.
- Bản thử đang công khai vẫn 0.2.244; ổn định vẫn 0.2.220. Đợt UX mới đã qua CI Windows nghiêm ngặt nhưng chưa được phép phát hành. Xin chủ repo duyệt đúng `ae1f3a4`; sau khi có bản thử cần thử trực tiếp trackpad khi chia 2–4 trang. Commit nhật ký này chỉ sửa tài liệu, không thay mã đã thử.
- 31/12 lúc 06:30 chủ repo đã duyệt phát hành **bản thử đúng `ae1f3a4`**; main fast-forward từ `d0cbafc` tới đúng commit đã kiểm thử. [Build #249](https://github.com/khanhbtq99/deskway-browser/actions/runs/52862568840) đạt 18/18 job (17 kiểm thử/dựng + publish), UI 0 sai, hai cú bấm thẻ chuột thật trusted; reopen 12/12 và tabclick 18/18. Không đưa commit nhật ký `3d12d4e` lên main.
- 31/12 lúc 07:32 xác minh [0.2.249](https://github.com/khanhbtq99/deskway-releases/releases/tag/v0.2.249) đã công khai ở cả repo nguồn và repo phát hành, đều là prerelease; tag nguồn trỏ đúng `ae1f3a4`; đủ setup, zip, manifest và chữ ký ở repo phát hành. Manifest kênh Thử version 0.2.249, base_url bản v0.2.249; manifest và chữ ký kênh Thử trùng từng byte với asset theo phiên bản. Kênh ổn định vẫn 0.2.220. Đã báo chủ repo tải bản thử trong app và thử trackpad thật trên từng ô ở chế độ chia 2–4 trang; chưa kết luận trackpad vật lý khi chia cho đến khi chủ repo xác nhận.
- Không phát hành/đẩy main hoặc duyệt bản ổn định khi chưa được đồng ý cho đúng bản, không đụng workflow/khóa ký/kho mật khẩu, không xoá nhánh cũ.


## Đợt 31/12: cách ly hồ sơ và ô địa chỉ

- Bắt đầu từ `codex/tiep-nhan` tại `18670ff` (mã app 0.2.249). Đã gộp bốn phần sửa được chủ repo duyệt, không phát hành.
- Glance giữ RequestContext thật của browser nguồn, kể cả tab ghim dùng chung, hai cửa sổ, chia màn hình và riêng tư. Trang nội bộ dùng hồ sơ logic; chờ CEF báo sẵn sàng, không rơi về hồ sơ mặc định. Chặn chuyển khung xem sang hồ sơ khác, kiểm tra nguồn và mã lượt thao tác native. Thêm các ca KIỂM-21d–g với cookie loopback.
- Xoá cookie trang: kiểm tra tab, cửa sổ, origin, hồ sơ và context đang sống; dùng CookieManager của đúng browser, báo kết quả sau callback (giữ ngữ nghĩa CEF xoá host-cookie cũ). Xoá toàn bộ cookie/cache/dữ liệu trang: ghi dấu chờ riêng cho từng mục, dọn các đường dẫn cố định ở Default và Space-* trước CEF khởi động sau; không xoá mật khẩu, lịch sử, dấu trang ngoài mục đã chọn. Không đi theo symlink/junction; nếu lỗi giữ dấu chờ. Khoá hồ sơ ngăn lần mở thứ hai xoá file đang dùng. Thêm 4 bài Rust về phạm vi, lỗi, link và khoá; KIỂM-29 với hồ sơ CI tạm, gồm hồ sơ chưa mở.
- Thẻ xin quyền: ràng buộc mã yêu cầu, browser, cửa sổ, tab, origin, frame media và context thật; chỉ nhận trả lời từ thanh bên/cửa sổ nguồn còn hiển thị, huỷ thẻ khi điều hướng hoặc browser mất; riêng tư không lấy/ghi quyền ứng dụng đã nhớ trên đĩa. Giới hạn 32 yêu cầu chờ. Thêm ca R2 UI lệnh đến muộn qua tab/cửa sổ, reload, chia, riêng tư và chuột thật camera/micro dùng thiết bị mô phỏng, không tự cấp quyền.
- Ctrl+T: bỏ vòng viền chữ nhật bên trong ô nhập, giữ một vòng focus bo cả thanh. Thêm tám ca dot6 hai theme, sáng/tối và hai vị trí thanh địa chỉ. Không thêm renderer, hẹn giờ thường trực hay thư viện; chỉ thêm metadata nhỏ theo Glance/thẻ quyền và một handle khoá hồ sơ.
- Đã qua `cargo check --locked --features dox`, `node --check` trên JS đã sửa, i18n 0 lỗi, `git diff --check`, parser PowerShell 0 lỗi trên ba bài thử đã sửa. Bốn test xoá dữ liệu độc lập qua; đang chạy Rust release và chuẩn bị Build đầy đủ 28 nhóm Windows + 6 nhóm nền trên bản tích hợp. Chưa thử Windows/đo RAM đợt này; chưa được duyệt phát hành. Trackpad vật lý khi chia màn hình vẫn chờ chủ repo xác nhận.


- [Build #250](https://github.com/khanhbtq99/deskway-browser/actions/runs/52890193884) trên `28dfef6`: đến 10:46 có 32/34 nhóm đạt, UI còn chạy; dot6 73 đạt, 9 sai. R2 UI 103/103, gồm thẻ quyền khác tab/cửa sổ, riêng tư và camera/micro thiết bị mô phỏng, 0 sai. RAM Windows 6 tab lạnh: hồ sơ mới 681–684 → 255 MB, hồ sơ đã dùng 757–785 → 237–245 MB, rã trong 13–22 ms giữ trạng thái; Linux 1090 → 755 MB gồm zram; dịch Windows 230 → 497 MB lúc dịch.
- Dot6 sai vì CEF nhận phím tắt native nhưng không nhất thiết đặt `:focus-visible`, và sau đổi vị trí thanh địa chỉ có lúc input DOM active nhưng document.hasFocus=false. Sửa một ring theo trạng thái nhập thật, chuyển focus của cả View và BrowserHost ở cửa sổ nguồn; callback popup cũ chỉ chữa nếu đúng popup vẫn giành focus ngoài ý muốn. Bài thử Ctrl+T đủ 8 tổ hợp và 8 ca gõ ngay, giữ nguyên các ca Ctrl+L hai cửa sổ. Không thêm thời gian chờ để che lỗi.
- 10:35 chủ repo báo vuốt trackpad hai ngón ngang không lùi trang. CEF `8900448` Alloy không override CanOverscrollContent; Chromium `158.0.8127.108` mặc định trả false ở WebContentsDelegate. Cờ overscroll đơn thuần không đủ. Thêm đường xử lý riêng cho trang HTTP(S) trong renderer: listener wheel thụ động, chỉ chuỗi pixel trusted nhiều nhịp nhỏ ngang, không can thiệp cuộn dọc, zoom, thao tác giả, carousel/bảng cuộn ngang, vùng điều khiển và overscroll-behavior. Mỗi cử chỉ tối đa một lệnh, xác thực browser/tab/cửa sổ và URL thật, không đóng tab khi hết lịch sử, có công tắc trong Cài đặt (bật sẵn). Không thêm mô hình/renderer/timer thường trực; chỉ một timer ngắn nếu có cử chỉ ngang.
- `node ci/test-history-swipe.js`: 28/28 ca; thêm ca Rust phân tích IPC và ca trace220 trên trang loopback dùng API wheel pixel chính xác của CEF, không dùng hồ sơ thật, không mở cổng debug. Bản gộp mới đã qua cargo check, i18n 0 lỗi, cú pháp JS và parser PowerShell; đang chạy cargo test release. Chưa chạy Windows bản mới; không coi phần wheel mô phỏng là kiểm tra trackpad vật lý. Cần chủ repo thử vuốt lùi/tiến trên bản thử sau khi được duyệt, cả trang chia và trang đơn. Không phát hành cho đến khi Build đủ nhóm đạt và chủ repo duyệt đúng commit.

- 11:24, [Build #251](https://github.com/khanhbtq99/deskway-browser/actions/runs/52896535242) trên `f7dea2c`: 31/34 job đã đạt; UI/crash còn chạy, dot6 74 đạt/16 sai. TRACE220 **0 sai** (28 ca logic wheel + 10 bước Windows với wheel pixel thật qua CEF, gồm lùi/tiến, không lùi khi cuộn dọc, cuộn ngang trong carousel, overscroll contain, sự kiện giả và tắt công tắc); R2UI đúng 103, sai 0. Trackpad vật lý vẫn cần chủ repo thử. RAM Windows 6 tab hồ sơ mới 674–676 → 243–251 MB (một lượt 595 → 162 MB); đã dùng 785–800 → 253–258 MB (có lượt 567–583 → 159–161 MB), rã 13–22 ms giữ nguyên trạng thái. Dịch trang 225 → 487 → 195 MB. Chưa đạt điều kiện phát hành.
- #250 UI bị hủy gần 40 phút: KIỂM-21d/e/g và 29 báo sai trên hồ sơ bền vì tiện ích CI thêm đúng `[dw-ext] ` vào tiêu đề; cùng ca riêng tư (không có tiện ích) qua. Chỉnh fixture chỉ bỏ đúng một tiền tố đó (so sánh giá trị cookie vẫn chính xác, phân biệt hoa thường, không nới bài thử); ghi tiêu đề thấy thực khi sai. Parser PowerShell và 4 ca tiền tố qua. Không thay mã cookie/Glance.
- #251: ô nhập hiển thị đúng một ring (2px bo cả thanh, không outline riêng), nhưng 7 lần đổi vị trí/thay theme làm document.hasFocus=false và mất chữ, cho tới khi chuyển HWND sang cửa sổ khác rồi trở lại. Đọc mã CEF: BrowserHost.set_focus và BrowserView.request_focus cùng gọi WebView::RequestFocus, gọi lại trên cùng View không tạo native OnFocus. Cách sửa đang kiểm chứng: giữ ô nhập thật trong document sidebar, chỉ dời chrome hiển thị URL tĩnh; dw-top overlay không được activate bàn phím, giữ hành động chuột. Khi IPC mở lệnh báo document chưa focus, chuyển native focus qua trang thật đang hiện cùng cửa sổ rồi trả sidebar trong cùng lượt UI; guard HWND foreground, không gõ lại ký tự, không thêm chờ; bỏ timer 80ms cũ. Thêm 8 ca kiểm tra ownerDocument, giữ nguyên kiểm tra ring, gõ Ctrl+T/Ctrl+L và nút Back trên thanh trên. Chưa có Windows cho bản sửa này. Cargo check dox, cargo test dox release 205/205, JS, i18n (0 lỗi), PowerShell parser (2 file) và 28 ca swipe đều qua. Chạy Build đủ 34 job sau khi #251 kết thúc (workflow tự hủy lượt cũ nếu chạy khi lượt cũ còn hoạt động); chưa phát hành.

- 12:12, #251 kết thúc 32/34 nhóm đạt (dot6 và UI không đạt, publish bỏ qua). UI có 19 phép sai chỉ ở nhóm fixture `[dw-ext] ` KIỂM-21d/e/g và KIỂM-29; KIỂM-23 bấm và gõ thật đạt. Mã sửa focus và fixture chính xác tích hợp tại `b80ff3f77c7e25b938a880db7cafe6467d070db7` (tree `a9b7da659029828ea5d6f7eca415a2df927b8353`), local 205/205 Rust (187+18), JS/i18n/PowerShell 0 lỗi, 28/28 swipe và 4/4 fixture tiền tố.
- [Build #252](https://github.com/khanhbtq99/deskway-browser/actions/runs/52907006971) chạy đúng `b80ff3f`, đủ 28 nhóm Windows + 6 nhóm nền, quick=false, soft=false. Lượt 1 33/34 nhóm đạt, riêng BAR thất bại trước khi truy cập trình duyệt vì máy chủ TLS loopback chưa sẵn sàng trong hạn 15s (không có stderr); hai file fixture không đổi từ #251. Lượt 2 chỉ chạy lại job BAR trên chính run/commit, không đổi fixture/mã/thời gian chờ/assertion; job 163818501485 xác nhận chứng chỉ hết hạn thật, trang cảnh báo Lỗi bảo mật và màu Deskway đều đạt, THANH tổng 0 sai. API attempt 2: **34/34 job đạt** (28 Windows + 6 nền), publish bỏ qua. Không lấy kết luận chung thay cho log từng bài.
- Log Windows: DOT6 98/98 (8/8 tổ hợp Ctrl+T có đúng một vòng focus, document gốc, gõ thật được ngay; Ctrl+L hai cửa sổ giữ đủ chữ và đúng HWND), UI KIỂM tổng 0 sai (21d–g Glance/cookie và 29a–g gồm hồ sơ chưa mở đều đạt, 23 gõ địa chỉ và chuột thật đạt), R2UI 103/103, TRACE220 0 sai (28 ca logic và 10 bước wheel CEF gồm lùi/tiến và phản ví dụ), r2merge/safety 0 sai, crash 0/20 lượt mở. Không dùng hồ sơ thật. Cần chủ repo thử vuốt ngang/trở lại và tiến, cuộn trackpad trong chia 2–4 ô trên phần cứng thật.
- RAM Windows #252 6 tab mới 670–686 MB → 234–251 MB khi ẩn 5; hồ sơ đã dùng 743–779 MB → 238–241 MB, rã đông 18–24ms giữ dữ liệu. Dịch 228 → 577 → 204 MB. Linux lạnh đầy đủ 1113 → 766 MB kể cả zram, máy yếu 1118 → 761 MB, rã đông 7–8ms. Đã kiểm đủ nhóm nghiêm ngặt; main vẫn `ae1f3a4`, beta 0.2.249, stable 0.2.220. Chờ chủ repo duyệt **đúng bản thử `b80ff3f`**, chưa phát hành; commit nhật ký này chỉ sửa tài liệu, không đưa nó lên main thay cho bản đã kiểm thử.

- 14:44 ICT: chủ repo đã duyệt đúng bản thử `b80ff3f` lúc 13:28. Main fast-forward từ `ae1f3a4` tới chính `b80ff3f77c7e25b938a880db7cafe6467d070db7`, không đưa commit nhật ký lên main. [Build phát hành #253](https://github.com/khanhbtq99/deskway-browser/actions/runs/52916052788) push main: 18/18 job đạt (6 nền, 11 nhóm kiểm tra Windows dành cho push, 1 publish). Log win-ui: KIỂM tổng 0 sai, 0 tắt ngang; Glance 21d–g, cookie 29a–g, nhập và nút Lùi 23 đều đạt. Build kiểm sandbox 9 renderer, 0 không sandbox; bộ cài cài đè báo 0.2.253; bản kê đã ký. Kết quả 34/34 và RAM 6 tab của Build kiểm đủ #252 ở trên, không nhầm với tập job push #253.
- Đã phát hành **[0.2.253 (thử)](https://github.com/khanhbtq99/deskway-browser/releases/tag/v0.2.253)** lúc 14:18 ICT. Tag nguồn đúng SHA đã duyệt; hai repo có setup/zip, repo deskway-releases có bản kê và chữ ký. Tải trực tiếp beta manifest và sig, so byte với v0.2.253 đều trùng; version 0.2.253, base_url đúng v0.2.253. Kênh stable (latest) kiểm trực tiếp vẫn 0.2.220, không chạy Duyệt bản ổn định. Đã báo chủ repo cập nhật và thử vuốt ngang lùi/tiến, cuộn trackpad trong chia 2–4 trang trên phần cứng thật; chưa coi lỗi trackpad vật lý đã xác nhận. Không thay khoá ký, workflow, hồ sơ thật. Nhật ký chỉ ở nhánh codex/tiep-nhan.

## File đang có người giữ
- `ui/sidebar.*` (thanh lệnh, menu thanh bên), `src/keys.rs`: Codex (K2, nhánh `codex/k2-thanh-lenh`, từ 29/12).
- Phần dịch trang (K3, sửa theo nhận xét trên PR #21): Codex, từ 29/12.
- Việc 3 (PR #22), M6 (PR #23), M5 (PR #24): chờ Claude xem và gộp; đừng sửa tiếp các file đó trừ khi được nhờ.
- `src/blocker.rs`, `Shell::on_screenshot` trong `src/shell.rs`: muse (M4, PR #20 chờ gộp).
- `ci/*.ps1`, `.github/workflows/`, phần đánh thức tab ngủ trong `src/shell.rs`: Claude.
- `ui/en.js`, `src/i18n.rs`: ai cũng thêm câu, thêm vào cuối bảng.

## Thứ tự từ 29/12 (sau bản 0.2.201)

0.2.201 đã là bản ổn định (C1, C2, C3, tiếng Anh phần 3, M1, M2, M3, bấm tab ngủ một lần).
Kế hoạch mới viết theo nhận xét của Codex và muse về 0.2.201: K1, K2 ở `docs/ke-hoach-codex.md`; M4, M5 ở `docs/ke-hoach-muse.md`.

Đã gộp vào fix-update: #15 (việc 2), #17 (việc 7), #18 (việc 4), #19 (K1). M4 là PR #20, đang xem.

M4 (PR #20) đã gộp. Chờ Claude xem: #22 (việc 3), #23 (M6), #24 (M5).

Codex, đang làm song song:
- **K2:** thanh lệnh và menu thanh bên. Nhận ngay, không chờ #22, #23 gộp.
- **Sửa K3 (PR #21):** theo nhận xét trên PR: chạy bộ dịch trong một tiến trình riêng chỉ sống trong lượt dịch để trả hết RAM (hiện còn giữ 90 đến 140 MB trong tiến trình thanh bên sau khi dịch), thay `window.confirm` bằng thẻ hỏi của Deskway, ghi rõ việc ghi mô hình vào hồ sơ khi ở không gian riêng tư. Đẩy lên cùng nhánh `codex/k3-dich-trang`.

Claude, đợt đang làm: tab ngủ dậy không khựng (ảnh phủ, giữ chỗ cuộn); bài tự cập nhật từ 0.2.163; nâng `rusqlite` 0.44 và `ed25519-dalek` 3 (`curve25519-dalek` 5.1.1); tìm tab không hiện tab riêng tư ở không gian khác; mở đường dẫn tệp Windows; công tắc chẩn đoán trackpad; gộp M4.

Để sau: thẻ chờ (tải xuống, lưu mật khẩu) trùng nhau và không gắn với tab; hướng dẫn lần đầu (gộp với việc 6); các điểm P2 còn lại trong hai nhận xét.
Giữ nguyên: nút "+ Tab mới" mở thanh lệnh, theo kiểu Zen.

Chi tiết các việc của Codex ở `docs/ke-hoach-codex.md` và bên dưới; của muse ở `docs/ke-hoach-muse.md`.

## Codex: hàng đợi giao diện (mỗi lúc chỉ MỘT việc mở)
Các việc dưới đây cùng sửa `ui/sidebar.*`, `ui/settings.*`, nên làm lần lượt. Việc sau chỉ nhận khi PR của việc trước đã gộp vào `fix-update`.
Việc 1 (giao diện tiếng Anh, 3 PR) đã gộp đủ ngày 29/12. Việc kế tiếp: việc 2, nhận sau C2.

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
- `src/handlers.rs`: đoạn JS đổi màu trang cảnh báo chứng chỉ (`restyle`) và đoạn thay trang lỗi không có chữ cho người dùng, để nguyên. Chữ trên trang lỗi nằm ở `ui/error.html` (đã chuyển ở PR 1).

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

### 3. Nút trên từng trang khi chia màn hình (đóng, đổi chỗ: chỉ Calm; thu về: cả Frost và Calm)
- Ai: Codex. Nhận sau K3, trước K2.
- Nhánh: codex/nut-chia
- Nội dung: nút đóng và đổi chỗ trên mỗi trang (chỉ Calm Workspace), và nút thu về bình thường (cả Frost và Calm, Khánh nhờ 29/12). Chỉ hiện khi rê chuột hoặc khi bàn phím đang ở đó. Không làm toàn màn hình.
- Thu về: bấm nút ở trang nào thì chọn tab của trang đó trước, rồi gọi Unsplit (Unsplit giữ tab đang chọn). Trang đó về toàn khung, thôi chia; các tab kia vẫn còn ở thanh bên.
- Đóng: bỏ trang khỏi màn hình chia, tab vẫn còn ở thanh bên. Nếu là trang đang chọn thì chọn trang kế trước khi gọi SplitRemove. Đổi chỗ: SplitMove với by = 1.
- Không chiếm chỗ hay cướp cú bấm của trang. Gợi ý: chỉ hiện khi con trỏ chạm mép trên của trang, rời đi thì ẩn. cursor_dip cho vị trí chuột; chỉ hỏi vị trí khi đang chia màn hình.
- Vẽ bằng nút native theo cách open_peek làm với GlanceButton; ảnh nút có sẵn ở nhánh r4/panel-split (`assets/panes`, `tools/gen-panes.py`). Không dùng cửa sổ con HTML: trên Windows nó đục và vuông góc. Nền màu phải nằm trong ảnh.
- Hành động của nút chạy sau 30 ms bằng post_ui_delayed (xem GlanceButton): huỷ nút ngay trong cú bấm làm Deskway sập.
- Bàn phím: một phím đưa vào nút (F6 đang trống trong `src/keys.rs`), Tab để chuyển, Enter để bấm, Esc về trang.

### Chung cho việc 2 và 3
- Frost phải y như cũ, kể cả danh sách phím tắt trong Cài đặt (`src/protocol.rs`, "shortcuts"). Ngoại lệ duy nhất: nút thu về của việc 3 có ở Frost, cùng cách hiện (chỉ khi rê chuột hoặc bàn phím), vẽ theo màu Frost.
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

### 7. Menu chuột phải trên tab quá dài
- Ai: Codex. Việc nhỏ, làm sau tiếng Anh phần 3 (không gộp vào phần 3, phần đó chỉ dịch).
- File: `ui/sidebar.js` (chỗ dựng menu tab, quanh dòng 1419 đến 1450), `ui/sidebar.css` nếu cần
- Nội dung: menu chuột phải trên một tab thường có 26 mục, cao khoảng 815px; cửa sổ cao 680px thì menu bị cắt còn khoảng 640px và phải cuộn mới thấy các mục cuối như Boost. Gom các mục ít dùng vào một mục con (ví dụ "Thêm…") hoặc bỏ mục trùng với menu trong trang, để menu vừa cửa sổ 680px mà không cần cuộn. Giữ đủ chức năng, cả hai theme.
- Xong khi: ở cửa sổ cao 680px, mọi mục của menu tab nhìn thấy được không cần cuộn; bài thử KIỂM-22f, 22g trong `ci/win-checks.ps1` vẫn đạt.

## Claude: đợt đang làm
- Đợt 3 đã phát hành (0.2.163, nay là bản ổn định).
- Đợt 4 đã ở `fix-update` và qua bài thử Windows, chờ phát hành cùng PR 2 tiếng Anh: dọn một lần dấu vết riêng tư bản cũ để lại, trang cảnh báo chứng chỉ mang màu Deskway, bài thử Windows chạy song song.
- Sửa lỗi đăng nhập riêng (tab trong không gian có đăng nhập riêng không có trang, từ 0.2.69): `src/shell.rs`, `context_for` và `wake`. Bài thử Windows thêm KIỂM-26 (mới bật), KIỂM-27 (mở lại).
- 29/12: gộp C1 (#10), tiếng Anh PR 3 (#9), M1 (#11). Bài thử Windows: hồ sơ mới chạy tiếng Việt nhờ `DESKWAY_TEST_WINDOWS_LANG` (máy thử là Windows tiếng Anh); bài tiếng Anh thử thêm hồ sơ mới trên Windows tiếng Anh. Thêm KIỂM-28: trang giả lệnh và các đường thật (ẩn phần tử, hỏi lưu mật khẩu, âm thanh, video nổi).
- Trong lúc chờ PR: không thêm tính năng, không sửa file đang giữ.

## Đã xong
- Giao diện tiếng Anh PR 2 (PR #8): Cài đặt và câu chữ phần Rust, đã gộp; thử trên Windows cùng đợt 4.
- Đợt 3 phát hành thành 0.2.163 (bản ổn định).
- Giao diện tiếng Anh PR 1 (PR #7): đã gộp; hồ sơ mới vẫn bắt đầu bằng tiếng Việt (NEW_PROFILE_FOLLOWS_WINDOWS = false) cho tới khi PR 3 xong, PR 3 bật lại.
- Kiểm thử phần nhập dữ liệu (PR #5) và mô hình tab, phím tắt (PR #6): đã gộp. Lỗi tìm ra, chưa sửa: temp_copy dùng lại file -wal của hồ sơ trước; đặt phím tắt trùng thì hai lệnh cùng một tổ hợp; tạo đảo một tab nhưng kiểm tra coi đảo dưới hai tab là lỗi.
- Gói AI điều khiển trình duyệt: đã gộp vào đợt này.
- Trang lỗi tiếng Việt (PR #4): ghép vào `fix-update`, thêm lỗi kết nối chung.
