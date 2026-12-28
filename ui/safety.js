// Phần an toàn dùng chung cho thanh bên (thẻ hỏi file tải về) và trang cài đặt (mục "An toàn").
// Lõi: src/safety.rs, src/guard.rs.
"use strict";

// Thẻ hỏi trước khi giữ một file. Nguy hiểm rõ ("high") thì nút chính là bỏ file.
function fileCard(p) {
  const keep = (cls, label) => `<button class="btn ${cls}" data-dl="keep" data-id="${p.id}">${label}</button>`;
  const drop = (cls) => `<button class="btn ${cls}" data-dl="discard" data-id="${p.id}">Bỏ file</button>`;
  return `<div class="card file" role="alertdialog" aria-label="File tải về cần bạn chọn">
    <div class="t" style="overflow-wrap:anywhere">${p.high ? "File này có thể gây hại" : `Giữ ${esc(p.name)}?`}</div>
    <div class="d">${p.high ? `<span style="color:var(--fg);overflow-wrap:anywhere">${esc(p.name)}</span><br>` : ""}${esc(p.why)}. Tải từ ${esc(p.origin || "không rõ nguồn")}</div>
    <div class="row">${p.high ? drop("primary") + keep("", "Vẫn giữ") : keep("primary", "Giữ file") + drop("")}</div></div>`;
}

const WARN_ICON = '<path d="M12 4 3 19.5h18z"/><path d="M12 10v4.5M12 17v.01"/>';

function safetyTime(sec) {
  const d = new Date(sec * 1000), now = new Date();
  const hm = d.toLocaleTimeString("vi-VN", { hour: "2-digit", minute: "2-digit", hour12: false });
  return d.toDateString() === now.toDateString() ? `${hm} hôm nay` : `${hm} ngày ${d.toLocaleDateString("vi-VN")}`;
}

function safetyStatus() {
  const x = (S && S.safety) || {};
  const n = (v) => `<span class="num">${Number(v || 0).toLocaleString("vi-VN")}</span>`;
  if (!x.count) {
    return x.busy ? "Đang tải lần đầu" : `Chưa có danh sách quốc tế${x.error ? `: ${esc(x.error)}` : ""}. Vẫn dùng được ${n(x.vn)} trang giả ở Việt Nam và cách nhận ra tên nhái`;
  }
  const old = Date.now() / 1000 - x.updated > 3 * 86400;
  return `${n(x.count)} tên miền, cập nhật lúc ${safetyTime(x.updated)}${old ? ". Danh sách đã cũ" : ""}${x.error ? `. Lần thử gần nhất lỗi: ${esc(x.error)}` : ""}`;
}

// Trong Calm Workspace dòng này nằm ở mục Tải xuống.
const SAFE_DL_ROW = () => row("Hỏi trước khi giữ file dễ gây hại", "Chương trình, file lệnh, lối tắt, ổ đĩa ảo, file Office có macro. File PDF, ảnh, tài liệu thường thì tải thẳng", sw("safe_downloads"));

function safetySection() {
  const sites = S.settings.safe_sites || [];
  const busy = S.safety && S.safety.busy;
  return sec("safety", "An toàn", "Deskway so địa chỉ với danh sách lưu trên máy này, không gửi trang bạn xem đi đâu.", `
    <div class="card">
      ${row("Cảnh báo trang lừa đảo, mã độc", "Hiện cảnh báo trước khi vào trang có trong danh sách, hoặc trang có địa chỉ nhái ngân hàng, cơ quan nhà nước", sw("safe_browsing"))}
      ${row("Danh sách trang xấu", safetyStatus(), `<button class="btn" data-open="safety_update" ${busy || !S.settings.safe_browsing ? "disabled" : ""}>${busy ? "Đang tải" : "Cập nhật ngay"}</button>`)}
      ${calm() ? "" : SAFE_DL_ROW()}
    </div>
    ${sites.length ? `<div class="card">${sites.map((h) => row(esc(h), "Bạn đã chọn không cảnh báo trang này", `<button class="btn quiet" data-set="${esc(JSON.stringify({ safe_sites: sites.filter((y) => y !== h) }))}">Cảnh báo lại</button>`)).join("")}</div>` : ""}
    <p class="note">Danh sách do dự án mở HaGeZi (GPL-3.0) và PhishFinder (MIT) tổng hợp, Deskway tải lại mỗi ngày. Không danh sách nào đủ hết trang lừa đảo, nên vẫn cần nhìn kỹ địa chỉ trước khi nhập mật khẩu, mã OTP.</p>`);
}
