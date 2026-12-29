# Kế hoạch sửa lỗi cho muse (từ báo cáo thử Deskway v0.2.163)

Viết ngày 29/12/2026. Kế hoạch này đã được soát với mã trên nhánh `fix-update` (commit `3da2395`), không phải chỉ dựa vào báo cáo.
Codex làm một phần khác (Cài đặt, nhập dữ liệu, tiếng Anh thanh bên). Hai bên không sửa cùng chỗ: phần "Không đụng tới" bên dưới ghi rõ.

## Cách làm

- Repo: `khanhbtq99/deskway-browser`. Lấy nhánh `fix-update` mới nhất. Đọc `AGENTS.md` (quy định chung, áp dụng cả cho muse) và `docs/viec-chung.md`.
- Mỗi việc dưới đây là một PR riêng, nhánh `muse/<tên-việc>`, PR vào `fix-update`. Làm theo thứ tự M1, M2, M3. M1 và M2 làm được ngay; M3 chờ Codex (ghi rõ ở mục đó).
- Không đẩy thẳng lên `main` hay `fix-update`, không chạy workflow phát hành hay duyệt bản ổn định, không thêm thư viện, không sửa `.github/workflows/`, mã cập nhật, ký, kho mật khẩu.
- Không đưa tên người, email, khoá hay dữ liệu cá nhân vào mã, commit hay PR. Đặt `git config user.name "deskway"` trước khi commit, vì repo công khai.
- Chữ mới hiện cho người dùng: viết tiếng Việt có dấu, câu ngắn. Trong Rust bọc bằng `tr("...")` hoặc `trf("...", &[...])` và thêm bản tiếng Anh vào cuối bảng trong `src/i18n.rs`; trong JS bọc bằng `T("...")` và thêm vào cuối `ui/en.js`. Thêm vào **cuối** bảng, trong một khối có chú thích `// muse`, để không đụng chỗ Codex đang thêm. `python3 tools/check-i18n.py` phải báo 0 lỗi.
- Trước khi mở PR phải qua: `cargo test --release --features dox`, `cargo build --release --features dox` (lỗi liên kết `cef_*` ở cuối là bình thường, nhưng không được có `error[E...]`), `node --check` cho mọi file JS đã sửa, `python3 tools/check-i18n.py`.
- Trong PR ghi: đã đổi gì, vì sao, đã chạy lệnh thử nào, và những gì **chưa thử trên Windows**. Bài thử trên Windows do Claude chạy khi gộp.
- Nếu không đẩy được lên GitHub: tạo patch bằng `git format-patch fix-update --stdout > muse-<tên-việc>.patch` và gửi file đó cho chủ dự án. Claude sẽ áp patch, soát và chạy thử.

## M1. Trang web giả được lệnh nội bộ của Deskway (P1, bảo mật). Đã xác nhận trong mã

**Hiện trạng.** Các script Deskway tiêm vào trang báo về bằng `console.log/console.debug` với tiền tố `[deskway-...]`. `src/handlers.rs` (`on_console_message`, khoảng dòng 600 đến 725) tin mọi dòng có tiền tố đó, không phân biệt dòng do Deskway hay do trang viết. Trang nào cũng giả được:
- `[deskway-glance]<url>`: tự mở khung xem nhanh với địa chỉ tuỳ ý (đã tái hiện).
- `[deskway-dcl]`: tắt vòng quay "đang tải" sớm.
- `[deskway-cosm]`: gửi danh sách class/id tuỳ ý để Deskway sinh CSS ẩn.
- `[deskway-zap]`: lúc người dùng đang ẩn phần tử, gửi selector tuỳ ý (ví dụ `body`) và Deskway lưu lại, trang trắng mỗi lần mở.
- `[deskway-loginsave]`, `[deskway-login]`, `[deskway-newpw]`: tự bật thẻ hỏi lưu hay điền mật khẩu, kèm tên và mật khẩu do trang chọn.
- `[deskway-live]`, `[deskway-video]`, `[deskway-media]`, `[deskway-pip]`: giả đang phát nhạc hay giữ kết nối để tab không bao giờ ngủ, hoặc giả bật video nổi.
`GLANCE_JS` còn để `window.__dwGk` lộ ra trang, và chú thích "không qua hàm nào trang thay được" là sai.

