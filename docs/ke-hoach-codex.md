# Kế hoạch sửa lỗi cho Codex (từ hai báo cáo thử Deskway v0.2.163)

Viết ngày 29/12/2026, đã soát với mã trên nhánh `fix-update` (commit `3da2395`). Báo cáo của Codex và của muse đều được gộp vào đây và vào kế hoạch của muse; mỗi lỗi chỉ thuộc một bên.
Thứ tự việc của Codex cũng ghi ở `docs/viec-chung.md`. Quy định chung vẫn theo `AGENTS.md`.

## Thứ tự

1. **C1. Sửa trang Cài đặt** (làm ngay, trước mọi việc khác).
2. **Tiếng Anh phần 3, thanh bên** (đã ghi trong `docs/viec-chung.md`, việc 1).
3. **C2. Hai theme dùng chung một bộ mục Cài đặt**, theo bố cục Calm Workspace (đã chọn ngày 29/12).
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

## C2. Hai theme dùng chung một bộ mục Cài đặt (bố cục Calm Workspace)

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

## Đợt sau 0.2.201 (viết 29/12, theo nhận xét của Codex và muse về 0.2.201)

C1, C2, C3 đã vào 0.2.201. Hai việc mới dưới đây đã được Claude soát lại với mã `main` (152fba3). Mỗi việc một PR vào `fix-update`.

### K1. Cài đặt: giữ chữ đang gõ, bố cục hẹp, tìm không dấu, nhãn công tắc (nhận ngay)

Nhánh `codex/k1-cai-dat`. Tệp được sửa: `ui/settings.js`, `ui/settings.css`, `ui/newtab.html` (chỉ chữ ô tìm), `ui/library.js` (chỉ xác nhận xoá), hàm `Settings::patch` trong `src/settings.rs`. Không đụng `ui/sidebar.*`, `ui/panes.js`, `ui/tab-search.js`, `src/shell.rs`.

1. **Mất chữ đang gõ và mất chỗ đang đứng khi Deskway gửi trạng thái mới.** `render()` thay cả `main.innerHTML`, chỉ giữ nháp CSS; ô thêm bảng web (`#pn-url`) về rỗng, và công tắc không có id nên focus mất sau khi vẽ lại. Giữ chữ, vùng chọn và vị trí cuộn của mọi ô đang sửa, khôi phục focus theo khoá ổn định (`data-sw`, `data-sel`…). Tốt nhất là không vẽ lại cả trang khi phần trạng thái đổi không liên quan tới mục đang mở.
2. **Bố cục ở bề ngang khoảng 560 đến 800 px** (cửa sổ nhỏ, chia màn hình): cột nhãn bị ép còn 20 đến 42 px, chữ tiếng Anh vỡ giữa từ. Khi phần nội dung hẹp, xếp nhãn và nút thành hai hàng; nhóm nút được xuống dòng. Chọn chỗ đổi theo bề ngang phần nội dung, không chỉ theo cửa sổ. Thử 560, 580, 640, 720, 800 px, tiếng Việt và tiếng Anh.
3. **Tìm không dấu.** "mat khau", "phim tat", "cap nhat" phải ra kết quả như khi gõ có dấu (chuẩn hoá Unicode, đ thành d, nhiều từ). Thanh lệnh đã có hàm bỏ dấu, dùng lại cách đó. Có nút xoá ô tìm dễ thấy.
4. **Nhãn cho công tắc.** 21 công tắc `role=switch` chưa có nhãn cho trình đọc màn hình: thêm `aria-labelledby` trỏ tới tiêu đề dòng (hoặc `aria-label` đã dịch).
5. **Hỏi trước khi Bỏ bảng web trong Cài đặt** (thanh bên đã hỏi từ M3, Cài đặt thì chưa). Chỉ phần hỏi; việc bỏ một bảng làm đóng các bảng khác là phần Rust, của muse (M5).
6. **Hai công tắc "Thanh bên thu gọn" và "Thanh bên chỉ còn biểu tượng" bật được cùng lúc**, Rust lại ưu tiên thu gọn nên bật biểu tượng có khi không thấy gì đổi. Gộp thành một lựa chọn (Đầy đủ, Chỉ biểu tượng, Tự ẩn), và `Settings::patch` giữ hai trường loại trừ nhau. Phím Ctrl+Shift+S và việc tự thu khi chia màn hình vẫn chạy như cũ.
7. **Trang bắt đầu ghi cứng "Tìm trên Google"** dù đã chọn công cụ khác: đổi thành "Tìm kiếm hoặc nhập địa chỉ" (không thêm yêu cầu mạng).
8. **Thư viện:** hộp xác nhận "Xoá dữ liệu" còn nguyên khi rời mục rồi quay lại: đặt lại khi đổi mục.

**Xong khi.** Thử bằng Chromium headless với dữ liệu mẫu cho từng điểm, cả hai theme, hai ngôn ngữ, sáng và tối. Các lệnh thử chung trong `AGENTS.md` đều qua. Ghi trong PR những gì chưa thử trên Windows; Claude chạy bài thử Windows (gồm KIỂM-25 bấm công tắc bằng chuột thật) khi gộp.

### K2. Thanh lệnh và menu thanh bên (nhận sau khi #17 và #18 đã gộp)

