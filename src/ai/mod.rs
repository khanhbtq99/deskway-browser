//! AI điều khiển trình duyệt: cầu nối mỏng giữa gói AI rời và các tab.
//!
//! Gói AI (bảng chat, vòng lặp, cách gọi từng hãng) không nằm trong Deskway: tải về khi người dùng bật, kiểm chữ ký,
//! chỉ sống khi bảng đang mở. Phần ở đây chỉ có việc phải do Deskway giữ: đọc trang, bấm, gõ, chuyển tab,
//! gửi yêu cầu kèm khoá API (khoá không bao giờ sang bảng AI), và mọi luật an toàn. AI hay trang web không bỏ qua
//! được luật nào, vì luật nằm ở đây chứ không nằm trong lời dặn AI.
//!
//! - `policy`: việc nào được làm ngay, việc nào phải hỏi, trang nào không bao giờ chạy.
//! - `engine`: một việc đang chạy: phạm vi trang, giới hạn bước và token, hỏi người dùng, từng thao tác.
//! - `net`: gửi yêu cầu tới địa chỉ AI đã đặt. `store`: cài đặt và khoá. `pack`: gói AI rời.
//! - `glue` (module con của `shell`): nối với CEF.

pub mod engine;
pub mod net;
pub mod pack;
pub mod policy;
pub mod store;