**Cách sửa đề xuất.**
1. Chuyển kênh báo về từ console sang tin nhắn tiến trình (`CefProcessMessage`):
   - Trong `src/app.rs`, `on_context_created` (tiến trình render, chạy **trước mọi mã của trang**) tạo một hàm native bằng `V8Handler` (ví dụ tên nội bộ `send`), gọi `frame.send_process_message(ProcessId::BROWSER, ...)` với tên tin `dw-page` và hai đối số: loại tin, nội dung.
   - Đưa hàm đó vào script tiêm qua tham số của một hàm bao (`(function(send){ ... })(native)`), **không** gắn vào `window` hay bất cứ đối tượng nào trang đọc được.
   - Chuyển các script đang tiêm ở `on_load_start` (`MEDIA_JS`, `LOGIN_JS`, `GLANCE_JS`, `DCL_JS`, `COSM_JS`) và `ZAP_JS` sang dùng `send(...)` thay cho `console.log`. Script nào cần chạy ở `on_context_created` thì chuyển sang đó; script nào bắt buộc tiêm sau (như zap khi người dùng bấm) thì nhận `send` qua một lối chỉ có ở lần tiêm đầu (giữ trong closure của script chạy sớm, ví dụ `window.__dw...` **không** được dùng).
   - Phía tiến trình chính: thêm `on_process_message_received` vào client của tab, chỉ nhận tin `dw-page` từ **khung chính** của chính browser đó (khung con chỉ được gửi `media`), và xử lý như các nhánh console hiện có.
   - Xoá các nhánh `[deskway-glance]`, `[deskway-dcl]`, `[deskway-cosm]`, `[deskway-zap]`, `[deskway-login*]`, `[deskway-newpw]`, `[deskway-live]`, `[deskway-video]`, `[deskway-media]`, `[deskway-pip]` khỏi `on_console_message`. Giữ các dòng chỉ dùng khi chạy thử (`[deskway-resume]`, `[deskway-frozencheck]`, `[deskway-yt]`, `[deskway-loginprobe]`), vì chúng chỉ ghi nhật ký khi có `DESKWAY_SELFTEST`.
2. Thêm lớp chặn thứ hai cho những việc người dùng phải tự làm:
   - Xem nhanh: script chỉ gửi khi `e.isTrusted`; phía Rust chỉ mở khi địa chỉ là http/https và không quá 1 lần mỗi giây cho mỗi tab.
   - Ẩn phần tử: phía Rust chỉ nhận selector trong lúc đang ở chế độ zap (đã có) và từ chối selector khớp `html`, `body`, `head` hay rỗng.
3. Nếu `V8Handler` trong bản `cef` 158 của Rust không dùng được, ghi rõ trong PR và dừng lại hỏi trước khi làm cách khác. Không dùng "mã bí mật trong biến của trang": trang đọc được.

**Tệp được sửa.** `src/app.rs`, `src/handlers.rs`, `src/ui.rs` (nếu `ZAP_JS` nằm ở đó), `assets/` hay `ui/` chỉ cho file script zap nếu có, `src/i18n.rs` (nếu thêm chữ).

