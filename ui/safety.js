// Phần an toàn dùng chung cho thanh bên (thẻ hỏi file tải về) và trang cài đặt (mục "An toàn").
// Lõi: src/safety.rs, src/guard.rs.
"use strict";
// Hai trang chủ vẫn dùng safety.js độc lập cho đến khi chuyển sang T.
if (typeof T === "undefined") document.write('<script src="i18n.js"><\/script>');

// Thẻ hỏi trước khi giữ một file. Nguy hiểm rõ ("high") thì nút chính là bỏ file.
function fileCard(p) {
  const keep = (cls, label) => `<button class="btn ${cls}" data-dl="keep" data-id="${p.id}">${label}</button>`;
  const drop = (cls) => `<button class="btn ${cls}" data-dl="discard" data-id="${p.id}">${T("Bỏ file")}</button>`;
  return `<div class="card file" role="alertdialog" aria-label="${T("File tải về cần bạn chọn")}">
    <div class="t" style="overflow-wrap:anywhere">${p.high ? T("File này có thể gây hại") : T("Giữ {name}?", { name: esc(p.name) })}</div>
    <div class="d">${p.high ? `<span style="color:var(--fg);overflow-wrap:anywhere">${esc(p.name)}</span><br>` : ""}${esc(p.why)}. ${T("Tải từ {origin}", { origin: esc(p.origin || T("không rõ nguồn")) })}</div>
    <div class="row">${p.high ? drop("primary") + keep("", T("Vẫn giữ")) : keep("primary", T("Giữ file")) + drop("")}</div></div>`;
}

const WARN_ICON = '<path d="M12 4 3 19.5h18z"/><path d="M12 10v4.5M12 17v.01"/>';

function safetyTime(sec) {
  const d = new Date(sec * 1000), now = new Date();
  const hm = d.toLocaleTimeString(document.documentElement.lang, { hour: "2-digit", minute: "2-digit", hour12: false });
  return d.toDateString() === now.toDateString() ? T("{hm} hôm nay", { hm }) : T("{hm} ngày {date}", { hm, date: d.toLocaleDateString(document.documentElement.lang) });
}

function safetyStatus() {
  const x = (S && S.safety) || {};
  const n = (v) => `<span class="num">${Number(v || 0).toLocaleString(document.documentElement.lang)}</span>`;
  if (!x.count) {
    return x.busy ? T("Đang tải lần đầu") : T("Chưa có danh sách quốc tế{error}. Vẫn dùng được {n} trang giả ở Việt Nam và cách nhận ra tên nhái", { error: x.error ? `: ${esc(x.error)}` : "", n: n(x.vn) });
  }
  const old = Date.now() / 1000 - x.updated > 3 * 86400;
  return [
    T("{n} tên miền, cập nhật lúc {time}", { n: n(x.count), time: safetyTime(x.updated) }),
    old && T("Danh sách đã cũ"),
    x.error && T("Lần thử gần nhất lỗi: {error}", { error: esc(x.error) }),
  ].filter(Boolean).join(". ");
}

// Trong Calm Workspace dòng này nằm ở mục Tải xuống.
const SAFE_DL_ROW = () => row(T("Hỏi trước khi giữ file dễ gây hại"), T("Chương trình, file lệnh, lối tắt, ổ đĩa ảo, file Office có macro. File PDF, ảnh, tài liệu thường thì tải thẳng"), sw("safe_downloads"));

function safetySection() {
  const sites = S.settings.safe_sites || [];
  const busy = S.safety && S.safety.busy;
  return sec("safety", T("An toàn"), T("Deskway so địa chỉ với danh sách lưu trên máy này, không gửi trang bạn xem đi đâu."), `
    <div class="card">
      ${row(T("Cảnh báo trang lừa đảo, mã độc"), T("Hiện cảnh báo trước khi vào trang có trong danh sách, hoặc trang có địa chỉ nhái ngân hàng, cơ quan nhà nước"), sw("safe_browsing"))}
      ${row(T("Danh sách trang xấu"), safetyStatus(), `<button class="btn" data-open="safety_update" ${busy || !S.settings.safe_browsing ? "disabled" : ""}>${busy ? T("Đang tải") : T("Cập nhật ngay")}</button>`)}
      ${calm() ? "" : SAFE_DL_ROW()}
    </div>
    ${sites.length ? `<div class="card">${sites.map((h) => row(esc(h), T("Bạn đã chọn không cảnh báo trang này"), `<button class="btn quiet" data-set="${esc(JSON.stringify({ safe_sites: sites.filter((y) => y !== h) }))}">${T("Cảnh báo lại")}</button>`)).join("")}</div>` : ""}
    <p class="note">${T("Danh sách do dự án mở HaGeZi (GPL-3.0) và PhishFinder (MIT) tổng hợp, Deskway tải lại mỗi ngày. Không danh sách nào đủ hết trang lừa đảo, nên vẫn cần nhìn kỹ địa chỉ trước khi nhập mật khẩu, mã OTP.")}</p>`);
}
