// Trang cài đặt của Deskway. Nhận trạng thái từ vỏ Rust qua __dw.update(...) như thanh bên,
// gửi lệnh bằng deskway.send(JSON). Mở file này trong trình duyệt thường thì chạy chế độ xem thử.
"use strict";
const $ = (s) => document.querySelector(s);
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const native = window.deskway;
const num = (n) => `<span class="num">${esc(n)}</span>`;
function send(cmd) { if (native) native.send(JSON.stringify(cmd)); else demo(cmd); }

let S = null;
let ext = [];
let extLoaded = false;
const imp = { sources: [], scanned: false, busy: null, result: null };
const pw = { count: 0, msg: null };
let query = "";
let panelError = false;
// Chỉ thay mục có nội dung đổi; giữ DOM, focus và chữ đang nhập ở các mục còn lại.
const sectionMarkup = new Map();
// Bản nháp CSS sống qua những lần vỏ gửi trạng thái mới; chỉ giữ một chuỗi và một bộ hẹn giờ.
let cssDraft = null, cssSent = null, cssTimer = 0, restoringCss = false;
function saveCss() {
  clearTimeout(cssTimer); cssTimer = 0;
  if (cssDraft === null || cssDraft === cssSent) return;
  // Rust có thể chưa trả lại giá trị đã gửi trước đó.
  if (cssSent === null && cssDraft === (S.settings.ui_css || "")) { cssDraft = null; return; }
  cssSent = cssDraft;
  send({ cmd: "settings", patch: { ui_css: cssDraft } });
}

// Một danh sách cho cả cột điều hướng và nội dung, theo bố cục Calm Workspace.
// Giữ địa chỉ mục (#general, #memory, #adblock...) ở cả hai theme.
const SECTIONS = [
  ["general", T("Chung"), '<path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/>',
    generalSection],
  ["look", T("Giao diện"), '<circle cx="12" cy="12" r="8"/><path d="M12 4v16M12 8h6.9M12 12h8M12 16h6.9"/>',
    appearanceSection],
  ["memory", T("Tab và không gian"), '<rect x="4" y="6" width="16" height="12" rx="2"/><path d="M8 10v4M12 10v4M16 10v4"/>', memory],
  ["adblock", T("Riêng tư"), '<path d="M12 3 5 6v5c0 4.5 3 8 7 10 4-2 7-5.5 7-10V6z"/>', adblock],
  ["safety", T("An toàn"), '<path d="M12 4 3 19.5h18z"/><path d="M12 10v4.5M12 17v.01"/>', safetyDetails],
  ["passwords", T("Mật khẩu"), '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>', passwords],
  ["downloads", T("Tải xuống"), '<path d="M12 4v11M7 10l5 5 5-5M5 20h14"/>', downloadsSection],
  ["keys", T("Phím tắt"), '<rect x="3" y="6" width="18" height="12" rx="2"/><path d="M7 10h.01M11 10h.01M15 10h.01M7 14h10"/>', keys],
  ["panels", T("Bảng web bên cạnh"), '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M15 5v14"/>', panels],
  ["extensions", T("Tiện ích mở rộng"), '<path d="M9 4h4v3a2 2 0 1 0 4 0V4h3v6h-3a2 2 0 1 0 0 4h3v6h-6v-3a2 2 0 1 0-4 0v3H4v-6h3a2 2 0 1 0 0-4H4V4z"/>', extensions],
  ["import", T("Nhập dữ liệu"), '<path d="M4 12h11M10 7l5 5-5 5M20 5v14"/>', importSec],
  ["update", T("Cập nhật"), '<path d="M20 12a8 8 0 1 1-2.3-5.6L20 8.7"/><path d="M20 3.5v5.2h-5.2"/>', update],
];

window.__dw = new Proxy({
  update(state) { S = state; traceAt = Date.now(); render(); },
  extensions(list) { ext = list; extLoaded = true; render(); },
  importers(list) { imp.sources = list; imp.scanned = true; render(); },
  imported(r) { imp.busy = null; imp.result = r; render(); },
  passwords(sum, msg) {
    pw.count = sum.count;
    PasswordManager.update(sum);
    if (msg) pw.msg = { ok: !!msg.ok, text: msg.text, imported: !!msg.imported, pending: !!msg.pending };
    render();
  },
  passwordManager(request, result) { PasswordManager.receive(request, result); },
  passwordManagerVerified(request) { PasswordManager.verified(request); },
  toast(m) { toast(m); },
  glassPic(ok) { if (ownPicture.done) ownPicture.done(ok); },
}, { get: (o, k) => o[k] || (() => {}) });

// ---------------- Khối dựng ----------------

const sw = (k) => `<div class="setting-switch"><span aria-hidden="true">${S.settings[k] ? T("Đang bật") : T("Đang tắt")}</span><button class="switch ${S.settings[k] ? "on" : ""}" data-sw="${k}" role="switch" aria-labelledby="sw-label-${k}" aria-checked="${!!S.settings[k]}"></button></div>`;
const sel = (k, opts) => {
  const value = S.settings[k];
  // Gia tri cu hoac chinh tay khong co trong menu van phai hien dung, khong gia vo da chon mac dinh.
  const choices = value != null && !opts.some(([v]) => String(v) === String(value))
    ? [...opts, [value, T("Giá trị hiện tại: {value}", { value: esc(value) })]] : opts;
  return `<select data-sel="${k}">${choices.map(([v, l]) => `<option value="${esc(v)}" ${String(value) === String(v) ? "selected" : ""}>${l}</option>`).join("")}</select>`;
};
const seg = (k, opts) => `<div class="seg">${opts.map(([v, l]) => `<button class="${String(S.settings[k]) === String(v) ? "on" : ""}" data-seg="${k}" data-v="${v}" aria-pressed="${String(S.settings[k]) === String(v)}">${l}</button>`).join("")}</div>`;
const row = (title, help, control, searchTerms = "") => {
  const key = (control || "").match(/data-sw="([^"]+)"/)?.[1];
  return `<div class="row"${searchTerms ? ` data-search="${esc(searchTerms)}"` : ""}><div class="txt"><b${key ? ` id="sw-label-${esc(key)}"` : ""}>${title}</b>${help ? `<small>${help}</small>` : ""}</div>${control || ""}</div>`;
};
const sectionBody = (lead, body) => ({ lead, body });
// Mỗi nhóm giữ các control và lệnh có sẵn, không thêm cấu hình ngoài Settings.
const group = (title, help, body, defaults = null) => {
  const reset = defaults && Object.entries(defaults).some(([k, v]) => S.settings[k] !== v);
  return `<div class="setting-group"><div class="group-head"><div><h3>${title}</h3>${help ? `<p>${help}</p>` : ""}</div>
    ${defaults ? `<button type="button" class="btn quiet group-reset" data-set="${esc(JSON.stringify(defaults))}" aria-label="${esc(T("Về mặc định: {group}", { group: title }))}"${reset ? "" : " disabled"}>${T("Về mặc định")}</button>` : ""}</div>${body}</div>`;
};
const fallbackLeads = {
  passwords: () => T("Quản lý mật khẩu đã lưu và cách Deskway điền hoặc hỏi lưu khi đăng nhập. Mật khẩu nhập từ tệp CSV được xử lý riêng."),
  import: () => T("Chuyển dữ liệu từ hồ sơ trình duyệt khác trên máy. Kiểm tra danh sách hỗ trợ trước khi nhập."),
  update: () => T("Kiểm tra phiên bản đang dùng, chọn kênh phù hợp và xem tiến độ cập nhật."),
};

const sec = (id, title, lead, body) => `<section id="${id}"><h2>${title}</h2>${lead ? `<p class="lead">${lead}</p>` : ""}${body}</section>`;

// Chọn theme: hai ô có hình thu nhỏ. Tên và mô tả lấy từ look.js.
function lookRow() {
  const now = lookOf(S.settings.look);
  return `<div class="row looks"><div class="txt"><b>${T("Theme")}</b><small>${T("Đổi ngay ở mọi cửa sổ. Sáng hay tối chọn riêng, theme nào cũng có cả hai")}</small></div>
    <div class="look-grid" role="radiogroup" aria-label="Theme">${LOOKS.map(([id, name, help]) => `<button class="look ${id}${id === now ? " on" : ""}" role="radio" aria-checked="${id === now}" data-look-pick="${id}">
      <span class="lp" aria-hidden="true"><span class="ls"><i class="b"></i><i class="h"></i><i class="t on"></i><i class="t"></i><i class="t z"></i><i class="r"></i></span><span class="lw"></span></span>
      <b>${name}</b><small>${T(help)}</small></button>`).join("")}</div></div>`;
}