**Xong khi.**
- Trang thử chỉ chạy `console.log('[deskway-glance]https://example.com/')`, `console.debug('[deskway-dcl]')`, `console.log('[deskway-loginsave]{"u":"a","p":"b"}')`, `console.log('[deskway-media]x:1')` thì Deskway **không** làm gì.
- Alt+bấm (hoặc Ctrl+bấm, theo cài đặt) liên kết vẫn mở xem nhanh; vòng quay tải dừng đúng lúc; thẻ hỏi lưu mật khẩu vẫn hiện khi đăng nhập thật; biểu tượng loa và tab không ngủ khi đang phát nhạc vẫn đúng; ẩn phần tử vẫn chạy.
- Thêm kiểm thử Rust cho phần đọc tin (tách hàm đọc tin ra khỏi handler để thử được không cần CEF): tin lạ bị bỏ, tin từ khung con chỉ nhận `media`, selector `body` bị từ chối.
- Thêm trang thử `ci/test-pages/gia-lenh.html` (gọi các dòng console giả ở trên sau 1,5 giây) để Claude đưa vào bài thử Windows. Không sửa `ci/*.ps1`; ghi trong PR cách thử.
- Nói trong PR RAM thêm bao nhiêu (dự kiến không đáng kể: một hàm native mỗi trang).

## M2. Chế độ đọc bỏ mất đoạn mở đầu, và trang tab mới bị cắt ở cửa sổ nhỏ (P2). Cần tái hiện trước

1. **Chế độ đọc** (`assets/reader.js`): trên Wikipedia tiếng Việt, bản đọc bắt đầu từ mục đầu tiên có tiêu đề, mất đoạn giới thiệu nằm trước mục đó. Tái hiện bằng một trang lưu sẵn có cấu trúc giống Wikipedia (đặt ở `ci/test-pages/`, không tải từ mạng trong bài thử). Sửa sao cho các đoạn văn trước tiêu đề đầu tiên trong cùng khối nội dung được giữ.
2. **Trang tab mới** (`ui/newtab.html`): ở cửa sổ 1280×800 hàng phím tắt cuối trang bị tràn và cắt chữ. Cho hàng đó xuống dòng hoặc ẩn bớt khi không đủ chỗ, không đổi bố cục ở cửa sổ lớn. Bảng Messenger đè lên trang tab mới là hành vi bình thường của bảng web, không sửa.

**Xong khi.** Ảnh trước và sau (chụp bằng Chromium headless với dữ liệu mẫu) kèm trong PR, `node --check` qua.

## M3. Hỏi trước khi xoá ở thanh bên (P2). Chờ: chỉ bắt đầu khi PR tiếng Anh phần 3 của Codex đã gộp

Lý do chờ: Codex đang dịch toàn bộ `ui/sidebar.js`. Sửa cùng lúc sẽ vướng nhau.

**Hiện trạng** (`ui/sidebar.js`):
- "Xoá cookie của trang" (khoảng dòng 1275) xoá ngay.
- "Bỏ" một bảng web Zalo, Messenger, Telegram (khoảng dòng 2009) xoá ngay.
- "Đóng cả đảo" (khoảng dòng 1596) đóng hết tab trong đảo, trong khi "Đóng các tab khác" từ 4 tab trở lên có hỏi (dòng 1642).

**Cách sửa.**
- Xoá cookie và bỏ bảng web: hỏi một câu ngắn trước khi làm, hoặc làm ngay rồi hiện thông báo có nút "Hoàn tác" trong vài giây (bỏ bảng web hoàn tác được dễ vì chỉ là một dòng trong cài đặt; cookie thì không hoàn tác được, nên phải hỏi).
- Đóng cả đảo: hỏi khi đảo có từ 4 tab trở lên, giống "Đóng các tab khác". Tab đóng vẫn mở lại được bằng Ctrl+Shift+T.
- Thẻ xin quyền: lời nhắc dưới nút "Cho phép lần này" ghi "Tới khi đóng tab", nhưng `expire_once` trong `src/shell.rs` (khoảng dòng 3718) thu hồi quyền khi không còn tab đang chạy nào mở trang đó, kể cả khi tab vẫn mở mà đã sang trang khác. Sửa lời nhắc cho đúng, ví dụ "Tới khi không còn tab nào mở trang này" (dòng 779 của `ui/sidebar.js`). Không đổi cách thu hồi.
- Câu hỏi và lời nhắc viết bằng `T(...)` và có bản tiếng Anh.