Nhánh `codex/k2-thanh-lenh`. Tệp được sửa: `ui/sidebar.js` (thanh lệnh và đóng menu), `ui/sidebar.css` nếu cần. Lý do chờ: #17 sửa menu tab, #18 thêm tìm tab, cùng chạm `ui/sidebar.js`.

1. **Lựa chọn bằng phím nhảy về dòng đầu khi gợi ý đến muộn.** `suggestions()` đặt lại `sugSel = 0`; `engineSuggest()` giữ lựa chọn bằng `indexOf` trên đối tượng vừa dựng lại. Giữ lựa chọn bằng khoá ổn định (loại cộng mã tab, địa chỉ hay mã lệnh); chỉ đặt lại khi người dùng đổi chữ hoặc mục cũ không còn; bỏ phản hồi của chữ cũ.
2. **Frost không cuộn tới dòng đang chọn** (`renderSuggest()` chỉ cuộn khi Calm). Cuộn ở cả hai theme.
3. **Gõ đúng tên lệnh mà Enter lại đi tìm web** (ví dụ "chia luoi"). Khi chữ khớp đúng tên hay tên gọi khác của một lệnh an toàn, đưa lệnh đó lên đầu. Không tự chạy lệnh xoá hay đóng chỉ vì khớp chữ.
4. **Thanh lệnh còn ghi "Mở tab mới…" sau khi đã chuyển sang tab khác:** thoát chế độ tab mới khi đổi tab. Nút "+ Tab mới" vẫn mở thanh lệnh như hiện nay (kiểu Zen).
5. **Menu chuột phải trên thanh bên không đóng bằng Esc hay khi bấm ra trang:** đóng khi bấm Esc, khi thanh bên mất focus, và khi mở bảng web, Cài đặt hay bảng RAM.

**Xong khi.** Thử bằng Chromium headless: gợi ý đến muộn, phím lên xuống, Enter, cả hai theme. Claude thử trên Windows bằng phím thật khi gộp.

### K3. Dịch ngay tại trang (nhận sau khi K1 đã gộp)

Nhánh `codex/k3-dich-trang`. Hiện nay "Dịch trang sang tiếng Việt" và "Dịch đoạn này" (`TRANSLATE_PAGE` và mục dịch đoạn trong menu chuột phải, `src/shell.rs` khoảng dòng 3519 và 3544) mở translate.google.com ở tab mới. Khánh muốn dịch ngay tại trang.

**Cách dịch đã chọn: dịch trên máy bằng bộ dịch Bergamot** (bộ dịch Firefox dùng, chạy bằng WebAssembly). Lý do:
- Không cần khoá, không trả phí, chữ trên trang không rời máy. Mô hình Anh sang Việt (en-vi) đã ở trạng thái phát hành trong danh sách mô hình của Mozilla, khoảng 32 MB. Trang tiếng khác thì dịch qua tiếng Anh như Firefox.
- Không dùng Translator API có sẵn của Chromium: nó cần tải bộ dịch của Google qua trình cập nhật thành phần, mà Deskway tắt trình cập nhật đó (`disable-component-update`), và chưa rõ chạy được trong nhân Vetra.
- Không dùng dịch vụ đám mây: cần khoá và tài khoản trả phí. Không dùng địa chỉ dịch không chính thức.

**Việc trước khi viết mã:** đọc giấy phép của bộ dịch Bergamot và của mô hình en-vi, ghi vào PR. Nếu giấy phép không cho Deskway tải và dùng, dừng và báo Claude, không đổi sang cách khác.

**Yêu cầu.**
1. "Dịch trang sang tiếng Việt": chữ trên chính trang đổi sang tiếng Việt, tab và vị trí cuộn giữ nguyên. Có nút "Hiện bản gốc". Phần trang tải thêm khi cuộn cũng được dịch.
2. "Dịch đoạn này": kết quả hiện trong ô nhỏ cạnh đoạn đã chọn, không mở tab.
3. Chỉ chạy khi người dùng bấm, không tự dịch. Không dịch ô nhập, ô mật khẩu, vùng sửa được. Tab riêng tư cũng chỉ dịch trên máy như vậy.
4. Lần đầu dùng: hỏi một câu trước khi tải mô hình (nói rõ tải từ đâu, bao nhiêu MB). Mô hình lưu trong thư mục hồ sơ, lần sau không tải lại; có chỗ xoá trong Cài đặt.
5. RAM: bộ dịch chỉ nạp khi đang dịch và giải phóng sau khi xong. Ghi trong PR số RAM lúc dịch và sau khi xong. Người không dùng dịch thì không tốn thêm RAM.
6. Chữ mới bọc `T()`/`tr()` và có bản tiếng Anh.

**Xong khi.** Thử bằng Chromium headless trên một trang tiếng Anh mẫu: dịch được, "Hiện bản gốc" trả lại đúng chữ cũ, đoạn tải thêm được dịch, ô nhập không bị đụng. Claude thử trên Windows khi gộp.

## Không đụng tới

- `src/blocker.rs`, `Shell::on_screenshot` trong `src/shell.rs`: muse (M4).
- Phần đánh thức tab ngủ trong `src/shell.rs` (`wake`, `show_active`): Claude.
- `ci/*.ps1`, `.github/workflows/`: Claude.
- Việc hỏi trước khi xoá cookie, bỏ bảng web, đóng cả đảo trong `ui/sidebar.js`: muse làm sau khi PR tiếng Anh phần 3 gộp. Trong phần 3 chỉ dịch, không đổi cách các nút đó chạy.
