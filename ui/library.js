// Trang Thư viện: lịch sử, dấu trang, xoá dữ liệu duyệt. Cùng cầu nối với trang cài đặt:
// nhận __dw.update(state) để biết chủ đề, hỏi dữ liệu bằng lệnh library_query.
"use strict";
const $ = (s) => document.querySelector(s);
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const native = window.deskway;
function send(cmd) { if (native) native.send(JSON.stringify(cmd)); else demo(cmd); }

const NAV = [
  ["history", T("Lịch sử"), "Ctrl H", '<circle cx="12" cy="12" r="8"/><path d="M12 8v4l3 2"/>'],
  ["bookmarks", T("Dấu trang"), "Ctrl Shift O", '<path d="M7 4h10v16l-5-3.5L7 20z"/>'],
  ["clear", T("Xoá dữ liệu duyệt"), "", '<path d="M5 7h14M10 7V5h4v2M7 7l1 12h8l1-12"/>'],
];
let S = null;
let sec = (location.hash || "#history").slice(1);
let query = "";
let data = { history: null, bookmarks: null };
let clearOpt = { hours: 1, history: true, cookies: false, cache: true, site_data: false };
let confirmClear = false;

window.__dw = new Proxy({
  update(state) { S = state; setGlassPic(state.settings.glass_pic, state.settings.glass_own); setLook(state.settings.look); theme(); $("#ver").textContent = state.update && state.update.version ? "Deskway " + state.update.version : ""; },
  library(r) { data[r.kind] = r; if (r.kind === sec) render(); },
  section(s) { if (s) go(s); },
  toast(m) { toast(m); if (sec !== "clear") load(); },
}, { get: (o, k) => o[k] || (() => {}) });

function theme() {
  const t = S && S.settings.theme;
  document.documentElement.dataset.theme = t === "light" || (t === "auto" && matchMedia("(prefers-color-scheme: light)").matches) ? "light" : "dark";
}

function go(s) {
  if (!NAV.some(([id]) => id === s)) s = "history";
  if (sec !== s) confirmClear = false;
  sec = s; history.replaceState(null, "", "#" + s);
  $("#q").placeholder = s === "bookmarks" ? T("Tìm dấu trang") : T("Tìm trong lịch sử");
  $("#q").parentElement.style.visibility = s === "clear" ? "hidden" : "";
  load(); render();
}
function load() { if (sec !== "clear") send({ cmd: "library_query", kind: sec, q: query }); }

const host = (u) => { try { return new URL(u).hostname.replace(/^www\./, ""); } catch { return u; } };
const two = (n) => String(n).padStart(2, "0");
function dayLabel(ts) {
  const d = new Date(ts * 1000), now = new Date();
  const start = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diff = Math.round((start(now) - start(d)) / 864e5);
  if (diff === 0) return T("Hôm nay");
  if (diff === 1) return T("Hôm qua");
  return d.toLocaleDateString(document.documentElement.lang, {
    weekday: "long", day: "numeric", month: "long",
    year: d.getFullYear() === now.getFullYear() ? undefined : "numeric",
  });
}
const X = '<svg viewBox="0 0 24 24"><path d="M7 7l10 10M17 7 7 17"/></svg>';
const item = (it, meta, kind) => `<div class="item" data-url="${esc(it.url)}">
  <span class="meta num">${meta}</span>
  <a href="${esc(it.url)}" data-go="${esc(it.url)}"><b>${esc(it.title || host(it.url))}</b><small>${esc(host(it.url))}</small></a>
  <button class="rm" data-rm="${kind}" title="${kind === "history" ? T("Xoá khỏi lịch sử") : T("Bỏ dấu trang")}">${X}</button></div>`;

function historyView() {
  const r = data.history;
  if (!r) return "";
  if (!r.items.length) return empty(query ? T("Không có trang nào khớp") : T("Lịch sử đang trống"), query ? "" : T("Các trang bạn mở sẽ hiện ở đây, mới nhất trước."));
  let h = "", last = "";
  for (const it of r.items) {
    const day = dayLabel(it.last);
    if (day !== last) { if (last) h += "</div>"; h += `<h3>${day}</h3><div class="card list">`; last = day; }
    const d = new Date(it.last * 1000);
    h += item(it, `${two(d.getHours())}:${two(d.getMinutes())}`, "history");
  }
  h += "</div>";
  if (r.total > r.items.length) h += `<p class="note">${T("Đang hiện {n} trên {total} trang. Gõ vào ô tìm để thu hẹp.", { n: r.items.length, total: r.total })}</p>`;
  return h;
}