**Xong khi.** Thử bằng Chromium headless với dữ liệu mẫu: mỗi lệnh trên hỏi trước, bấm Huỷ thì không gửi lệnh nào sang Rust.

## Đợt sau 0.2.201 (viết 29/12, theo nhận xét của muse và Codex về 0.2.201)

M1, M2, M3 đã vào 0.2.201. Hai việc mới dưới đây đã được Claude soát với mã `main` (152fba3). Cách làm như trên, mỗi việc một PR vào `fix-update`.

### M4. Báo lỗi thay vì im lặng: danh sách chặn quảng cáo, ảnh chụp màn hình (nhận ngay)

Nhánh `muse/m4-bao-loi`. Tệp được sửa: `src/blocker.rs`, `Shell::on_screenshot` và phần danh sách Tải xuống trong `src/shell.rs`. Thông báo cho người dùng dùng cách sẵn có: Rust gọi `__dw.toast(...)` trên thanh bên (như thông báo file hỏng trong `push_now`). Không sửa `ui/sidebar.*` và `ui/settings.*` (Codex đang sửa).

1. **Danh sách chặn quảng cáo tải hụt mà không ai biết.** Khi có danh sách không tải được hay hỏng, báo một lần bằng toast ngắn, ví dụ "Chưa tải được 2 danh sách chặn quảng cáo, Deskway sẽ thử lại". Thử lại theo lịch sẵn có, không thử dồn dập. Dữ liệu cũ còn dùng được thì vẫn dùng. Không thêm yêu cầu mạng nào khác.
2. **Ảnh chụp màn hình.** `on_screenshot` chỉ hiện thông báo, không đưa ảnh vào danh sách Tải xuống dù chú thích nói có; khi đang mở bảng web thì chụp hỏng mà không báo gì (muse tái hiện 3 trên 3 lần trên Linux; Claude sẽ kiểm trên Windows). Đưa ảnh đã lưu vào danh sách Tải xuống (mở được, hiện trong thư mục), đặt tên có ngày giờ và tên trang, và khi chụp hỏng thì luôn báo lỗi bằng toast.

**Xong khi.** `cargo test` có bài cho phần đếm danh sách hụt; các lệnh thử chung qua. Ghi trong PR những gì chưa thử trên Windows.

### M5. Bố cục khung và bảng web (nhận sau khi #15 của Codex đã gộp)

Nhánh `muse/m5-khung`. Lý do chờ: #15 (đầu bảng web) sửa cùng phần bảng web trong `src/shell.rs`.

1. **Chia thêm khung thứ 5 phá nhóm 4 khung.** `Command::Split` khi đã có 4 khung rơi vào nhánh dựng lại nhóm 2 khung. Kéo thả đã báo "tối đa 4 trang"; làm `Command::Split` báo giống vậy và giữ nguyên 4 khung.
2. **Bỏ một bảng web làm đóng mọi bảng đang mở** (`PanelRemove` gọi `close_panels()` cho mọi bảng). Chỉ đóng bảng bị bỏ; bảng khác giữ đăng nhập và trang đang mở. Chỉ số các bảng sau đó dời lên một: sửa cho đúng.
3. **Đóng đảo cha có đảo con:** câu hỏi đếm 6 tab nhưng chỉ đóng 2 tab của đảo cha. Đếm và đóng cả đảo con, câu hỏi ghi đúng số tab sẽ đóng. Tab đóng vẫn mở lại được bằng Ctrl+Shift+T.

**Xong khi.** Có bài `cargo test` cho phần mô hình (đảo con, chỉ số bảng); các lệnh thử chung qua.

### M6. Chọn chỗ lưu tệp tải xuống (Khánh nhờ 29/12; nhận sau M5 và sau khi #20 gộp, vì cùng phần Tải xuống)

