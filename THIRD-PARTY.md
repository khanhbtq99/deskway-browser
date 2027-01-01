# Phần mềm và dữ liệu của bên thứ ba trong Deskway

Mã của Deskway theo giấy phép MIT (LICENSE). Các phần dưới đây giữ giấy phép riêng của chúng.

| Phần | Dùng để | Giấy phép | Văn bản đầy đủ |
|---|---|---|---|
| Chromium | Nhân trình duyệt | BSD 3 điều, kèm nhiều thư viện con | `licenses/CREDITS-Chromium.html` trong thư mục cài |
| CEF (Chromium Embedded Framework) | Nhúng Chromium, `Deskway.exe` là bootstrap của CEF | BSD 3 điều | `licenses/CREDITS-Chromium.html` |
| Bản dựng CEF của vetra-browser/cef-builds | Bản CEF đóng gói cho Windows, bật giải mã H.264/AAC của Windows | BSD 3 điều (theo CEF và Chromium) | như trên |
| FFmpeg (trong Chromium) | Giải mã WebM, Opus, VP9... | LGPL 2.1 | như trên |
| Thư viện Rust | Vỏ Deskway và bộ cập nhật | Chủ yếu MIT, Apache 2.0; adblock (Brave) MPL 2.0 | `licenses/RUST.txt` |
| Thư viện C++ của Microsoft (`vcruntime140.dll` và các file cùng bộ) | Cần để `Deskway.dll` và bộ cập nhật chạy trên máy chưa cài Visual C++ | Được phép phân phối kèm ứng dụng theo điều khoản Visual Studio (danh sách redist của Microsoft) | Điều khoản Visual Studio của Microsoft |
| Inter, Space Grotesk, JetBrains Mono | Phông chữ giao diện | SIL OFL 1.1 | `licenses/LICENSE-*.txt` |
| LiquidGlass 1.0.3 của @ybouane (github.com/ybouane/liquidglass) | Thấu kính WebGL của theme Liquid Glass, `ui/liquidglass.js` | MIT (ghi trong package.json và README của gói; repo không có file LICENSE riêng) | Đầu file `ui/liquidglass.js` |
| html-to-image 1.11.13 (nằm trong bản dựng của LiquidGlass) | Deskway không gọi tới | MIT, Copyright (c) 2017-2025 W.Y. | Đầu file `ui/liquidglass.js` |
| Skill unslop của Damir Sokolovsky | Hướng dẫn thiết kế, chỉ có trong repo, không có trong gói cài | CC BY 4.0 | `.claude/skills/unslop/LICENSE` |

Deskway tải các dữ liệu sau từ mạng lúc chạy, không đóng gói sẵn:

| Dữ liệu | Nguồn | Giấy phép |
|---|---|---|
| EasyList, EasyPrivacy | easylist.to | GPL 3 hoặc CC BY-SA 3.0 |
| Danh sách uBlock (filters, privacy, badware) | ublockorigin.github.io/uAssets | GPL 3 |
| ABPVN | github.com/abpvn/abpvn | theo repo đó |
| Tên miền lừa đảo và mã độc (HaGeZi TIF) | github.com/hagezi/dns-blocklists | GPL 3 |
| Trang giả ở Việt Nam (một bản đi kèm trong `assets/vn-scam.txt`) | github.com/DevVoid-echoi/PhishFinder | MIT |
| Đoạn tài trợ YouTube | sponsor.ajay.app | CC BY-NC-SA 4.0 |

`licenses/RUST.txt` do `tools/licenses.py` gom từ đúng các phiên bản trong Cargo.lock mỗi lần dựng.