// Ảnh nền của Liquid Glass: ba ảnh có sẵn và một ảnh của người dùng. Chỉ hiện khi đang chọn theme đó.
let picBusy = false;
function picRow() {
  const st = S.settings, mode = document.documentElement.dataset.theme === "light" ? "light" : "dark", own = st.glass_own;
  // Ảnh nền là một cài đặt chung: đang ở không gian riêng tư thì chỉ chọn trong các ảnh đã có, không thêm hay xoá gì trên máy.
  const hush = !!(S.space && S.space.profile === "private");
  const now = st.glass_pic === "own" && own ? "own" : GLASS_PICS.some(([id]) => id === st.glass_pic) ? st.glass_pic : GLASS_PICS[0][0];
  const tile = (id, name, help, pic, cls = "") => `<button type="button" class="${cls}${id === now ? " on" : ""}" role="radio" aria-checked="${id === now}" data-pic="${id}" ${picBusy || (hush && id === "own" && !own) ? "disabled" : ""}>
      <span class="im"${pic ? ` style="background-image:url('${pic}')"` : ""}>${pic ? "" : '<svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg>'}</span><b>${name}</b><small>${help}</small></button>`;
  return `<div class="row pic-row"><div class="txt"><b>${T("Ảnh nền")}</b><small>${T("Ảnh sáng hay rối quá sẽ tự dịu bớt để chữ dễ đọc")}</small></div>
    <div class="pics" role="radiogroup" aria-label="${esc(T("Ảnh nền"))}">${GLASS_PICS.map(([id, name]) => tile(id, T(name), T("Có bản sáng và tối"), `pics/${id}-${mode}.webp`)).join("")}
      ${tile("own", T("Ảnh của bạn"), picBusy ? T("Đang chuẩn bị ảnh…") : own ? T("Chỉ nằm trên máy này") : T("Chọn từ máy này"), own ? `pics/own-nho.jpg?${own}` : "", "own")}</div>
    ${hush ? `<div class="pic-acts"><small>${T("Muốn thêm hay bỏ ảnh của bạn, mở Cài đặt ở không gian thường")}</small></div>` : own ? `<div class="pic-acts"><button class="btn quiet" data-pic-do="pick" ${picBusy ? "disabled" : ""}>${T("Chọn ảnh khác")}</button><button class="btn quiet" data-pic-do="remove" ${picBusy ? "disabled" : ""}>${T("Bỏ ảnh này")}</button></div>` : ""}
    <input type="file" id="pic-file" accept="image/jpeg,image/png,image/webp,image/avif,image/gif,image/bmp" hidden></div>`;
}
/// Thu ảnh về cỡ màn hình, nén lại (mất luôn vị trí chụp, tên máy ảnh) rồi gửi từng khúc cho Deskway cất trong hồ sơ.
async function ownPicture(file) {
  if (picBusy) return;
  if (!/^image\/(jpeg|png|webp|avif|gif|bmp)$/.test(file.type)) return toast(T("Chỉ nhận ảnh JPG, PNG, WebP, AVIF, GIF hoặc BMP"));
  if (file.size > 40e6) return toast(T("Ảnh quá nặng, hãy chọn ảnh dưới 40 MB"));
  const say = (m) => Object.assign(new Error(m), { say: m });
  picBusy = true; render();
  const url = URL.createObjectURL(file);
  try {
    // Xem cỡ ảnh trước khi giải mã cả tấm: ảnh khổng lồ không được làm trang phình ra.
    const im = new Image(); im.src = url;
    await new Promise((ok, no) => { im.onload = ok; im.onerror = no; });
    const w = im.naturalWidth, h = im.naturalHeight;
    if (w * h > 64e6) throw say(T("Ảnh quá lớn, hãy chọn ảnh dưới 64 triệu điểm ảnh"));
    if (w < 400 || h < 250) throw say(T("Ảnh quá nhỏ, phóng ra cả cửa sổ sẽ bị mờ"));
    // Ảnh dọc hay ảnh quá dài: lấy phần giữa, vì phủ kín cửa sổ cũng chỉ thấy phần đó.
    const cw = Math.min(w, Math.round(h * 2.4)), ch = Math.min(h, Math.round(cw / 1.2));
    const need = Math.max(screen.width * devicePixelRatio / cw, screen.height * devicePixelRatio / ch), k = Math.min(1, need, 2560 / cw);
    const cv = document.createElement("canvas"); cv.width = Math.round(cw * k); cv.height = Math.round(ch * k);
    const g = cv.getContext("2d", { alpha: false }), bmp = await createImageBitmap(file, Math.round((w - cw) / 2), Math.round((h - ch) / 2), cw, ch, { resizeWidth: cv.width, resizeHeight: cv.height, resizeQuality: "high" });
    g.fillStyle = "#fff"; g.fillRect(0, 0, cv.width, cv.height); g.drawImage(bmp, 0, 0); bmp.close();
    let blob = null;
    for (const q of [.88, .74, .55]) { blob = await new Promise((ok) => cv.toBlob(ok, "image/jpeg", q)); if (blob && blob.size < 5e6) break; }
    cv.width = cv.height = 1;
    const b64 = await new Promise((ok, no) => { const r = new FileReader(); r.onload = () => ok(r.result.split(",")[1]); r.onerror = no; r.readAsDataURL(blob); });
    const size = 48 * 1024, total = Math.ceil(b64.length / size);
    const done = new Promise((ok) => { ownPicture.done = ok; setTimeout(() => ok(false), 20000); });
    for (let i = 0; i < total; i++) send({ cmd: "glass_picture", seq: i, total, data: b64.slice(i * size, (i + 1) * size) });
    if (!await done) throw say(T("Không cất được ảnh, hãy thử lại"));
  } catch (e) {
    toast(e && e.say ? e.say : T("Không đọc được ảnh này, hãy thử ảnh khác"));
  } finally { URL.revokeObjectURL(url); picBusy = false; render(); }
}

// Chẩn đoán cuộn và trackpad: ghi tin chuột của Windows trong 3 phút, không cần mở lại Deskway.
let traceAt = 0;
function traceRow() {
  const t = S.trace;
  const left = t && t.on ? Math.max(0, t.left - Math.round((Date.now() - traceAt) / 1000)) : 0;
  const desc = t && t.on
    ? T("Đang ghi, còn {s} giây. Cuộn trackpad như lúc bị lỗi, rồi bấm Dừng hoặc đợi hết giờ", { s: left })
    : t && t.exists
      ? T("Đã ghi xong tệp {file}. Bấm Mở thư mục rồi gửi tệp này", { file: esc(t.file || "") })
      : t && t.file
        ? T("Không thấy tệp {file} trong thư mục hồ sơ", { file: esc(t.file) })
        : T("Ghi cách Windows gửi thao tác chuột, bánh xe và trackpad trong 3 phút để tìm lỗi cuộn. Không ghi địa chỉ trang, tiêu đề hay phím gõ");
  const btns = (t && t.on
    ? `<button class="btn" data-open="trace_input_stop">${T("Dừng")}</button>`
    : `<button class="btn primary" data-open="trace_input_start">${T("Ghi 3 phút")}</button>`)
    + (t && t.file ? ` <button class="btn" data-open="trace_input_reveal">${T("Mở thư mục")}</button>` : "");
  return row(T("Ghi lỗi cuộn trackpad"), desc, btns);
}
setInterval(() => { if (S && S.trace && S.trace.on && document.visibilityState === "visible") render(); }, 1000);

