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
// Mỗi mục chỉ nhớ khoá và vị trí của một hàng; không giữ DOM cũ sau khi vẽ lại.
const selected = { history: null, bookmarks: null };
const normalizedQuery = () => query.trim().toLowerCase();
const rows = () => [...document.querySelectorAll("#main .item")];
const results = () => sec !== "clear" && data[sec] && (data[sec].q === undefined || data[sec].q === normalizedQuery()) ? data[sec] : null;

function rememberRow(row, all = rows()) {
  if (sec === "clear") return;
  selected[sec] = row ? { key: row.dataset.row, index: all.indexOf(row) } : null;
}
function findRow(saved, all) {
  return saved && (all.find((row) => row.dataset.row === saved.key) || all[Math.min(saved.index, all.length - 1)]);
}
function focusRow(row, remove = false) {
  if (!row) return focusSearch();
  rememberRow(row);
  const el = row.querySelector(remove ? "[data-rm]" : "[data-go]");
  el.focus({ preventScroll: true });
  row.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "instant" });
}
function focusSearch(select = false) {
  const el = sec === "clear" ? $('#nav [aria-current="page"]') : $("#q");
  el?.focus({ preventScroll: true });
  if (select && sec !== "clear") el.select();
}
function captureFocus() {
  const el = document.activeElement;
  if (!document.hasFocus() || !el) return null;
  const row = el.closest(".item");
  if (row) return { el, sec, row: { key: row.dataset.row, index: rows().indexOf(row) }, remove: el.matches("[data-rm]") };
  return el.dataset.focus || el.id === "q" ? { el, sec, control: el.dataset.focus || "search" } : null;
}
function restoreFocus(saved, all) {
  if (!saved || saved.el?.isConnected) return;
  if (saved.sec !== sec) {
    focusSearch();
    return;
  }
  if (saved.row) {
    focusRow(findRow(saved.row, all), saved.remove);
    return;
  }
  const findControl = (key) => [...document.querySelectorAll("[data-focus]")].find((el) => el.dataset.focus === key && !el.disabled);
  // Hộp xác nhận mở thì đưa focus tới nút huỷ (không vô tình xoá với Enter lần nữa).
  const alternate = { "clear:ask": "clear:cancel", "clear:cancel": "clear:ask", "clear:go": "clear:ask" };
  const el = findControl(saved.control) || findControl(alternate[saved.control]);
  if (el) el.focus({ preventScroll: true });
  else if (sec === "clear") (findControl("opt:history") || $('#nav [aria-current="page"]'))?.focus({ preventScroll: true });
  else focusSearch();
}

window.__dw = new Proxy({
  update(state) { S = state; setGlassPic(state.settings.glass_pic, state.settings.glass_own); setLook(state.settings.look); theme(); $("#ver").textContent = state.update && state.update.version ? "Deskway " + state.update.version : ""; },
  library(r) {
    if (!Object.hasOwn(data, r.kind) || (r.q !== undefined && r.q !== normalizedQuery())) return;
    data[r.kind] = r;
    if (r.kind === sec) render();
  },
  section(s) { if (s) go(s); },
  toast(m) { toast(m); if (sec !== "clear") load(); },
}, { get: (o, k) => o[k] || (() => {}) });

function theme() {
  const t = S && S.settings.theme;
  document.documentElement.dataset.theme = t === "light" || (t === "auto" && matchMedia("(prefers-color-scheme: light)").matches) ? "light" : "dark";
}