function bookmarksView() {
  const r = data.bookmarks;
  if (!r) return "";
  if (!r.items.length) return empty(query ? T("Không có dấu trang nào khớp") : T("Chưa có dấu trang"), query ? "" : T("Bấm Ctrl+D ở trang bất kỳ để lưu. Dấu trang nhập từ Opera, Chrome, Arc, Zen cũng nằm ở đây."));
  const groups = new Map();
  for (const it of r.items) { const f = it.folder || T("Lưu trong Deskway"); if (!groups.has(f)) groups.set(f, []); groups.get(f).push(it); }
  let h = "";
  for (const [f, list] of groups) h += `<h3>${esc(f)} <span class="num faint">${list.length}</span></h3><div class="card list">${list.map((it) => item(it, "", "bookmarks")).join("")}</div>`;
  return h;
}

function clearView() {
  const box = (k, label, help) => `<label class="row check"><input type="checkbox" data-opt="${k}" ${clearOpt[k] ? "checked" : ""}><span class="txt"><b>${label}</b><small>${help}</small></span></label>`;
  const ranges = [[1, T("1 giờ qua")], [24, T("24 giờ qua")], [168, T("7 ngày qua")], [0, T("Mọi lúc")]];
  const any = clearOpt.history || clearOpt.cookies || clearOpt.cache || clearOpt.site_data;
  return `<div class="card">
    <div class="row"><div class="txt"><b>${T("Khoảng thời gian")}</b><small>${T("Áp cho lịch sử. Cookie, bộ nhớ đệm và dữ liệu trang xoá ở mọi không gian khi mở lại Deskway.")}</small></div>
      <div class="seg">${ranges.map(([v, l]) => `<button class="${clearOpt.hours === v ? "on" : ""}" data-hours="${v}">${l}</button>`).join("")}</div></div>
    ${box("history", T("Lịch sử duyệt web"), T("Các trang đã mở và tab vừa đóng"))}
    ${box("cache", T("Ảnh và file trong bộ nhớ đệm"), T("Xoá khi mở lại Deskway. Trang có thể tải chậm hơn một chút"))}
    ${box("cookies", T("Cookie"), T("Xoá khi mở lại Deskway. Bạn sẽ bị đăng xuất khỏi hầu hết các trang"))}
    ${box("site_data", T("Dữ liệu trang lưu trên máy"), T("Bộ nhớ của trang, dữ liệu ngoại tuyến. Xoá khi mở lại Deskway"))}
  </div>
  <div class="actions">${confirmClear
    ? `<span class="warn">${clearOpt.cookies ? T("Xoá cookie sẽ đăng xuất bạn ở mọi không gian khi mở lại Deskway. Không hoàn tác được.") : (clearOpt.cache || clearOpt.site_data) ? T("Dữ liệu đã chọn sẽ bị xoá ở mọi không gian khi mở lại Deskway. Không hoàn tác được.") : T("Không hoàn tác được.")}</span><button class="btn quiet" data-clear="cancel">${T("Thôi")}</button><button class="btn primary" data-clear="go">${T("Xoá")}</button>`
    : `<button class="btn primary" data-clear="ask" ${any ? "" : "disabled"}>${T("Xoá dữ liệu")}</button>`}</div>`;
}

function empty(title, help) { return `<div class="empty"><b>${title}</b>${help ? `<small>${help}</small>` : ""}</div>`; }

function render() {
  $("#nav").innerHTML = NAV.map(([id, label, key, icon]) => `<a href="#${id}" data-nav="${id}" class="${id === sec ? "on" : ""}"><svg viewBox="0 0 24 24">${icon}</svg>${label}</a>`).join("");
  const [, title, key] = NAV.find(([id]) => id === sec);
  const body = sec === "history" ? historyView() : sec === "bookmarks" ? bookmarksView() : clearView();
  const tools = sec === "history" && data.history && data.history.items.length && !query ? `<button class="btn quiet" data-goclear>${T("Xoá dữ liệu duyệt")}</button>` : "";
  $("#main").innerHTML = `<section><div class="head"><h2>${title}${key ? `<span class="key">${key.split(" ").map((k) => `<kbd>${k}</kbd>`).join("")}</span>` : ""}</h2>${tools}</div>${body}</section>`;
}