function rows() {
  const st = S.settings;
  // Hồ sơ cũ có thể bật cả hai: hiện theo cách Rust đang chọn (ưu tiên tự ẩn).
  const mode = st.compact ? "compact" : st.sidebar_icons ? "icons" : "full";
  const sidebarModes = [["full", T("Đầy đủ")], ["icons", T("Chỉ biểu tượng")], ["compact", T("Tự ẩn")]];
  const modeControl = `<div class="seg sidebar-mode" role="group" aria-label="${esc(T("Chế độ thanh bên"))}">${sidebarModes.map(([v, label]) =>
    `<button type="button" class="${mode === v ? "on" : ""}" data-sidebar-mode="${v}" aria-pressed="${mode === v}">${label}</button>`).join("")}</div>`;
  const db = S.defaultBrowser || {};
  const dbRow = row(T("Trình duyệt mặc định"), db.is_default ? T("Deskway đang là trình duyệt mặc định của Windows") : T("Liên kết từ Zalo, Outlook, Word sẽ mở trong Deskway. Windows sẽ hỏi bạn chọn Deskway"),
    db.is_default ? `<span class="tag">${T("Đang dùng")}</span>` : `<button class="btn" data-open="default_browser">${T("Đặt làm mặc định")}</button>`);
  // Mỗi dòng có tên để danh sách mục chung gom theo việc muốn làm.
  return {
    db: dbRow,
    language: row(T("Ngôn ngữ"), T("Đổi ngôn ngữ cần khởi động lại Deskway"), sel("language", [["vi", T("Tiếng Việt")], ["en", "English"]])),
    look: lookRow(),
    pic: lookOf(st.look) === "glass" ? picRow() : "",
    theme: row(T("Sáng hay tối"), T("Theo Windows sẽ tự đổi sáng tối cùng hệ thống"), seg("theme", [["auto", T("Theo Windows")], ["dark", T("Tối")], ["light", T("Sáng")]])),
    bar_top: row(T("Thanh địa chỉ"), T("Trên trang như trình duyệt thường thì thanh bên chỉ còn tab. Đổi ngay, không cần mở lại"), seg("bar_top", [["false", T("Trong thanh bên")], ["true", T("Trên trang")]])),
    search: row(T("Công cụ tìm kiếm"), T("Dùng khi gõ chữ không phải địa chỉ ở thanh lệnh"), sel("search", [["google", "Google"], ["coccoc", T("Cốc Cốc")], ["duckduckgo", "DuckDuckGo"], ["bing", "Bing"]])),
    suggest: row(T("Gợi ý tìm kiếm"), T("Khi gõ ở thanh lệnh, chữ đang gõ được gửi cho công cụ tìm kiếm để lấy gợi ý (không gửi ở không gian riêng tư)"), sw("search_suggestions")),
    restore: row(T("Mở lại các tab lần trước"), T("Tab mở lại ở trạng thái ngủ, bấm vào mới tải"), sw("restore_session")),
    login: row(T("Mở cùng Windows"), T("Deskway tự mở khi bạn đăng nhập Windows"), sw("launch_on_login")),
    floating: row(T("Thanh lệnh nổi giữa màn hình"), T("Khi thanh bên thu gọn và thanh địa chỉ nằm trong thanh bên, Ctrl+L và Ctrl+T mở ô lệnh ở giữa. Nếu thanh địa chỉ nằm trên trang, công tắc này không thay đổi cách mở ô lệnh."), sw("floating_bar")),
    ctrl_tab: row(T("Ctrl+Tab theo lần dùng gần nhất"), T("Giữ Ctrl bấm Tab nhiều lần để lùi dần về các tab vừa dùng, thay vì theo thứ tự danh sách"), sw("ctrl_tab_recent")),
    close_back: row(T("Lùi hết trang thì đóng tab"), T("Tab mở từ một liên kết: bấm Lùi khi không còn trang trước thì đóng tab và quay về tab cũ"), sw("close_on_back")),
    right: row(T("Thanh bên bên phải"), T("Đặt thanh bên ở mép phải cửa sổ"), sw("sidebar_right")),
    css: row(T("Tự chỉnh giao diện (CSS)"), T("Như mod giao diện của Zen: CSS này áp lên thanh bên, ví dụ <code>.tab { border-radius: 0 }</code>. Xoá hết để về như cũ"), "") +
      `<textarea class="ui-css" data-uicss spellcheck="false" placeholder=".tab.active { background: #2a2a30 }">${esc(st.ui_css || "")}</textarea>`,
    history_swipe: row(T("Vuốt hai ngón để chuyển trang"), T("Vuốt ngang ở vùng trang không cuộn ngang để quay lại hoặc tiến tới"), sw("history_swipe")),
    glance_key: row(T("Phím xem nhanh liên kết"), T("Giữ phím này rồi bấm liên kết để xem trong khung nổi. Shift+bấm luôn dùng được"), seg("glance_key", [["shift", "Shift"], ["alt", "Alt"], ["ctrl", "Ctrl"]]), "Glance"),
    pinned_glance: row(T("Liên kết từ tab ghim mở bằng Glance"), T("Bấm liên kết ra trang khác trong tab ghim (như Gmail) thì xem trong khung nổi, tab ghim giữ nguyên"), sw("pinned_glance")),
    little: row(T("Liên kết từ ứng dụng khác mở ở cửa sổ nhỏ"), T("Bấm liên kết trong Zalo, Word, email... thì mở cửa sổ nhỏ riêng như Little Zen; đóng là xong, cửa sổ chính để yên"), sw("little_window")),
    sidebarMode: row(T("Chế độ thanh bên"), T("Chỉ biểu tượng và Tự ẩn: rê chuột vào mép cửa sổ để hiện đầy đủ. Ctrl+Shift+S bật hoặc tắt Tự ẩn."), modeControl),
    fold: row(T("Thu thanh bên khi chia màn hình hẹp"), T("Hai trang cạnh nhau mà mỗi trang dưới 600 px thì thanh bên tạm còn cột biểu tượng, hết chia thì trở lại"), sw("split_fold")),
    pip: row(T("Video tự nổi khi rời tab"), T("Đang xem video mà chuyển tab thì video nổi ở góc màn hình; quay lại tab thì thu về"), sw("auto_pip")),
    width: row(T("Độ rộng thanh bên"), T("Kéo mép phải thanh bên để chỉnh. Đang là {n} px", { n: num(st.sidebar_width) }), `<button class="btn quiet" data-set='{"sidebar_width":264}'>${T("Về mặc định")}</button>`),
  };
}
const card = (list) => `<div class="card">${list.join("")}</div>`;
function generalSection(r) {
  return sectionBody(T("Điều chỉnh cách Deskway mở, nhận liên kết, tìm trang và hiển thị ngôn ngữ."), [
    group(T("Khởi động và liên kết hệ thống"), T("Áp dụng cho Windows và cách mở Deskway."), card([r.db, r.login, r.little])),
    group(T("Ngôn ngữ và tìm kiếm"), T("Công cụ tìm kiếm dùng cho chữ nhập ở thanh địa chỉ; ngôn ngữ mới áp dụng sau khi khởi động lại."), card([r.language, r.search])),
    group(T("Dịch ngoại tuyến"), T("Mô hình dịch lưu trên máy; khi cần dịch mà chưa có mô hình, Deskway sẽ hỏi tải."), card([
      row(T("Mô hình dịch trên máy"), T("Xoá mô hình đã tải. Lần dịch sau sẽ hỏi tải lại."), `<button class="btn quiet" data-open="translate_clear">${T("Xoá mô hình dịch")}</button>`),
    ])),
  ].join(""));
}

function appearanceSection(r) {
  return sectionBody(T("Chọn phong cách, sáng tối và cách sắp xếp thanh bên. Các thay đổi này không xoá tab hoặc dữ liệu trang."), [
    group(T("Phong cách và màu sắc"), T("Đặt lại sẽ chọn Frost và theo chế độ sáng tối của Windows."), card([r.look, r.pic, r.theme].filter(Boolean)), { look: "frost", theme: "auto" }),
    group(T("Bố cục thanh bên"), T("Đặt lại sẽ dùng thanh bên trái, đầy đủ, rộng 264 px và tự thu khi chia màn hình hẹp."), card([r.right, r.sidebarMode, r.width, r.fold]),
      { sidebar_right: false, compact: false, sidebar_icons: false, sidebar_width: 264, split_fold: true }),
    group(T("Địa chỉ và thanh lệnh"), T("Đặt lại sẽ đưa thanh địa chỉ về thanh bên và bật tuỳ chọn thanh lệnh nổi."), card([r.bar_top, r.floating]), { bar_top: false, floating_bar: true }),
    group(T("Tuỳ chỉnh nâng cao"), T("CSS tự viết có thể làm thay đổi hoặc che mất nút. Xoá nội dung CSS để trở về giao diện gốc."), card([r.css])),
  ].join(""));
}

function safetyDetails(r) {
  const x = safetySection(r);
  const n = (S.settings.safe_sites || []).length;
  return sectionBody(x.lead, group(T("Cảnh báo và ngoại lệ"), T("{n} trang không hiện cảnh báo theo lựa chọn của bạn. Có thể bật lại cảnh báo từng trang bên dưới.", { n: num(n) }), x.body));
}


function downloadsSection() {
  const st = S.settings;
  const folder = st.download_dir || S.systemDownloadDir || T("Tải xuống của hệ thống");
  const folderHelp = esc(folder) + (st.download_dir && S.downloadDirUnavailable ? `<br><span role="status">${T("Thư mục này hiện không dùng được.")}</span>` : "");
  return sectionBody(T("Xem nơi lưu tệp và chọn có hỏi vị trí ở mỗi lượt tải hay không. Cảnh báo tệp nguy hiểm không phụ thuộc vị trí lưu."), group(T("Vị trí lưu tệp"), T("Thư mục này cũng dùng để lưu ảnh chụp trang."), card([
    row(T("Thư mục lưu mặc định"), folderHelp, `<div class="download-dir-actions"><button class="btn" data-open="download_choose_directory">${T("Đổi…")}</button><button class="btn quiet" data-open="download_reset_directory"${st.download_dir ? "" : " disabled"}>${T("Về mặc định")}</button></div>`),
    row(T("Hỏi chỗ lưu mỗi lần tải"), T("Nếu tắt, file tải xuống tự lưu vào thư mục trên. Ảnh chụp luôn lưu ở đó."), sw("download_ask")),
  ])) + group(T("Bảo vệ khi tải tệp"), T("Deskway hỏi trước khi giữ một số loại tệp có thể thực thi mã."), card([SAFE_DL_ROW()])));
}