Khánh muốn có cài đặt để chọn: mỗi lần tải thì hỏi chỗ lưu, hay lưu vào thư mục mặc định.

1. **Cài đặt, mục Tải xuống:** thư mục lưu mặc định (nút "Đổi…" mở hộp chọn thư mục của Windows, có nút về mặc định là Tải xuống của hệ thống) và công tắc "Hỏi chỗ lưu mỗi lần tải", tắt sẵn. Bố cục như nhau ở Frost và Calm Workspace. Trường mới trong `Settings` có mặc định, để file cài đặt cũ vẫn đọc được.
2. **Tải xuống:** hiện `unique_download_path` trong `src/handlers.rs` luôn dùng `dirs::download_dir()` và `on_before_download` không hiện hộp nào. Dùng thư mục đã chọn; khi bật hỏi thì truyền show_dialog cho callback. Bấm Huỷ trong hộp là huỷ tải, không để dòng treo trong danh sách Tải xuống.
3. **Tệp nguy hiểm được giữ lại** (`src/guard.rs`, cũng gọi `unique_download_path`): theo cùng cài đặt và không bỏ qua cảnh báo.
4. **Ảnh chụp màn hình** (`Shell::on_screenshot` và chỗ lưu ảnh trong `src/shell.rs`): lưu vào thư mục mặc định đã chọn, không hỏi.
5. **Thư mục không còn** (như rút USB) hoặc không ghi được: về Tải xuống của hệ thống và báo cho người dùng.
6. **Mở tệp và Mở thư mục** trong danh sách Tải xuống mở đúng chỗ đã lưu thật.
7. Chữ mới có bản tiếng Anh (`ui/en.js`, `src/i18n.rs`, thêm vào cuối bảng).

**Xong khi.** Có bài `cargo test` cho phần chọn đường dẫn (thư mục đã chọn, thư mục mất, tên trùng); `cargo test --release --features dox` qua, biên dịch không có `error[E...]`, `node --check` và `python3 tools/check-i18n.py` qua. Ghi trong PR là chưa thử trên Windows; Claude thử hộp chọn và tải thật trên Windows khi gộp.

## Không đụng tới (Codex hoặc Claude đang làm)

- `ui/settings.*`, `ui/safety.js`, `ui/newtab.html`, `ui/library.js`: Codex (K1). Việc hỏi trước khi Bỏ bảng web trong Cài đặt cũng là của Codex.
- `ui/sidebar.*`: Codex (#17, #18, rồi K2).
- Phần đánh thức tab ngủ trong `src/shell.rs` (`wake`, `show_active`): Claude.
- `src/import.rs`, `src/keys.rs`, `src/model.rs`, các lệnh `Command::Import` và `Command::Duplicate` trong `src/shell.rs`: Codex (nhân bản tab tự gom vào đảo cũng là việc của Codex).
- `ci/*.ps1`, `.github/workflows/`: Claude.

## Những điểm trong báo cáo đã soát và không cần sửa

- **"Tổng quảng cáo đã chặn luôn là 0":** số 0 nằm ở `state.json` của bài thử, vì hàm ghi trạng thái cho bài thử (`test_probe` trong `src/shell.rs`) ghi cứng `adblock_total: 0`. Trang Cài đặt nhận số thật từ `crate::blocker::total_blocked()`. Không phải lỗi người dùng thấy.
- **"RAM hiển thị cao hơn đo thật":** Deskway cộng bộ nhớ riêng của từng tiến trình, còn PSS chia đều bộ nhớ dùng chung; trên Linux với SwiftShader hai số này luôn lệch. Không sửa.
- **"Chụp màn hình không thấy file":** mã lưu vào thư mục Tải xuống của hệ thống và đã có thông báo "Đã lưu ảnh vào Tải xuống: tên file". Claude sẽ kiểm lại trên Windows; không phải việc của muse.