function toast(msg) {
  const t = $("#toast");
  t.textContent = msg; t.hidden = false;
  clearTimeout(toast.t); toast.t = setTimeout(() => (t.hidden = true), 2600);
}

let qt = 0;
$("#q").addEventListener("input", (e) => { query = e.target.value; clearTimeout(qt); qt = setTimeout(load, 120); });
document.addEventListener("keydown", (e) => {
  if ((e.ctrlKey && e.key === "f") || (e.key === "/" && document.activeElement.tagName !== "INPUT")) { e.preventDefault(); $("#q").focus(); $("#q").select(); }
  if (e.key === "Escape" && document.activeElement.id === "q") { $("#q").value = ""; query = ""; load(); }
});
document.addEventListener("click", (e) => {
  const at = (s) => e.target.closest(s);
  let el;
  if ((el = at("[data-nav]"))) { e.preventDefault(); return go(el.dataset.nav); }
  if (at("[data-goclear]")) return go("clear");
  if ((el = at("[data-rm]"))) {
    const row = el.closest(".item"), url = row.dataset.url;
    if (el.dataset.rm === "history") { send({ cmd: "history_remove", url }); row.remove(); }
    else send({ cmd: "bookmark_remove", url });
    return;
  }
  if ((el = at("[data-go]"))) {
    e.preventDefault();
    // Shift+bấm: xem nhanh bằng Glance, như Zen.
    if (e.shiftKey) return send({ cmd: "glance", url: el.dataset.go });
    return send({ cmd: "new", url: el.dataset.go, background: e.ctrlKey || e.button === 1 });
  }
  if ((el = at("[data-hours]"))) { clearOpt.hours = +el.dataset.hours; confirmClear = false; return render(); }
  if ((el = at("[data-clear]"))) {
    const a = el.dataset.clear;
    if (a === "ask") confirmClear = true;
    if (a === "cancel") confirmClear = false;
    if (a === "go") { confirmClear = false; send({ cmd: "clear_data", ...clearOpt }); data.history = null; }
    return render();
  }
});
document.addEventListener("change", (e) => {
  const o = e.target.closest("[data-opt]");
  if (o) { clearOpt[o.dataset.opt] = o.checked; confirmClear = false; render(); }
});
matchMedia("(prefers-color-scheme: light)").addEventListener("change", theme);

// ---------------- Chế độ xem thử (mở file trong trình duyệt thường) ----------------
function demo(cmd) {
  const now = Date.now() / 1000;
  if (cmd.cmd === "library_query" && cmd.kind === "history") {
    const it = [["VnExpress", "https://vnexpress.net/", 0.1], ["Deskmark", "https://deskmark.cv/", 0.6], ["GitHub", "https://github.com/", 1.4], ["Zalo Web", "https://chat.zalo.me/", 3], ["Dantri", "https://dantri.com.vn/", 26], ["YouTube", "https://www.youtube.com/", 27.5], ["Wikipedia", "https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam", 52]];
    const items = it.filter(([t, u]) => !cmd.q || (t + u).toLowerCase().includes(cmd.q.toLowerCase())).map(([title, url, h]) => ({ title, url, last: now - h * 3600, visits: 3 }));
    return __dw.library({ kind: "history", items, total: items.length });
  }
  if (cmd.cmd === "library_query") {
    const items = [["Deskmark", "https://deskmark.cv/", ""], [T("Dịch vụ công quốc gia"), "https://dichvucong.gov.vn/", "Speed Dial"], ["Zalo Web", "https://chat.zalo.me/", "Speed Dial"], ["GitHub", "https://github.com/", T("Thanh dấu trang")]].map(([title, url, folder]) => ({ title, url, folder }));
    return __dw.library({ kind: "bookmarks", items, total: items.length });
  }
  if (cmd.cmd === "clear_data") return toast(T("Đã nhận yêu cầu xoá dữ liệu duyệt"));
}
if (!native) { S = { settings: { theme: new URLSearchParams(location.search).get("theme") || "dark", look: new URLSearchParams(location.search).get("look") || "frost" }, update: { version: "0.1.32" } }; __dw.update(S); }
go(sec);
if (native) send({ cmd: "library_query", kind: "section" });