function memory(r) {
  const s = S.stats || { tabs: 0, awake: 0, cold: 0 };
  const sleeping = Math.max(0, s.tabs - s.awake), awake = Math.max(0, s.awake - (s.cold || 0));
  const pct = (n) => (s.tabs ? (n / s.tabs) * 100 : 0).toFixed(1);
  return sectionBody(T("Deskway giữ mỗi tab ở một trong ba trạng thái: đang chạy, nén (dừng và nén bộ nhớ, bấm lại chạy tiếp ngay) và ngủ (đóng hẳn, bấm vào mới tải lại)."), `
    ${group(T("Trạng thái tab hiện tại"), T("Số tab của phiên đang chạy, không phải tổng RAM của Windows."), `<div class="card"><div class="row" style="display:block">
      <div class="txt"><b>${T("{n} tab đang có", { n: num(s.tabs) })}</b></div>
      <div class="meter"><i class="a" style="width:${pct(awake)}%"></i><i class="c" style="width:${pct(s.cold || 0)}%"></i></div>
      <div class="legend"><span class="a">${T("Đang chạy {n}", { n: num(awake) })}</span><span class="c">${T("Đã nén {n}", { n: num(s.cold || 0) })}</span><span>${T("Đang ngủ {n}", { n: num(sleeping) })}</span></div>
    </div></div>`)}
    ${group(T("Giới hạn và vòng đời tab"), T("Đặt lại sẽ nén sau 30 giây, ngủ sau 30 phút, giới hạn 8 tab, tắt tự lưu trữ, dùng chế độ cân bằng và hiện chỉ báo RAM. Tab ẩn có thể ngủ ngay khi vượt giới hạn."), `<div class="card">
      ${row(T("Nén tab ẩn sau"), T("Tab ẩn đủ lâu được xả bộ nhớ đệm, đóng băng và nén; khác tab ngủ, khi quay lại không cần tải lại trang."), sel("cold_seconds", [[10, T("10 giây")], [30, T("30 giây")], [120, T("2 phút")], [600, T("10 phút")], [0, T("Tắt")]]))}
      ${calm() ? row(T("Dòng RAM ở chân thanh bên"), T("RAM các tab đang giữ và số tab đang ngủ. Bấm vào để xem từng tab"), sw("tab_temps"))
        : row(T("Tab nóng lạnh"), T("Chấm cam cho tab đang dùng, nhạt dần khi để yên, lớp băng cho tab ngủ; dải RAM ở chân thanh bên"), sw("tab_temps"))}
      ${row(T("Cho tab ngủ sau"), T("Tab ngủ không còn tiến trình riêng; bấm vào sẽ tải lại trang. Dữ liệu chưa lưu trong trang có thể mất."), sel("sleep_minutes", [[5, T("5 phút")], [15, T("15 phút")], [30, T("30 phút")], [60, T("1 giờ")], [240, T("4 giờ")], [0, T("Không bao giờ")]]))}
      ${row(T("Số tab chạy cùng lúc"), T("Vượt giới hạn thì tab lâu không dùng nhất có thể ngủ trước. Tab đang xem, được giữ thức hoặc phát nhạc không bị chọn."), sel("max_awake", [[3, T("3 tab")], [5, T("5 tab")], [8, T("8 tab")], [12, T("12 tab")], [0, T("Không giới hạn")]]))}
      ${row(T("Tự lưu trữ tab lâu không dùng"), T("Tab không ghim, không được giữ thức và không đang xem sẽ được lưu trữ khi đủ lâu. Tìm lại bằng thanh lệnh. Đang lưu trữ {n} tab.", { n: num(S.archived || 0) }), sel("archive_hours", [[0, T("Tắt")], [12, T("12 giờ")], [24, T("1 ngày")], [168, T("7 ngày")], [720, T("30 ngày")]]))}
      ${row(T("Chế độ bộ nhớ"), T("Tiết kiệm dùng chế độ máy ít RAM của Chromium, bao gồm bộ nhớ đệm nhỏ hơn. Cần mở lại Deskway."), sel("memory_mode", [["balanced", T("Cân bằng")], ["saver", T("Tiết kiệm")]]))}
    </div>`, { cold_seconds: 30, sleep_minutes: 30, max_awake: 8, archive_hours: 0, memory_mode: "balanced", tab_temps: true })}
    ${group(T("Phiên làm việc và điều hướng"), T("Khôi phục tab cũ, đổi tab và cách quay lại hoặc tiến tới trong lịch sử."), card([r.restore, r.ctrl_tab, r.close_back, r.history_swipe]))}
    ${group(T("Glance và video"), T("Xem liên kết trong khung Glance (không cần giữ một tab mới) và video nổi nếu trang cho phép."), card([r.glance_key, r.pinned_glance, r.pip]))}`);
}

function adblock(r) {
  const st = S.settings;
  const allowed = st.allow_sites || [];
  const zapped = Object.entries(st.zapped || {});
  // Số đếm đổi liên tục khi trang tải quảng cáo: chỉ điền chữ số vào chỗ riêng sau khi dựng,
  // để mục này không bị dựng lại (dựng lại giữa lúc bấm làm cú bấm công tắc không ăn).
  return sectionBody(T("Đã chặn {n} yêu cầu quảng cáo và theo dõi từ lúc mở Deskway.", { n: '<span data-adcount></span>' }), `
    ${group(T("Chặn quảng cáo và video"), T("Có thể tắt chặn quảng cáo cho từng trang. SponsorBlock dùng dịch vụ cộng đồng riêng."), `<div class="card">
      ${row(T("Chặn quảng cáo và theo dõi"), T("Danh sách EasyList, EasyPrivacy, uBlock và ABPVN cho trang Việt"), sw("adblock"))}
      ${row(T("SponsorBlock trên YouTube"), T("Tự bỏ qua đoạn tài trợ, tự quảng cáo và lời kêu gọi đăng ký, theo dữ liệu cộng đồng sponsor.ajay.app"), sw("sponsorblock"))}
    </div>`)}
    ${group(T("Gợi ý và quyền riêng tư"), T("Bạn có thể tắt gợi ý trên mạng. Gợi ý từ tab, dấu trang, mục lưu trữ và lịch sử trên máy vẫn dùng được."), card([r.suggest]))}
    ${group(T("Ngoại lệ chặn quảng cáo"), T("{n} trang đang được cho phép, không bị chặn quảng cáo.", { n: num(allowed.length) }), allowed.length ? `<div class="card">${allowed.map((h, i) => row(esc(h), T("Đang tắt chặn quảng cáo"), `<button class="btn quiet" data-allow-rm="${i}">${T("Bật lại")}</button>`)).join("")}</div>` : card([row(T("Không có ngoại lệ chặn quảng cáo"), "", "")]))}
    ${group(T("Phần tử đã tự ẩn"), T("{n} trang có phần tử được ẩn thủ công.", { n: num(zapped.length) }), zapped.length ? `<div class="card">${zapped.map(([h, l]) => row(esc(h), T("{n} phần tử đã ẩn", { n: num(l.length) }), `<button class="btn quiet" data-unzap="${esc(h)}">${T("Hiện lại")}</button>`)).join("")}</div>` : card([row(T("Chưa ẩn phần tử nào"), "", "")]))}
    <p class="note">${T("Bấm chuột phải lên trang và chọn <b>Ẩn phần tử trên trang</b> để tự ẩn quảng cáo còn sót.")}</p>`);
}

function passwords() {
  const st = S.settings;
  const never = st.never_save_passwords || [];
  let h = `<div class="card">${row(T("Trình quản lý mật khẩu"), T("{n} tài khoản đã lưu", { n: num(pw.count) }), `<button class="btn primary" data-pw="manager">${T("Mở trình quản lý")}</button>`)}</div><div class="card">
    ${row(T("Tự điền khi đăng nhập"), pw.count ? T("{n} mật khẩu đã lưu, mã hoá theo tài khoản Windows này. Chỉ điền ở trang https đúng tên miền", { n: num(pw.count) }) : T("Chưa có mật khẩu nào"), sw("autofill_passwords"))}
    ${row(T("Hỏi lưu mật khẩu khi đăng nhập"), never.length ? T("Không hỏi ở {sites}", { sites: never.map(esc).join(", ") }) : T("Đăng nhập một trang https thì thanh bên hỏi có lưu không"), sw("offer_save_passwords"))}
    ${row(T("Nhập từ file CSV"), T("File do Opera, Chrome, Edge, Brave, Firefox, Zen hoặc Bitwarden xuất ra"), `<button class="btn primary" data-pw="pick">${T("Chọn file…")}</button><input type="file" id="pw-file" accept=".csv,text/csv" hidden>`)}
  </div>`;
  if (never.length) h += card(never.map((host) => row(esc(host), T("Không hỏi lưu mật khẩu ở trang này"), `<button class="btn quiet" data-pw-ask="${esc(host)}">${T("Hỏi lại")}</button>`)));
  if (pw.msg?.pending) h += `<div class="card">${row(T("Đang nhập mật khẩu…"), T("Nếu thay mật khẩu đã lưu, Windows Hello sẽ hỏi xác nhận."), `<button class="btn" data-pw="cancel-import">${T("Huỷ")}</button>`)}</div>`;
  else if (pw.msg) h += `<div class="card"><div class="row"><div class="part ${pw.msg.ok ? "ok" : "no"}"><i>${pw.msg.ok ? "✓" : "✕"}</i><div><b>${esc(pw.msg.text)}</b>${pw.msg.ok && pw.msg.imported ? T("<small>Giờ hãy xoá file CSV, cả trong Thùng rác, vì nó chứa mật khẩu ở dạng chữ thường</small>") : ""}</div></div></div></div>`;
  h += `<p class="note">${T("<b>Lấy mật khẩu từ Opera One:</b> mở Cài đặt của Opera, vào Nâng cao › Quyền riêng tư và bảo mật › Mật khẩu, bấm dấu ⋮ cạnh “Mật khẩu đã lưu”, chọn Xuất mật khẩu. Deskway không đọc thẳng mật khẩu của trình duyệt khác vì chúng được mã hoá riêng.")}</p>`;
  return sectionBody("", h);
}