function go(s) {
  if (!NAV.some(([id]) => id === s)) s = "history";
  const saved = captureFocus(), changed = sec !== s;
  if (changed) confirmClear = false;
  sec = s; history.replaceState(null, "", "#" + s);
  const q = $("#q");
  q.placeholder = s === "bookmarks" ? T("Tìm dấu trang") : T("Tìm trong lịch sử");
  q.setAttribute("aria-label", q.placeholder);
  q.parentElement.style.visibility = s === "clear" ? "hidden" : "";
  q.disabled = s === "clear";
  if (s !== "clear" && data[s]?.q !== undefined && data[s].q !== normalizedQuery()) data[s] = null;
  if (changed) $("#main").scrollTo({ top: 0, behavior: "instant" });
  render(saved);
  // Nút xoá dữ liệu trong Lịch sử biến mất khi chuyển mục; không để focus rơi vào body.
  if (changed && s === "clear" && saved?.control === "go-clear") $("#main [data-hours].on")?.focus();
  else if (s === "clear" && saved?.el === q) focusSearch();
  load();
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
function item(it, meta, kind, occurrences) {
  const name = it.title || host(it.url);
  const rm = kind === "history" ? T("Xoá khỏi lịch sử") : T("Bỏ dấu trang");
  // Dấu trang cùng URL có thể đến từ nhiều thư mục, cả khi nhập trùng.
  const identity = JSON.stringify([kind, it.folder || "", it.url]);
  const occurrence = occurrences.get(identity) || 0;
  occurrences.set(identity, occurrence + 1);
  const key = JSON.stringify([kind, it.folder || "", it.url, occurrence]);
  return `<div class="item" data-row="${esc(key)}" data-url="${esc(it.url)}">
    <span class="meta num">${meta}</span>
    <a href="${esc(it.url)}" data-go="${esc(it.url)}" aria-label="${esc(name + " · " + host(it.url))}" aria-keyshortcuts="Enter Control+Enter Shift+Enter Delete ArrowUp ArrowDown Escape"><b>${esc(name)}</b><small>${esc(host(it.url))}</small></a>
    <button type="button" class="rm" data-rm="${kind}" title="${esc(rm)}" aria-label="${esc(rm + ": " + name)}">${X}</button></div>`;
}

function historyView() {
  const r = results();
  if (!r) return "";
  if (!r.items.length) return empty(query ? T("Không có trang nào khớp") : T("Lịch sử đang trống"), query ? "" : T("Các trang bạn mở sẽ hiện ở đây, mới nhất trước."));
  const occurrences = new Map();
  let h = "", last = "";
  for (const it of r.items) {
    const day = dayLabel(it.last);
    if (day !== last) { if (last) h += "</div>"; h += `<h3>${day}</h3><div class="card list">`; last = day; }
    const d = new Date(it.last * 1000);
    h += item(it, `${two(d.getHours())}:${two(d.getMinutes())}`, "history", occurrences);
  }
  h += "</div>";
  if (r.total > r.items.length) h += `<p class="note">${T("Đang hiện {n} trên {total} trang. Gõ vào ô tìm để thu hẹp.", { n: r.items.length, total: r.total })}</p>`;
  return h;
}

function bookmarksView() {
  const r = results();
  if (!r) return "";
  if (!r.items.length) return empty(query ? T("Không có dấu trang nào khớp") : T("Chưa có dấu trang"), query ? "" : T("Bấm Ctrl+D ở trang bất kỳ để lưu. Dấu trang nhập từ Opera, Chrome, Arc, Zen cũng nằm ở đây."));
  const groups = new Map();
  for (const it of r.items) { const f = it.folder || T("Lưu trong Deskway"); if (!groups.has(f)) groups.set(f, []); groups.get(f).push(it); }
  const occurrences = new Map();
  let h = "";
  for (const [f, list] of groups) h += `<h3>${esc(f)} <span class="num faint">${list.length}</span></h3><div class="card list">${list.map((it) => item(it, "", "bookmarks", occurrences)).join("")}</div>`;
  return h;
}

function clearView() {
  const box = (k, label, help) => `<label class="row check"><input type="checkbox" data-opt="${k}" data-focus="opt:${k}" aria-label="${esc(label)}" aria-describedby="clear-help-${k}" ${clearOpt[k] ? "checked" : ""}><span class="txt"><b>${label}</b><small id="clear-help-${k}">${help}</small></span></label>`;
  const ranges = [[1, T("1 giờ qua")], [24, T("24 giờ qua")], [168, T("7 ngày qua")], [0, T("Mọi lúc")]];
  const any = clearOpt.history || clearOpt.cookies || clearOpt.cache || clearOpt.site_data;
  return `<div class="card">
    <div class="row"><div class="txt"><b>${T("Khoảng thời gian")}</b><small>${T("Áp cho lịch sử. Cookie, bộ nhớ đệm và dữ liệu trang xoá ở mọi không gian khi mở lại Deskway.")}</small></div>
      <div class="seg" role="group" aria-label="${esc(T("Khoảng thời gian"))}">${ranges.map(([v, l]) => `<button type="button" class="${clearOpt.hours === v ? "on" : ""}" data-hours="${v}" data-focus="hours:${v}" aria-pressed="${clearOpt.hours === v}" aria-label="${esc(l)}">${l}</button>`).join("")}</div></div>
    ${box("history", T("Lịch sử duyệt web"), T("Các trang đã mở và tab vừa đóng"))}
    ${box("cache", T("Ảnh và file trong bộ nhớ đệm"), T("Xoá khi mở lại Deskway. Trang có thể tải chậm hơn một chút"))}
    ${box("cookies", T("Cookie"), T("Xoá khi mở lại Deskway. Bạn sẽ bị đăng xuất khỏi hầu hết các trang"))}
    ${box("site_data", T("Dữ liệu trang lưu trên máy"), T("Bộ nhớ của trang, dữ liệu ngoại tuyến. Xoá khi mở lại Deskway"))}
  </div>
  <div class="actions">${confirmClear
    ? `<span class="warn" id="clear-warning" role="alert">${clearOpt.cookies ? T("Xoá cookie sẽ đăng xuất bạn ở mọi không gian khi mở lại Deskway. Không hoàn tác được.") : (clearOpt.cache || clearOpt.site_data) ? T("Dữ liệu đã chọn sẽ bị xoá ở mọi không gian khi mở lại Deskway. Không hoàn tác được.") : T("Không hoàn tác được.")}</span><button type="button" class="btn quiet" data-clear="cancel" data-focus="clear:cancel" aria-label="${esc(T("Thôi"))}" aria-describedby="clear-warning">${T("Thôi")}</button><button type="button" class="btn primary" data-clear="go" data-focus="clear:go" aria-label="${esc(T("Xoá"))}" aria-describedby="clear-warning">${T("Xoá")}</button>`
    : `<button type="button" class="btn primary" data-clear="ask" data-focus="clear:ask" aria-label="${esc(T("Xoá dữ liệu"))}" ${any ? "" : "disabled"}>${T("Xoá dữ liệu")}</button>`}</div>`;
}

function empty(title, help) { return `<div class="empty"><b>${title}</b>${help ? `<small>${help}</small>` : ""}</div>`; }

function render(saved = captureFocus()) {
  const nav = $("#nav"), main = $("#main");
  if (!nav.hasChildNodes()) {
    nav.setAttribute("aria-label", T("Thư viện"));
    nav.innerHTML = NAV.map(([id, label, key, icon]) => `<a href="#${id}" data-nav="${id}" aria-label="${esc(label)}"><svg viewBox="0 0 24 24" aria-hidden="true">${icon}</svg>${label}</a>`).join("");
  }
  for (const el of nav.children) {
    const current = el.dataset.nav === sec;
    el.classList.toggle("on", current);
    if (current) el.setAttribute("aria-current", "page");
    else el.removeAttribute("aria-current");
  }
  const [, title, key] = NAV.find(([id]) => id === sec);
  const r = results();
  const body = sec === "clear" ? clearView() : !r ? empty(T("Đang tìm…"), "") : sec === "history" ? historyView() : bookmarksView();
  const tools = sec === "history" && r && r.items.length && !query ? `<button type="button" class="btn quiet" data-goclear data-focus="go-clear" aria-label="${esc(T("Xoá dữ liệu duyệt"))}">${T("Xoá dữ liệu duyệt")}</button>` : "";
  const hint = sec !== "clear" ? `<p class="lib-keys note">${T("↑/↓: chuyển mục · Enter: mở · Ctrl+Enter: mở nền · Shift+Enter: xem nhanh · Delete: xoá · Esc: tìm")}</p>` : "";
  const scroll = main.scrollTop;
  $("#content").innerHTML = `<section><div class="head"><h2>${title}${key ? `<span class="key" aria-hidden="true">${key.split(" ").map((k) => `<kbd>${k}</kbd>`).join("")}</span>` : ""}</h2>${tools}</div>${hint}${body}</section>`;
  main.scrollTo({ top: scroll, behavior: "instant" });
  const all = rows();
  if (sec !== "clear" && r) {
    if (selected[sec]) rememberRow(findRow(selected[sec], all), all);
    if (saved?.sec === sec && saved.row) rememberRow(findRow(saved.row, all), all);
  }
  const status = r ? (r.total > r.items.length
    ? T("{n} kết quả, đang hiện {shown}", { n: r.total, shown: r.items.length })
    : T("{n} kết quả", { n: r.items.length })) : sec === "clear" ? "" : T("Đang tìm…");
  if ($("#results").textContent !== status) $("#results").textContent = status;
  restoreFocus(saved, all);
}

// Xoá theo URL: vỏ cũng xoá mọi dấu trang trùng URL, kể cả khác thư mục.
function removeRow(row) {
  const all = rows(), index = all.indexOf(row), url = row.dataset.url;
  const survives = (r) => r.dataset.url !== url;
  const next = all.slice(index + 1).find(survives) || all.slice(0, index).reverse().find(survives);
  const remaining = all.filter(survives), saved = captureFocus();
  const focus = saved?.row ? { sec, row: next ? { key: next.dataset.row, index: remaining.indexOf(next) } : null, control: "search" } : saved;
  rememberRow(next, remaining);
  const r = data[sec];
  if (r) {
    const items = r.items.filter((it) => it.url !== url);
    data[sec] = { ...r, items, total: Math.max(0, r.total - r.items.length + items.length) };
  }
  // Vẽ và đặt focus trước khi gửi; lời đáp từ vỏ có thể đến ngay.
  render(focus);
  send({ cmd: sec === "history" ? "history_remove" : "bookmark_remove", url });
  // Giữ bộ lọc hiện tại và bù mục lịch sử thứ 500 nếu còn.
  if (sec === "history" || normalizedQuery()) load();
}

function openRow(el, ctrl, shift) {
  // Shift+bấm: xem nhanh bằng Glance, như Zen.
  if (shift) return send({ cmd: "glance", url: el.dataset.go });
  return send({ cmd: "new", url: el.dataset.go, background: ctrl });
}

function toast(msg) {
  const t = $("#toast");
  t.textContent = msg; t.hidden = false;
  clearTimeout(toast.t); toast.t = setTimeout(() => (t.hidden = true), 2600);
}

let qt = 0;
$("#q").addEventListener("input", (e) => {
  const before = normalizedQuery();
  query = e.target.value;
  clearTimeout(qt);
  // Không cho phím Delete/Enter thao tác nhầm trên kết quả của chữ tìm trước.
  if (before !== normalizedQuery()) render();
  qt = setTimeout(load, 120);
});
document.addEventListener("focusin", (e) => {
  const row = e.target.closest(".item");
  if (row) rememberRow(row);
});
document.addEventListener("keydown", (e) => {
  if (e.defaultPrevented || e.isComposing || e.keyCode === 229) return;
  const active = document.activeElement, row = active.closest(".item");
  if (e.key === "Escape") {
    e.preventDefault();
    if (sec === "clear" && confirmClear) { confirmClear = false; render(); }
    else if (active.id === "q") { $("#q").value = ""; query = ""; clearTimeout(qt); if (!results()) render(); load(); }
    else focusSearch();
    return;
  }
  if (sec !== "clear" && ((e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === "f") ||
      (e.key === "/" && !e.ctrlKey && !e.altKey && !e.metaKey && active.tagName !== "INPUT"))) {
    e.preventDefault(); focusSearch(true); return;
  }
  if (!e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
    if (row || (active.id === "q" && sec !== "clear")) {
      const all = rows();
      if (!all.length) return;
      e.preventDefault();
      const next = row ? all[Math.max(0, Math.min(all.length - 1, all.indexOf(row) + (e.key === "ArrowDown" ? 1 : -1)))]
        : findRow(selected[sec], all) || all[e.key === "ArrowDown" ? 0 : all.length - 1];
      focusRow(next);
      return;
    }
    if (active.matches("[data-nav]")) {
      e.preventDefault();
      const target = e.key === "ArrowDown" ? active.nextElementSibling : active.previousElementSibling;
      target?.focus();
      return;
    }
  }
  if (row && !e.altKey && !e.metaKey) {
    if (e.key === "Delete" && !e.ctrlKey && !e.shiftKey) {
      e.preventDefault();
      if (!e.repeat) removeRow(row);
    } else if (e.key === "Enter" && active.matches("[data-go]")) {
      e.preventDefault();
      if (!e.repeat) openRow(active, e.ctrlKey, e.shiftKey);
    }
  }
});
document.addEventListener("click", (e) => {
  const at = (s) => e.target.closest(s);
  let el;
  if ((el = at("[data-nav]"))) { e.preventDefault(); return go(el.dataset.nav); }
  if (at("[data-goclear]")) return go("clear");
  if ((el = at("[data-rm]"))) {
    return removeRow(el.closest(".item"));
  }
  if ((el = at("[data-go]"))) {
    e.preventDefault();
    return openRow(el, e.ctrlKey || e.button === 1, e.shiftKey);
  }
  if ((el = at("[data-hours]"))) { clearOpt.hours = +el.dataset.hours; confirmClear = false; return render(); }
  if ((el = at("[data-clear]"))) {
    const a = el.dataset.clear;
    if (a === "ask") confirmClear = true;
    if (a === "cancel") confirmClear = false;
    if (a === "go") { confirmClear = false; send({ cmd: "clear_data", ...clearOpt }); data.history = null; if (clearOpt.history) selected.history = null; }
    return render();
  }
});
document.addEventListener("change", (e) => {
  const o = e.target.closest("[data-opt]");
  if (o) { clearOpt[o.dataset.opt] = o.checked; confirmClear = false; render(); }
});
matchMedia("(prefers-color-scheme: light)").addEventListener("change", theme);

// ---------------- Chế độ xem thử (mở file trong trình duyệt thường) ----------------
const demoRemoved = { history: new Set(), bookmarks: new Set() };
function demo(cmd) {
  if (cmd.cmd === "history_remove" || cmd.cmd === "bookmark_remove") {
    demoRemoved[cmd.cmd === "history_remove" ? "history" : "bookmarks"].add(cmd.url);
    return;
  }
  const now = Date.now() / 1000;
  if (cmd.cmd === "library_query" && cmd.kind === "history") {
    const it = [["VnExpress", "https://vnexpress.net/", 0.1], ["Deskmark", "https://deskmark.cv/", 0.6], ["GitHub", "https://github.com/", 1.4], ["Zalo Web", "https://chat.zalo.me/", 3], ["Dantri", "https://dantri.com.vn/", 26], ["YouTube", "https://www.youtube.com/", 27.5], ["Wikipedia", "https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam", 52]];
    const items = it.filter(([t, u]) => !demoRemoved.history.has(u) && (!cmd.q.trim() || (t + u).toLowerCase().includes(cmd.q.trim().toLowerCase()))).map(([title, url, h]) => ({ title, url, last: now - h * 3600, visits: 3 }));
    return __dw.library({ kind: "history", q: cmd.q.trim().toLowerCase(), items, total: items.length });
  }
  if (cmd.cmd === "library_query") {
    const items = [["Deskmark", "https://deskmark.cv/", ""], [T("Dịch vụ công quốc gia"), "https://dichvucong.gov.vn/", "Speed Dial"], ["Zalo Web", "https://chat.zalo.me/", "Speed Dial"], ["GitHub", "https://github.com/", T("Thanh dấu trang")]].map(([title, url, folder]) => ({ title, url, folder }));
    const q = cmd.q.trim().toLowerCase();
    const filtered = items.filter((it) => !demoRemoved.bookmarks.has(it.url) && (!q || (it.title + it.url).toLowerCase().includes(q)));
    return __dw.library({ kind: "bookmarks", q, items: filtered, total: filtered.length });
  }
  if (cmd.cmd === "clear_data") return toast(T("Đã nhận yêu cầu xoá dữ liệu duyệt"));
}
if (!native) { S = { settings: { theme: new URLSearchParams(location.search).get("theme") || "dark", look: new URLSearchParams(location.search).get("look") || "frost" }, update: { version: "0.1.32" } }; __dw.update(S); }
go(sec);
if (native) send({ cmd: "library_query", kind: "section" });