function importSec() {
  const CAN = [T("Tab đang mở, tab ghim và đảo tab của Opera, Chrome, Edge, Brave, Cốc Cốc"), T("Không gian và thư mục của Arc và Zen, thành đảo tab"), T("Dấu trang, cả Speed Dial của Opera"), T("Lịch sử các trang hay vào"), T("Danh sách tiện ích, bấm để cài lại")];
  const CANNOT = [T("Mật khẩu đọc thẳng: dùng file CSV ở mục Mật khẩu"), T("Cookie và phiên đăng nhập: cần đăng nhập lại"), T("Workspaces của Opera: tab vẫn sang, gom theo cửa sổ"), T("Cài đặt riêng của trình duyệt cũ")];
  let h = group(T("Dữ liệu có thể chuyển"), "", `<div class="card"><div class="cols"><div><h3>${T("Nhập được")}</h3><ul>${CAN.map((x) => `<li>${x}</li>`).join("")}</ul></div><div><h3>${T("Chưa nhập được")}</h3><ul>${CANNOT.map((x) => `<li>${x}</li>`).join("")}</ul></div></div></div>`);
  let sources = "";
  if (!imp.scanned) sources += `<div class="card">${row(T("Tìm trình duyệt trên máy"), T("Opera One, Opera GX, Arc, Zen, Chrome, Edge, Brave, Vivaldi, Cốc Cốc. Không sửa gì ở trình duyệt cũ"), `<button class="btn primary" data-imp="scan">${T("Tìm")}</button>`)}</div>`;
  else if (!imp.sources.length) sources += `<div class="card">${row(T("Không thấy trình duyệt nào khác trên máy"), "", `<button class="btn" data-imp="scan">${T("Tìm lại")}</button>`)}</div>`;
  else sources += `<div class="card">${imp.sources.map((s) => row(esc(s.name), esc(s.path), `<button class="btn ${imp.busy === s.id ? "" : "primary"}" data-imp="${esc(s.id)}">${imp.busy === s.id ? T("Đang nhập…") : T("Nhập")}</button>`)).join("")}</div>`;
  h += group(T("Hồ sơ trình duyệt trên máy"), !imp.scanned ? T("Chưa tìm trên máy") : T("Đã tìm thấy {n} hồ sơ", { n: num(imp.sources.length) }), sources);
  const r = imp.result;
  if (r) {
    const s = r.summary;
    h += group(T("Kết quả lần nhập gần nhất"), "", `<div class="card"><div class="row" style="display:block"><div class="txt"><b>${T("Đã nhập từ {source}", { source: esc(r.source) })}</b><small>${T("Thêm {spaces} không gian, {tabs} tab đang ngủ, {islands} đảo, {bookmarks} dấu trang và {history} mục lịch sử mới", { spaces: num(s.spaces), tabs: num(s.tabs), islands: num(s.islands), bookmarks: num(s.bookmarks), history: num(s.history) })}</small></div></div>
      ${(r.report || []).map((p) => `<div class="row"><div class="part ${p.ok ? "ok" : "no"}"><i>${p.ok ? "✓" : "✕"}</i><div><b>${esc(p.what)}</b><small>${esc(p.detail)}</small></div></div></div>`).join("")}
      ${(r.notes || []).map((n) => `<div class="row"><div class="txt"><small>${esc(n)}</small></div></div>`).join("")}</div>`);
    if (r.extensions && r.extensions.length) {
      h += group(T("Tiện ích có thể cài lại"), "", `<div class="card">${r.extensions.map((x) => row(esc(x.name), x.store_url ? T("Tiện ích Chrome") : T("Tiện ích Firefox, tìm bản Chrome cùng tên"), x.store_url ? `<button class="btn" data-ext="${esc(x.store_url)}">${T("Cài lại")}</button>` : "")).join("")}</div>`);
    }
  }
  return sectionBody("", h);
}

function panels() {
  const list = S.settings.panels || [];
  return sectionBody(T("Mở trang web từ thanh bên mà không cần thêm tab. Bảng được tải khi mở lần đầu. Có {n} bảng đã thiết lập.", { n: num(list.length) }), `<div class="card">
    ${list.map((p, i) => row(esc(p.name), esc(p.url) + (calm() ? `<br>${p.pinned ? T("Đã chọn ghim bảng khi đủ chỗ") : T("Mở bảng dạng nổi")}` : ""), `<button class="btn quiet" data-panel-rm="${i}">${T("Bỏ")}</button>`)).join("")}
    <div class="row panel-add"><input class="input" id="pn-url" aria-label="${esc(T("Địa chỉ, ví dụ web.whatsapp.com"))}" aria-describedby="pn-error" aria-invalid="${panelError}" placeholder="${esc(T("Địa chỉ, ví dụ web.whatsapp.com"))}"><button class="btn" data-panel-add>${T("Thêm")}</button><p id="pn-error" role="alert"${panelError ? "" : " hidden"}>${T("Nhập địa chỉ web HTTP hoặc HTTPS có tên miền hoặc địa chỉ IP hợp lệ, ví dụ https://web.whatsapp.com.")}</p></div>
  </div>`);
}

function extensions() {
  const on = ext.filter(x => x.enabled !== false);
  const off = ext.filter(x => x.enabled === false);
  const summary = !extLoaded ? T("Đang đọc danh sách tiện ích…")
    : T("{count} đang bật · {pinned} đã ghim", { count: num(on.length), pinned: num(on.filter(x => x.pinned).length) });
  const item = (x) => row(esc(x.name && x.name !== x.id ? x.name : T("Tiện ích không rõ tên")),
    x.enabled === false ? T("Đang tắt") : x.pinned ? T("Đang bật và đã ghim") : T("Đang bật"),
    x.enabled !== false && x.popup ? `<button class="btn quiet" data-popup="${esc(x.id)}">${T("Bảng điều khiển")}</button>` : "");
  return sectionBody(T("Tiện ích Chrome có thể hoạt động trên các trang được cấp quyền. Bật, tắt, gỡ hoặc kiểm tra quyền ở trang quản lý."), [
    group(T("Cài và quản lý"), "", card([
      row(T("Cửa hàng Chrome"), T("Tìm tiện ích mới từ cửa hàng chính thức."), `<button class="btn" data-open="web_store">${T("Mở")}</button>`),
      row(T("Quản lý tiện ích"), T("Bật, tắt, gỡ và cấp quyền"), `<button class="btn" data-open="extensions">${T("Mở")}</button>`),
      row(T("Danh sách tiện ích"), summary, `<button class="btn" data-open="extension_list">${T("Làm mới danh sách")}</button>`),
    ])),
    extLoaded && !ext.length ? group(T("Tiện ích đã cài"), "", card([row(T("Chưa có tiện ích nào"), "", "")])) : "",
    on.length ? group(T("Tiện ích đang bật"), T("{n} tiện ích đang bật", { n: num(on.length) }), card(on.map(item))) : "",
    off.length ? group(T("Tiện ích đang tắt"), T("{n} tiện ích đang tắt", { n: num(off.length) }), card(off.map(item))) : "",
  ].join(""));
}

function update() {
  const u = S.update || {};
  if (u.store === true) return sectionBody("", card([row(`Deskway <span class="num">${esc(u.version || "")}</span>`, T("Microsoft Store tự cập nhật Deskway"), "")]));
  // Bản không tự cập nhật được thì công tắc tắt và khoá, để chữ và công tắc nói cùng một điều.
  const broken = u.status === "off";
  const auto = !!S.settings.auto_update && !broken;
  const beta = S.settings.update_channel === "beta";
  const line = broken
    ? T("Bản này không tự cập nhật được{reason}. Tải bản mới một lần ở trang phát hành, các bản sau sẽ tự cập nhật", { reason: u.message ? " (" + esc(u.message) + ")" : "" })
    : {
        idle: auto ? T("Tự kiểm tra bản mới khi mở và mỗi 6 giờ") : T("Tự tải đang tắt, bấm Kiểm tra để xem có bản mới không"),
        checking: T("Đang kiểm tra bản mới"),
        latest: beta ? T("Đang dùng bản thử mới nhất") : T("Đang dùng bản mới nhất"),
        ahead: T("Bản bạn đang dùng mới hơn bản ổn định ({version}). Deskway giữ nguyên bản này tới khi có bản ổn định mới hơn", { version: esc(u.new) }),
        held: T("Bản {version} không chạy được trên máy này nên Deskway đã quay lại bản cũ và sẽ đợi bản kế tiếp. Bấm Kiểm tra để thử lại bản đó", { version: esc(u.new) }),
        ready: T("Bản {version} đã tải xong{size}, sẽ cài khi tắt Deskway", { version: esc(u.new), size: u.mb ? ` (${esc(u.mb)} MB)` : "" }),
        error: T("Không kiểm tra được: {reason}", { reason: esc(u.message || "") }),
      }[u.status] || "";
  const chan = broken || S.settings.update_url ? "" : row(T("Kênh cập nhật"), beta
    ? T("Nhận bản mới ngay khi dựng xong, trước khi được duyệt. Có thể còn lỗi")
    : T("Chỉ nhận bản đã được duyệt sau khi chạy thử"),
    seg("update_channel", [["stable", T("Ổn định")], ["beta", T("Thử")]]));
  const swHtml = broken
    ? `<button class="switch" data-sw="auto_update" role="switch" aria-labelledby="sw-label-auto_update" aria-checked="false" disabled title="${esc(T("Bản này không tự cập nhật được"))}"></button>`
    : sw("auto_update");
  return sectionBody("", `${group(T("Phiên bản và kênh cập nhật"), "", `<div class="card">
    ${row(`Deskway <span class="num">${esc(u.version || "")}</span>`, line, u.status === "ready" ? `<button class="btn primary" data-open="update_restart">${T("Khởi động lại")}</button>` : `<button class="btn" data-open="update_check">${T("Kiểm tra")}</button>`)}
    ${row(T("Tự tải bản mới"), auto ? T("Tải ở nền, chỉ những file thay đổi, cài khi tắt Deskway") : broken ? T("Không dùng được ở bản này") : T("Đang tắt"), swHtml)}
    ${chan}
    ${u.status === "ready" && u.notes ? row(T("Có gì mới"), esc(u.notes), "") : ""}
  </div>`)}
  ${group(T("Chẩn đoán"), T("Chỉ ghi thao tác trong lượt ghi tự nguyện. Không cần bật để sử dụng Deskway hằng ngày."), card([traceRow()]))}`);
}

let capKey = null;
const kbds = (combo) => combo ? combo.split("+").map((x) => `<kbd>${esc(x === "Left" ? "←" : x === "Right" ? "→" : x === "Up" ? "↑" : x === "Down" ? "↓" : x)}</kbd>`).join("") : `<span class="muted">${T("Tắt")}</span>`;
function keys() {
  const fixed = [[T("Tới tab thứ n"), "Ctrl 1…9"], [T("Đổi không gian"), "Alt 1…9"], [T("Đổi không gian bằng chuột"), T("Ctrl + lăn chuột")], [T("Xem nhanh liên kết"), T("Shift + bấm")], [T("Mở xem nhanh thành tab"), "Ctrl O"]];
  const list = (S.shortcuts || []).map((k) => `<div class="row-k ${capKey === k.name ? "cap" : ""}"><span>${esc(k.label)}</span><span class="kc">
      ${capKey === k.name ? `<span class="muted">${T("Bấm tổ hợp mới… Esc để thôi, Backspace để tắt")}</span>` : kbds(k.combo)}
      <button class="btn sm" data-key="${k.name}">${capKey === k.name ? T("Thôi") : T("Đổi")}</button>
      ${k.combo !== k.default && capKey !== k.name ? `<button class="btn sm" data-key-reset="${k.name}" title="${esc(T("Về {combo}", { combo: k.default }))}">${T("Mặc định")}</button>` : ""}
    </span></div>`).join("");
  const pane = `<div class="row-k"><span>${T("Điều khiển nút chia màn hình")}</span><span class="kc">${S.paneFocusKey ? kbds(S.paneFocusKey) : `<span class="muted">${T("F6, Shift+F6 và Ctrl+F6 đều đã dùng")}</span>`}</span></div>`;
  const fx = fixed.map(([l, k]) => `<div class="row-k"><span>${l}</span><span>${k.split(" ").map((x) => `<kbd>${esc(x)}</kbd>`).join("")}</span></div>`).join("");
  const custom = (S.shortcuts || []).filter(k => k.combo !== k.default).length;
  return sectionBody(T("Bấm Đổi rồi bấm tổ hợp phím mới. Phím phải có Ctrl hoặc Alt, trừ các phím F1 đến F12."), [
    group(T("Phím tắt có thể đổi"), T("{n} phím tắt khác mặc định. Dùng nút Mặc định trên từng lệnh để khôi phục.", { n: num(custom) }), `<div class="card"><div class="keys">${list}</div></div>`),
    group(T("Phím điều khiển bổ sung"), T("Các tổ hợp này do Deskway quản lý; không có nút đổi tại đây."), `<div class="card"><div class="keys">${pane}${fx}</div></div>`),
  ].join(""));
}
// Tên phím theo e.code, cùng cách viết với keys.rs.
function keyName(e) {
  const c = e.code;
  if (/^Key[A-Z]$/.test(c)) return c.slice(3);
  if (/^Digit\d$/.test(c)) return c.slice(5);
  if (/^F([1-9]|1[0-2])$/.test(c)) return c;
  const m = { ArrowLeft: "Left", ArrowRight: "Right", ArrowUp: "Up", ArrowDown: "Down", Tab: "Tab", Enter: "Enter", Space: "Space", Delete: "Delete", Insert: "Insert", Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown",
    Equal: "=", Minus: "-", Comma: ",", Period: ".", Slash: "/", Semicolon: ";", BracketLeft: "[", BracketRight: "]", Backslash: "\\", Quote: "'", Backquote: "`" };
  return m[c] || null;
}
function setKey(name, combo) {
  const keysNow = Object.assign({}, S.settings.keys || {});
  const def = (S.shortcuts.find((k) => k.name === name) || {}).default;
  if (combo === def) delete keysNow[name]; else keysNow[name] = combo;
  send({ cmd: "settings", patch: { keys: keysNow } });
}
function stopCapture() { capKey = null; send({ cmd: "keys_capture", on: false }); render(); }
const keyConflict = $("#key-conflict");
let pendingKey = null;
function applyKey(name, combo, other) {
  stopCapture();
  const keysNow = Object.assign({}, S.settings.keys || {});
  if (other) keysNow[other.name] = "";
  const def = (S.shortcuts.find((x) => x.name === name) || {}).default;
  if (combo === def) delete keysNow[name]; else keysNow[name] = combo;
  send({ cmd: "settings", patch: { keys: keysNow } });
}
keyConflict.addEventListener("close", () => {
  const pending = pendingKey;
  pendingKey = null;
  if (!pending || capKey !== pending.name) return;
  if (keyConflict.returnValue === "replace") return applyKey(pending.name, pending.combo, pending.other);
  // Sau khi huỷ, vẫn bắt tổ hợp mới; đưa focus về hàng đó để Esc tới đúng trang.
  $(`[data-key="${CSS.escape(pending.name)}"]`)?.focus({ preventScroll: true });
});
document.addEventListener("keydown", (e) => {
  if (!capKey || keyConflict.open || pendingKey) return;
  e.preventDefault(); e.stopPropagation();
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;
  if (e.key === "Escape") return stopCapture();
  const name = capKey;
  if (e.key === "Backspace" && !e.ctrlKey && !e.altKey) { stopCapture(); return setKey(name, ""); }
  const k = keyName(e);
  if (!k) return toast(T("Phím này không dùng được"));
  const isF = /^F\d+$/.test(k);
  if (!isF && !e.ctrlKey && !e.altKey) return toast(T("Cần thêm Ctrl hoặc Alt"));
  const combo = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", k].filter(Boolean).join("+");
  const other = S.shortcuts.find((x) => x.name !== name && x.combo === combo);
  if (other) {
    pendingKey = { name, combo, other };
    $("#key-conflict-text").textContent = T("{combo} đang dùng cho “{label}”. Chuyển sang lệnh này? Lệnh kia sẽ không còn phím tắt.", { combo, label: other.label });
    keyConflict.returnValue = "";
    keyConflict.showModal();
    return;
  }
  applyKey(name, combo, null);
}, true);

// ---------------- Vẽ ----------------

// Khoá của control phải ổn định qua lần vẽ, kể cả nút trong nhóm nhiều lựa chọn.
function focusSelector(el) {
  if (!el) return null;
  if (el.id) return "#" + CSS.escape(el.id);
  const data = [...el.attributes].filter(a => a.name.startsWith("data-"));
  return data.length ? el.localName + data.map(a => `[${a.name}="${CSS.escape(a.value)}"]`).join("") : null;
}
function textEdit(el) {
  if (!el || !el.matches("textarea, input:not([type]), input[type=text], input[type=search], input[type=url]")) return null;
  return { value: el.value, start: el.selectionStart, end: el.selectionEnd,
    direction: el.selectionDirection, top: el.scrollTop, left: el.scrollLeft };
}
function restoreText(el, saved) {
  if (el.value !== saved.value) el.value = saved.value;
  if (saved.start !== null && saved.end !== null) el.setSelectionRange(saved.start, saved.end, saved.direction);
  el.scrollTop = saved.top;
  el.scrollLeft = saved.left;
}

// Đang giữ chuột trên trang thì chưa dựng lại: nút dưới con trỏ bị thay giữa lúc nhấn và nhả thì cú bấm mất.
let pressing = false, renderLater = false;
addEventListener("pointerdown", () => { pressing = true; }, true);
const releasePress = () => {
  if (!pressing) return;
  pressing = false;
  // Đợi sự kiện click chạy xong rồi mới dựng lại.
  if (renderLater) { renderLater = false; setTimeout(render, 0); }
};
addEventListener("pointerup", releasePress, true);
addEventListener("pointercancel", releasePress, true);
addEventListener("blur", releasePress);

function render() {
  if (!S) return;
  if (pressing) { renderLater = true; return; }
  const t = S.settings.theme;
  document.documentElement.dataset.theme = t === "auto" ? (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark") : t;
  setGlassPic(S.settings.glass_pic, S.settings.glass_own);
  setLook(S.settings.look, render);
  const main = $("#main");
  const scroll = main.scrollTop, pageScroll = window.scrollY;
  const active = main.contains(document.activeElement) ? document.activeElement : null;
  const focus = focusSelector(active);
  const sectionId = active?.closest("section")?.id;
  const edit = textEdit(active);
  // Ô địa chỉ chưa gửi: giữ cả khi người dùng tạm chuyển sang mục khác.
  const oldPanel = $("#pn-url");
  const panelEdit = textEdit(oldPanel);
  if (cssDraft !== null && (cssSent === null || cssSent === cssDraft) && cssDraft === (S.settings.ui_css || "")) {
    cssDraft = cssSent = null;
    clearTimeout(cssTimer); cssTimer = 0;
  }
  restoringCss = true;
  const r = rows();
  for (const [id, label, , build] of SECTIONS) {
    const { lead, body } = build(r);
    const html = sec(id, label, lead || fallbackLeads[id]?.() || "", body);
    const old = document.getElementById(id);
    if (old && sectionMarkup.get(id) === html) continue;
    if (old) old.outerHTML = html;
    else main.insertAdjacentHTML("beforeend", html);
    sectionMarkup.set(id, html);
    document.getElementById(id).querySelectorAll(".row").forEach((rowEl) => {
      const label = rowEl.querySelector(".txt > b")?.textContent;
      if (!label) return;
      rowEl.querySelectorAll("select, .seg").forEach(el => {
        if (!el.hasAttribute("aria-label")) el.setAttribute("aria-label", label);
        if (el.classList.contains("seg") && !el.hasAttribute("role")) el.setAttribute("role", "group");
      });
    });
  }
  const adTotal = num((S.adblock && S.adblock.total) || 0);
  document.querySelectorAll("[data-adcount]").forEach((el) => { if (el.innerHTML !== adTotal) el.innerHTML = adTotal; });
  if (!$("#no-results")) main.insertAdjacentHTML("beforeend",
    `<p id="no-results" class="note" role="status" hidden>${T("Không tìm thấy cài đặt nào")}</p>`);
  const css = $("[data-uicss]");
  if (cssDraft !== null && css.value !== cssDraft) css.value = cssDraft;
  const panel = $("#pn-url");
  if (panelEdit && panel && panel !== oldPanel) restoreText(panel, panelEdit);
  applyQuery();
  // Mục không đổi: không chạm vào focus hay vùng chọn. Nếu mục phải đổi,
  // tìm control tương ứng trong chính mục đó, không lấy nhầm nút ở mục khác.
  if (active && !active.isConnected && focus) {
    const target = document.getElementById(sectionId)?.querySelector(focus);
    if (target && target.getClientRects().length && !target.disabled) {
      if (edit) restoreText(target, edit);
      target.focus({ preventScroll: true });
      if (edit) restoreText(target, edit);
    } else if (panelEdit && focus === "#pn-url" && panel) restoreText(panel, panelEdit);
  }
  restoringCss = false;
  $("#ver").textContent = S.update && S.update.version ? "Deskway " + S.update.version : "";
  // Không khởi động cuộn mượt mới ở mỗi snapshot, nhất là khi người dùng đang bấm nút.
  if (main.scrollTop !== scroll) main.scrollTo({ top: scroll, behavior: "instant" });
  if (window.scrollY !== pageScroll) window.scrollTo({ top: pageScroll, behavior: "instant" });
  navState();
}

function renderNav() {
  $("#nav").innerHTML = SECTIONS.map(([id, label, icon]) => `<a href="#${id}" data-nav="${id}"><svg viewBox="0 0 24 24">${icon}</svg>${label}</a>`).join("");
}

const foldQuery = (s) => s.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "").replace(/\u0111/g, "d");
function applyQuery() {
  const words = foldQuery(query).trim().split(/\s+/).filter(Boolean);
  const hitText = (s) => { const hay = foldQuery(s); return words.every(w => hay.includes(w)); };
  let found = false;
  document.querySelectorAll("section").forEach((s) => {
    const sectionHit = hitText(s.querySelector("h2").textContent);
    let any = sectionHit;
    s.querySelectorAll(".row, .row-k").forEach((r) => {
      const heading = r.closest(".setting-group")?.querySelector(".group-head");
      const groupHit = heading && hitText(heading.querySelector("h3").textContent);
      const hit = sectionHit || groupHit || hitText(r.textContent + " " + (r.dataset.search || ""));
      r.classList.toggle("hide", !hit);
      any = any || hit;
    });
    // Ô CSS đi kèm dòng ngay trước nó, không để hiện một mình khi lọc.
    const css = s.querySelector("[data-uicss]");
    if (css) css.classList.toggle("hide", css.previousElementSibling.classList.contains("hide"));
    s.querySelectorAll(".setting-group").forEach(g => {
      const hasRows = !!g.querySelector(".row, .row-k");
      const hasVisible = !!g.querySelector(".row:not(.hide), .row-k:not(.hide)");
      const groupHit = hitText(g.querySelector(".group-head h3").textContent);
      const visible = sectionHit || groupHit || hasVisible || (!hasRows && hitText(g.textContent));
      any = any || visible;
      g.hidden = words.length > 0 && !visible;
      // Không cho đặt lại cả nhóm khi người dùng chỉ đang xem kết quả lọc.
      g.querySelectorAll(".group-reset").forEach(b => { b.hidden = words.length > 0; });
    });
    s.querySelectorAll(".card").forEach(c => {
      const hasRows = !!c.querySelector(".row, .row-k");
      if (hasRows) c.hidden = words.length > 0 && !sectionHit && !c.querySelector(".row:not(.hide), .row-k:not(.hide)");
    });
    s.classList.toggle("hide", !any);
    found = found || any;
  });
  const empty = $("#no-results");
  if (empty) empty.hidden = found;
  document.querySelectorAll("#nav a").forEach((a) => a.classList.toggle("dim", words.length > 0 && !!$("#" + a.dataset.nav)?.classList.contains("hide")));
  clearSearch.hidden = !query;
}

function navState() {
  const main = $("#main");
  const visible = SECTIONS.map(([id]) => $("#" + id)).filter((el) => el && !el.classList.contains("hide"));
  let cur = visible[0]?.id;
  for (const el of visible) {
    if (el.offsetTop - main.scrollTop <= 80) cur = el.id;
  }
  if (main.scrollTop + main.clientHeight >= main.scrollHeight - 4) cur = visible[visible.length - 1]?.id;
  document.querySelectorAll("#nav a").forEach((a) => {
    const selected = a.dataset.nav === cur;
    a.classList.toggle("on", selected);
    if (selected) a.setAttribute("aria-current", "location");
    else a.removeAttribute("aria-current");
  });
}

function toast(msg) {
  const t = $("#toast");
  t.textContent = msg; t.hidden = false;
  clearTimeout(toast.t); toast.t = setTimeout(() => (t.hidden = true), 2600);
}

// ---------------- Thao tác ----------------

// Nút xoá nằm cạnh ô tìm; không cần đổi HTML của trang.
const clearSearch = document.createElement("button");
clearSearch.type = "button";
clearSearch.className = "search-clear";
clearSearch.textContent = "×";
clearSearch.title = T("Xoá tìm kiếm");
clearSearch.setAttribute("aria-label", T("Xoá tìm kiếm"));
clearSearch.hidden = true;
$("#q").setAttribute("aria-label", T("Tìm cài đặt"));
const searchLabel = $("#q").parentElement;
const searchBox = document.createElement("div");
searchBox.className = searchLabel.className;
searchBox.append(...searchLabel.childNodes, clearSearch);
searchLabel.replaceWith(searchBox);
// Giữ hành vi bấm biểu tượng/khoảng trống của ô tìm là đưa bàn phím vào ô nhập.
searchBox.addEventListener("click", e => { if (!e.target.closest("button")) $("#q").focus(); });
function resetSearch() {
  $("#q").value = query = "";
  applyQuery();
  navState();
  $("#q").focus();
}
clearSearch.addEventListener("click", resetSearch);
$("#main").addEventListener("scroll", navState, { passive: true });
$("#q").addEventListener("input", (e) => { query = e.target.value; applyQuery(); navState(); });
document.addEventListener("keydown", (e) => {
  if (keyConflict.open || pendingKey) return;
  if ((e.ctrlKey && e.key === "f") || (e.key === "/" && !document.activeElement.matches("input, textarea, [contenteditable]"))) { e.preventDefault(); $("#q").focus(); $("#q").select(); }
  if (e.key === "Escape" && document.activeElement.id === "q") resetSearch();
});
$("#nav").addEventListener("click", (e) => {
  const a = e.target.closest("[data-nav]");
  if (!a) return;
  e.preventDefault();
  if (a.classList.contains("dim")) return;
  $("#" + a.dataset.nav)?.scrollIntoView({ behavior: "smooth", block: "start" });
});

document.addEventListener("click", (e) => {
  const at = (sel) => e.target.closest(sel);
  let el;
  if ((el = at("[data-pic]"))) {
    if (el.dataset.pic === "own" && !S.settings.glass_own) return $("#pic-file").click();
    return send({ cmd: "settings", patch: { glass_pic: el.dataset.pic } });
  }
  if ((el = at("[data-pic-do]"))) return el.dataset.picDo === "pick" ? $("#pic-file").click() : send({ cmd: "glass_picture_remove" });
  if ((el = at("[data-look-pick]"))) return send({ cmd: "settings", patch: { look: el.dataset.lookPick } });
  if ((el = at("[data-seg]"))) { const v = el.dataset.v; return send({ cmd: "settings", patch: { [el.dataset.seg]: v === "true" ? true : v === "false" ? false : v } }); }
  if ((el = at("[data-sidebar-mode]"))) {
    const mode = el.dataset.sidebarMode;
    return send({ cmd: "settings", patch: { compact: mode === "compact", sidebar_icons: mode === "icons" } });
  }
  if ((el = at("[data-sw]"))) return send({ cmd: "settings", patch: { [el.dataset.sw]: !S.settings[el.dataset.sw] } });
  if ((el = at("[data-set]"))) return send({ cmd: "settings", patch: JSON.parse(el.dataset.set) });
  if ((el = at("[data-open]"))) return send({ cmd: el.dataset.open });
  if ((el = at("[data-popup]"))) return send({ cmd: "extension_popup", id: el.dataset.popup });
  if ((el = at("[data-ext]"))) return send({ cmd: "new", url: el.dataset.ext });
  if ((el = at("[data-unzap]"))) return send({ cmd: "unzap", host: el.dataset.unzap });
  if ((el = at("[data-allow-rm]"))) {
    const list = (S.settings.allow_sites || []).filter((_, i) => i !== +el.dataset.allowRm);
    return send({ cmd: "settings", patch: { allow_sites: list } });
  }
  if ((el = at("[data-panel-rm]"))) {
    if (confirm(T("Bỏ bảng web này?"))) return send({ cmd: "panel_remove", index: +el.dataset.panelRm });
    return;
  }
  if (at("[data-panel-add]")) return addPanel();
  if ((el = at("[data-imp]"))) {
    if (el.dataset.imp === "scan") return send({ cmd: "import_scan" });
    if (!imp.busy) { imp.busy = el.dataset.imp; send({ cmd: "import", source: el.dataset.imp }); render(); }
    return;
  }
  if ((el = at("[data-pw]"))) {
    const a = el.dataset.pw;
    if (a === "pick") $("#pw-file").click();
    if (a === "manager") location.hash = "password-manager";
    if (a === "cancel-import") PasswordManager.cancelImport();
    return;
  }
  if ((el = at("[data-key]"))) {
    if (capKey === el.dataset.key) return stopCapture();
    capKey = el.dataset.key; send({ cmd: "keys_capture", on: true }); return render();
  }
  if ((el = at("[data-key-reset]"))) return setKey(el.dataset.keyReset, (S.shortcuts.find((k) => k.name === el.dataset.keyReset) || {}).default);
  if ((el = at("[data-pw-ask]"))) {
    const list = (S.settings.never_save_passwords || []).filter((host) => host !== el.dataset.pwAsk);
    return send({ cmd: "settings", patch: { never_save_passwords: list } });
  }

});
document.addEventListener("input", (e) => {
  if (!e.target.matches("[data-uicss]")) return;
  cssDraft = e.target.value;
  clearTimeout(cssTimer);
  cssTimer = setTimeout(saveCss, 600);
});
document.addEventListener("focusout", (e) => {
  if (!restoringCss && e.target.matches("[data-uicss]")) saveCss();
});
document.addEventListener("change", (e) => {
  const s = e.target.closest("[data-sel]");
  if (s) {
    const changedLanguage = s.dataset.sel === "language" && s.value !== S.settings.language;
    send({ cmd: "settings", patch: { [s.dataset.sel]: /^\d+$/.test(s.value) ? +s.value : s.value } });
    if (changedLanguage) toast(T("Hãy khởi động lại Deskway để áp dụng ngôn ngữ mới"));
    return;
  }
  if (e.target.matches("[data-uicss]")) { if (!restoringCss) saveCss(); return; }
  if (e.target.id === "pic-file") { const f = e.target.files[0]; e.target.value = ""; if (f) ownPicture(f); return; }
  if (e.target.id === "pw-file" && e.target.files[0]) {
    const f = e.target.files[0];
    if (f.size > 5e6) return toast(T("File quá lớn, không giống file mật khẩu"));
    const rd = new FileReader();
    const hash = location.hash;
    rd.onload = () => {
      e.target.value = "";
      if (location.hash === hash && !document.hidden) PasswordManager.importFile(String(rd.result));
    };
    rd.readAsText(f);
  }
});
document.addEventListener("keydown", (e) => { if (e.key === "Enter" && e.target.id === "pn-url" && !e.isComposing) { e.preventDefault(); addPanel(); } });
function showPanelError(on) {
  panelError = on;
  $("#pn-url").setAttribute("aria-invalid", String(on));
  $("#pn-error").hidden = !on;
  sectionMarkup.delete("panels");
}
document.addEventListener("input", (e) => {
  if (e.target.id === "pn-url" && panelError) showPanelError(false);
});
function addPanel() {
  const input = $("#pn-url");
  const u = input.value.trim();
  let address;
  try {
    const url = /^https?:\/\//i.test(u) ? u : "https://" + u;
    // URL() tự sửa một số địa chỉ thiếu dấu / hoặc tên máy; kiểm tra phần host trước.
    if (!/^https?:\/\/[^/?#\\\s]+(?:[/?#]|$)/i.test(url) || /\s|\\/.test(u)
        || (!/^https?:\/\//i.test(u) && (/^https?:/i.test(u) || /:\/\//.test(u)))) throw new Error();
    address = new URL(url);
    if (!["http:", "https:"].includes(address.protocol) || !address.hostname || address.username || address.password
        || !/[a-z0-9]/i.test(address.hostname)) throw new Error();
  } catch {
    showPanelError(true);
    input.focus();
    return;
  }
  showPanelError(false);
  input.value = "";
  // Tên hiện như người dùng gõ: tên miền tiếng Việt không thành dạng xn--.
  const typedHost = u.replace(/^https?:\/\//i, "").split(/[/?#]/)[0];
  send({ cmd: "panel_add", name: typedHost.replace(/^www\./i, "") || address.host, url: address.href });
}
matchMedia("(prefers-color-scheme: light)").addEventListener("change", render);

// ---------------- Chế độ xem thử ----------------

function demo(cmd) {
  if (cmd.cmd === "settings") { Object.assign(S.settings, cmd.patch); return render(); }
  if (cmd.cmd === "glass_picture") { if (cmd.seq === cmd.total - 1) { S.settings.glass_own = Date.now(); S.settings.glass_pic = "own"; setTimeout(() => ownPicture.done(true), 0); } return; }
  if (cmd.cmd === "glass_picture_remove") { S.settings.glass_own = 0; if (S.settings.glass_pic === "own") S.settings.glass_pic = "water"; return render(); }
  if (cmd.cmd === "download_choose_directory") return toast(T("Mở Deskway để chọn thư mục."));
  if (cmd.cmd === "download_reset_directory") { S.settings.download_dir = null; S.downloadDirUnavailable = false; return render(); }
  if (cmd.cmd === "passwords_list") return __dw.passwords({ count: 3, sites: [{ host: "example.test", user: "test-a" }, { host: "example.test", user: "test-b" }, { host: "mail.test", user: "demo" }] }, null);
  if (cmd.cmd === "import_scan") return __dw.importers([{ id: "opera", name: "Opera One", path: "C:\\Users\\an\\AppData\\Roaming\\Opera Software\\Opera Stable\\Default" }, { id: "zen", name: "Zen", path: "C:\\Users\\an\\AppData\\Roaming\\zen\\Profiles\\x1y2.Default (release)" }]);
  if (cmd.cmd === "import") return setTimeout(() => __dw.imported({ source: "Opera One", summary: { spaces: 2, tabs: 23, islands: 3, bookmarks: 214, history: 2980 }, notes: [], report: [{ what: T("Dấu trang"), ok: true, detail: T("{n} dấu trang", { n: 214 }) }, { what: T("Lịch sử"), ok: true, detail: T("{n} trang hay vào", { n: 2980 }) }, { what: T("Tab đang mở"), ok: true, detail: T("{tabs} tab, {islands} đảo tab, {windows} cửa sổ", { tabs: 23, islands: 3, windows: 2 }) }, { what: T("Mật khẩu"), ok: false, detail: T("Không đọc thẳng được vì được mã hoá; nhập bằng file CSV ở mục Mật khẩu") }, { what: T("Cookie và phiên đăng nhập"), ok: false, detail: T("Được mã hoá theo máy, cần đăng nhập lại các trang") }], extensions: [{ name: "uBlock Origin Lite", store_url: "x" }] }), 300);
}

renderNav();
if (native) { send({ cmd: "refresh" }); send({ cmd: "extension_list" }); send({ cmd: "passwords_list" }); }
else {
  S = { settings: { language: document.documentElement.lang, theme: new URLSearchParams(location.search).get("theme") || "dark", look: new URLSearchParams(location.search).get("look") || "frost", glass_pic: new URLSearchParams(location.search).get("pic") || "water", glass_own: 0, search: "google", restore_session: true, compact: false, sidebar_width: 264, cold_seconds: 30, sleep_minutes: 30, max_awake: 8, archive_hours: 0, memory_mode: "balanced", adblock: true, sponsorblock: true, allow_sites: ["dichvucong.gov.vn"], zapped: { "vnexpress.net": ["div.banner"] }, autofill_passwords: true, offer_save_passwords: true, never_save_passwords: [], launch_on_login: false, floating_bar: true, bar_top: false, tab_temps: true, search_suggestions: true, ctrl_tab_recent: false, close_on_back: true, history_swipe: true, auto_pip: true, panels: [{ name: "Zalo", url: "https://chat.zalo.me/" }, { name: "Messenger", url: "https://www.messenger.com/" }], auto_update: true, safe_browsing: true, safe_downloads: true, safe_sites: ["checkscam.vn"], update_channel: "stable" }, safety: { count: 265158, vn: 142, updated: Date.now() / 1000 - 3600, error: "", busy: false },
    stats: { tabs: 14, awake: 5, cold: 3 }, archived: 6, adblock: { total: 1843 }, update: { version: "0.1.22", status: "latest", store: new URLSearchParams(location.search).get("store") === "true" } };
  ext = [{ id: "a", name: "uBlock Origin Lite", popup: true, enabled: true, pinned: true }, { id: "b", name: "Bitwarden", popup: true, enabled: false, pinned: false }];
  extLoaded = true;
  demo({ cmd: "passwords_list" });
  const sec = new URLSearchParams(location.search).get("sec");
  if (sec === "import") { demo({ cmd: "import_scan" }); demo({ cmd: "import", source: "opera" }); }
  render();
  if (sec) setTimeout(() => $("#" + sec).scrollIntoView(), 400);
}

PasswordManager.route();
