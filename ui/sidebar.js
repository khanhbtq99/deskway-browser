// Deskway: thanh bên. JavaScript thuần, không thư viện, vẽ lại tối đa 60 lần/giây.
"use strict";

// Cửa sổ con của thanh bên (thanh địa chỉ trên trang, gợi ý, bảng nổi): trang trống cùng tiến trình,
// thanh bên tự vẽ vào. Các phần tử được dời sang đó vẫn giữ trình xử lý sự kiện của mình; trình xử lý
// gắn trên cả document được gắn lại cho từng cửa sổ con, và $ tìm cả trong các cửa sổ con.
const POPS = {};
const DOC_EVENTS = [];
// Lỗi JS gần nhất của thanh bên (bài thử đọc qua test_note).
window.__dwErrs = [];
window.addEventListener("error", (e) => { if (__dwErrs.length < 10) __dwErrs.push(String(e.message) + " @" + (e.lineno || "")); });
// Trạng thái các phần vẽ sau (khai báo sớm vì render() chạy ngay khi tải).
let topOn = false, sugObs = null, permFloated = false, prewakeT = 0, prewakeId = null;
const HOME = {};
let deskMode = "space", OV = null, ovAsked = new Set(), ovT = 0, ovDrag = null, ovDel = null, ovUndo = null;
{
  const add = document.addEventListener.bind(document);
  document.addEventListener = (t, f, o) => { DOC_EVENTS.push([t, f, o]); return add(t, f, o); };
}
function popFind(s) {
  for (const k in POPS) { const d = POPS[k].doc; if (d) { const e = d.querySelector(s); if (e) return e; } }
  return null;
}
const $ = (s) => document.querySelector(s) || popFind(s);
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
// Dấu "đang ngủ": Frost dùng bông tuyết, Calm Workspace dùng mặt trăng.
const sleepIcon = () => (calm() ? ICON.moon : ICON.snow);
const COLORS = ["violet", "blue", "cyan", "green", "yellow", "orange", "red", "pink"];
const COLOR_NAME = { violet: T("Tím"), blue: T("Xanh lam"), cyan: T("Xanh ngọc"), green: T("Xanh lá"), yellow: T("Vàng"), orange: T("Cam"), red: T("Đỏ"), pink: T("Hồng") };
const ICON = {
  sound: '<svg viewBox="0 0 24 24"><path d="M4 9.5v5h3.5L12 18V6L7.5 9.5H4z"/><path d="M15.5 9.5a3.5 3.5 0 0 1 0 5M18 7a7 7 0 0 1 0 10"/></svg>',
  muted: '<svg viewBox="0 0 24 24"><path d="M4 9.5v5h3.5L12 18V6L7.5 9.5H4z"/><path d="m16 10 4 4m0-4-4 4"/></svg>',
  close: '<svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18"/></svg>',
  eye: '<svg viewBox="0 0 24 24"><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/></svg>',
  snow: '<svg viewBox="0 0 24 24"><path d="m10 20-1.25-2.5L6 18"/><path d="M10 4 8.75 6.5 6 6"/><path d="m14 20 1.25-2.5L18 18"/><path d="m14 4 1.25 2.5L18 6"/><path d="m17 21-3-6h-4"/><path d="m17 3-3 6 1.5 3"/><path d="M2 12h6.5L10 9"/><path d="m20 10-1.5 2 1.5 2"/><path d="M22 12h-6.5L14 15"/><path d="m4 10 1.5 2L4 14"/><path d="m7 21 3-6-1.5-3"/><path d="m7 3 3 6h4"/></svg>',
  moon: '<svg viewBox="0 0 24 24"><path d="M19.5 14.2A8 8 0 0 1 9.8 4.5a8 8 0 1 0 9.7 9.7z"/></svg>',
  reload: '<svg viewBox="0 0 24 24"><path d="M20 12a8 8 0 1 1-2.3-5.6L20 8.7"/><path d="M20 3.5v5.2h-5.2"/></svg>',
  search: '<svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>',
  plus: '<svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg>',
  desk: '<svg viewBox="0 0 24 24"><rect x="3" y="4" width="8" height="7" rx="1.5"/><rect x="13" y="4" width="8" height="7" rx="1.5"/><rect x="3" y="13" width="8" height="7" rx="1.5"/><rect x="13" y="13" width="8" height="7" rx="1.5"/></svg>',
  lock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
  chev: '<svg class="chev" viewBox="0 0 24 24"><path d="m6 9 6 6 6-6"/></svg>',
};
// Biểu tượng không gian: nét mảnh, một bộ. Dữ liệu cũ hoặc nhập từ Arc/Zen có thể là emoji, đổi sang tên ở đây.
const SPACE_ICONS = {
  home: '<path d="M4 10.5 12 4l8 6.5"/><path d="M6 9v11h12V9"/><path d="M10 20v-5h4v5"/>',
  work: '<rect x="3" y="7" width="18" height="13" rx="2"/><path d="M8.5 7V5.5A1.5 1.5 0 0 1 10 4h4a1.5 1.5 0 0 1 1.5 1.5V7M3 13h18"/>',
  book: '<path d="M5 4.5A1.5 1.5 0 0 1 6.5 3H19v15H6.5A1.5 1.5 0 0 0 5 19.5z"/><path d="M5 19.5A1.5 1.5 0 0 0 6.5 21H19v-3"/>',
  game: '<rect x="2.5" y="7" width="19" height="11" rx="4"/><path d="M7 12.5h4M9 10.5v4"/><path d="M15.5 11.5h.01M17.5 13.5h.01"/>',
  music: '<path d="M9 18V5l11-2v13"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="17.5" cy="16" r="2.5"/>',
  shop: '<circle cx="9" cy="20" r="1.2"/><circle cx="18" cy="20" r="1.2"/><path d="M2.5 3.5h2.8l2.4 11.2a1.5 1.5 0 0 0 1.5 1.3h8.6a1.5 1.5 0 0 0 1.5-1.2L21 7.5H6"/>',
  travel: '<path d="M3 13.5 21 6l-4 14-4.5-5.5z"/><path d="M12.5 14.5 21 6"/>',
  idea: '<path d="M9 18h6M10 21h4"/><path d="M12 3a6 6 0 0 0-3.5 10.9V16h7v-2.1A6 6 0 0 0 12 3z"/>',
  lab: '<path d="M10 3v6.5L4.8 18.6A1.6 1.6 0 0 0 6.2 21h11.6a1.6 1.6 0 0 0 1.4-2.4L14 9.5V3M8.5 3h7M7.2 15h9.6"/>',
  heart: '<path d="M12 20s-7.5-4.6-7.5-10A4.5 4.5 0 0 1 12 7.2 4.5 4.5 0 0 1 19.5 10c0 5.4-7.5 10-7.5 10z"/>',
  private: '<path d="M3 11h18M5.5 11l1.6-5.2A1.5 1.5 0 0 1 8.5 4.8h7a1.5 1.5 0 0 1 1.4 1L18.5 11"/><circle cx="7.5" cy="16" r="2.8"/><circle cx="16.5" cy="16" r="2.8"/><path d="M10.3 16h3.4"/>',
  folder: '<path d="M3 7.5A1.5 1.5 0 0 1 4.5 6H9l2 2h8.5A1.5 1.5 0 0 1 21 9.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5z"/>',
};
const EMOJI_ICON = { "🏠": "home", "💼": "work", "📚": "book", "🎮": "game", "🎵": "music", "🛒": "shop", "✈️": "travel", "💡": "idea", "🧪": "lab", "❤️": "heart" };
const ICONS = Object.keys(SPACE_ICONS).filter((k) => k !== "private");
const SPACE_ICON_NAME = { home: T("Nhà"), work: T("Công việc"), book: T("Sách"), game: T("Trò chơi"), music: T("Âm nhạc"), shop: T("Mua sắm"), travel: T("Du lịch"), idea: T("Ý tưởng"), lab: T("Thí nghiệm"), heart: T("Trái tim"), folder: T("Thư mục") };
function spaceIcon(sp) {
  const key = SPACE_ICONS[sp.icon] ? sp.icon : EMOJI_ICON[sp.icon];
  if (key) return `<svg viewBox="0 0 24 24">${SPACE_ICONS[key]}</svg>`;
  // Emoji tự chọn, như Zen.
  if (sp.icon && /[^\x00-\x7F]/.test(sp.icon) && [...sp.icon].length <= 4) return `<span class="emo">${esc(sp.icon)}</span>`;
  return `<span>${esc((sp.name || "?").charAt(0).toUpperCase())}</span>`;
}

// Cầu nối tới vỏ Rust. Không có (mở file trong trình duyệt thường) thì chạy chế độ xem thử.
const native = window.deskway;
function send(cmd) {
  if (cmd.cmd === "panel" || cmd.cmd === "open_settings") closeSidebarMenu();
  if (native) native.send(JSON.stringify(cmd));
  else demo.handle(cmd);
}

// trạng thái mới nhất từ vỏ
let S = null, barContext = null;
let barMode = null;     // null | "go" | "new" | "find"
let lastFind = "";
let sugItems = [];
let sugSel = 0;
let barEpoch = 0, barBlurT = 0;
let sugEpoch = 0, sugQuery = null, sugReady = -1, sugInFlight = null, sugQueued = null;
let dragTab = null;
// Đang giữ chuột trái trên một tab (có thể sắp kéo).
let holdTab = false;
// id đảo đang đổi tên
let renaming = null;
let pendingRender = false;
let extList = [];
let panelMode = "settings";
const importState = { sources: [], scanned: false, busy: null, result: null };
const pwState = { loaded: false, count: 0, sites: [], msg: null, open: false, confirm: false };

window.__dw = {
  mem(d) { MEM = d || { tabs: {}, total: 0 }; renderMem(); if (S && calm()) sendNewtab(); },
  closeBar: () => { $("#bar-input").blur(); closeBar(); },
  update(state) {
    const context = { active: state.active, space: state.space?.id, panel: state.panel ?? null };
    const tabChanged = !!barContext && (barContext.active !== context.active || barContext.space !== context.space);
    const panelChanged = !!barContext && barContext.panel !== context.panel;
    barContext = context;
    S = state;
    if (tabChanged || panelChanged) closeSidebarMenu();
    if (tabChanged && barMode === "new") closeBar(false);
    else if (tabChanged && barMode === "go") {
      // Gợi ý cũ có thể thuộc không gian khác; không giữ danh sách qua đổi tab.
      resetSuggestions($("#bar-input").value.trim());
    }
    try { for (const t of deskTabs()) if (t && t.favicon) favLearn(t.url, t.favicon); } catch (e) {}
    if (deskOpen && deskMode === "all") { clearTimeout(window.__ovReq); window.__ovReq = setTimeout(() => send({ cmd: "overview" }), 250); }
    // Đang giữ chuột trên một tab (chưa đủ xa để thành cú kéo): vẽ lại danh sách lúc này thay mất phần tử đang bấm,
    // Chromium huỷ cú kéo trước khi nó bắt đầu (kéo tab vào trang để chia màn hình không có gì xảy ra). Đợi nhả chuột.
    if (dragTab || renaming || holdTab) { pendingRender = true; return; }
    render();
  },
  suggestions(list) {
    // Rust trả danh sách local không kèm q. Chỉ gửi một yêu cầu local mỗi lúc,
    // nên xác định được phản hồi thuộc chữ nào mà không phải đổi cầu IPC.
    const request = sugInFlight;
    sugInFlight = null;
    if (request && currentSuggestionRequest(request)) {
      lastList = Array.isArray(list) ? list : [];
      sugReady = request.epoch;
      refreshSuggestions(true);
    }
    pumpSuggestions();
  },
  engineSuggest(q, list) {
    // Phản hồi mạng có q, chỉ nhận cho phiên/chữ hiện tại sau danh sách local.
    if (!barMode || barMode === "find" || sugReady !== sugEpoch ||
        sugQuery !== q || $("#bar-input").value.trim() !== q || !Array.isArray(list)) return;
    engine = { q, list };
    refreshSuggestions(true);
  },
  focusBar(mode) { openBar(mode); },
  toast(msg) { toast(msg); },
  cleared(n) { showUndo(n); },
  overview(d) { OV = d; if (deskOpen && deskMode === "all") renderDesk(); },
  thumb(tab, img) {
    if (deskWant.has(tab)) { deskWant.delete(tab); THUMBS[tab] = img || ""; deskSetThumb(tab); if (deskMode === "all") ovSoon(); return; }
    showPinPreview(tab, img);
  },
  deskThumb(tab, img) { THUMBS[tab] = img || ""; deskSetThumb(tab); },
  toggleDesk() { toggleDesk(); },
  windowActive(on) { document.body.classList.toggle("inactive", !on); if (!on) closeSidebarMenu(); syncFeatureHint(); },
  copy(text) {
    const ta = document.createElement("textarea");
    ta.value = text; document.body.append(ta); ta.select();
    let ok = false;
    try { ok = document.execCommand("copy"); } catch (e) {}
    ta.remove();
    toast(ok ? T("Đã chép địa chỉ") : T("Không chép được"));
  },
  findResult(count, active) {
    if (barMode !== "find") return;
    $("#shield").className = "shield find-count";
    // Chưa tới kết quả nào (vừa gõ): hiện tổng số và nhắc Enter, đừng hiện "0/2" dễ hiểu nhầm là không thấy.
    $("#shield").textContent = !count ? ($("#bar-input").value ? "0" : "") : active ? `${active}/${count}` : T("{n} kết quả", { n: count });
    $("#shield").title = count && !active ? T("Enter để tới kết quả đầu") : "";
  },
  extensions(list) { const changed = JSON.stringify(extList) !== JSON.stringify(list); extList = list; renderExts(); if (changed && $("#menu")?.dataset.extMenu && !$("#menu").hidden) { const m = $("#menu"), scroll = m.querySelector(".exlist")?.scrollTop || 0; m.innerHTML = extMenuHtml(); const l = m.querySelector(".exlist"); if(l) l.scrollTop = scroll; } if (!$("#panel").hidden) renderSettings(); },
  importers(list) { importState.sources = list; importState.scanned = true; if (!$("#panel").hidden) renderSettings(); },
  imported(r) {
    importState.busy = null;
    importState.result = r;
    const s = r.summary;
    toast(T("Đã nhập từ {source}: {spaces} không gian, {tabs} tab, {bookmarks} dấu trang, {history} mục lịch sử", { source: r.source, spaces: s.spaces, tabs: s.tabs, bookmarks: s.bookmarks, history: s.history }));
    if (!$("#panel").hidden) renderSettings();
  },
  passwords(sum, msg) {
    Object.assign(pwState, { loaded: true, count: sum.count, sites: sum.sites, confirm: false });
    if (msg) {
      pwState.msg = msg;
      toast(msg.ok && msg.imported ? msg.text + T(". Nhớ xoá file CSV vì nó chứa mật khẩu ở dạng chữ thường") : msg.text);
    }
    if (!$("#panel").hidden && panelMode === "settings") renderSettings();
  },
  find() { toast(T("Tìm trong trang: dùng Ctrl+F khi đang ở trang (đang hoàn thiện)")); },
};

// ---------------- Vẽ ----------------

// Kho biểu tượng trang theo tên miền, lấy từ mọi trang đã mở (không hỏi dịch vụ biểu tượng bên ngoài).
// Dùng ở mọi chỗ có biểu tượng: gợi ý, ô ghim, tab mới, mặt bàn, bảng RAM. Chưa biết thì mới dùng chữ cái.
let FAVS = {};
// Bản 0.2.140 trở về trước lưu cả biểu tượng và tab gần đây của không gian riêng tư vào localStorage.
// Không tách được phần nào là của không gian riêng tư, nên xoá một lần cả hai; biểu tượng sẽ học lại, tab mới tự ghi lại.
try { if (!localStorage.getItem("dw.clean1")) { localStorage.removeItem("dw.fav"); localStorage.removeItem("dw.nt"); localStorage.setItem("dw.clean1", "1"); } } catch (e) {}
try { FAVS = JSON.parse(localStorage.getItem("dw.fav") || "{}") || {}; } catch (e) { FAVS = {}; }
let favDirty = 0;
const baseDomain = (h) => { const p = h.split("."); return p.length > 2 && !/^\d+$/.test(p[p.length - 1]) ? p.slice(-2).join(".") : h; };
// Không gian riêng tư không để lại gì trên đĩa: không học biểu tượng, không lưu tab gần đây vào localStorage.
const privateNow = () => !!(S && S.space && S.space.profile === "private");
function favLearn(url, icon) {
  if (!icon || !/^https?:/.test(url || "") || /^data:,?$/.test(icon) || privateNow()) return;
  const h = hostOf(url); if (!h) return;
  if (FAVS[h] !== icon) { FAVS[h] = icon; favDirty = favDirty || setTimeout(favSave, 2000); }
  const b = baseDomain(h);
  if (b !== h && !FAVS[b]) { FAVS[b] = icon; favDirty = favDirty || setTimeout(favSave, 2000); }
}
function favSave() {
  favDirty = 0;
  const keys = Object.keys(FAVS);
  if (keys.length > 1500) for (const k of keys.slice(0, keys.length - 1500)) delete FAVS[k];
  try { localStorage.setItem("dw.fav", JSON.stringify(FAVS)); } catch (e) {}
}
// Biểu tượng đóng gói sẵn của các trang nhắn tin hay ghim ở đầu thanh bên: có ngay từ lần mở đầu, không chờ mạng
// (trang chưa đăng nhập hay chặn favicon.ico thì ô bị trống).
const FAV_KIT = { "messenger.com": "messenger", "chat.zalo.me": "zalo", "web.telegram.org": "telegram" };
function favFor(url) {
  const h = hostOf(url || ""); if (!h) return "";
  if (FAV_KIT[h]) return `icons/${FAV_KIT[h]}.png`;
  return FAVS[h] || FAVS[baseDomain(h)] || "";
}

// Biểu tượng tải hỏng: nhớ lại để các lần vẽ sau dùng chữ cái luôn, không nháy qua lại giữa ô trống và chữ.
const FAV_BAD = new Set();
window.addEventListener("online", () => FAV_BAD.clear());
document.addEventListener("error", (e) => {
  const im = e.target;
  if (!im || im.tagName !== "IMG" || !im.dataset || im.dataset.l == null) return;
  FAV_BAD.add(im.getAttribute("src"));
  im.replaceWith(Object.assign(im.ownerDocument.createElement("span"), { className: "fallback", textContent: im.dataset.l }));
}, true);

function fav(t, size = 16) {
  if ((!t.url || /newtab\.html/.test(t.url)) && !t.icon && !t.favicon) return `<svg class="nt-ico" viewBox="0 0 24 24" style="width:${size}px;height:${size}px"><circle cx="11" cy="11" r="6.5"/><path d="m20 20-4-4"/></svg>`;
  if (t.icon) return `<span class="emo" style="font-size:${size - 2}px">${esc(t.icon)}</span>`;
  if (!t.favicon && t.url) { const k = favFor(t.url); if (k) t = Object.assign({}, t, { favicon: k }); }
  // Chữ thay biểu tượng: lấy chữ đầu của tên trang (vnexpress.net -> V), không lấy chữ đầu tiêu đề ("Báo VnExpress" -> B).
  const host = /^https?:/.test(t.url || "") ? hostOf(t.url).replace(/^www\./, "") : "";
  const letter = esc((host || t.title || t.url || "?").charAt(0).toUpperCase());
  if (t.favicon && !FAV_BAD.has(t.favicon)) {
    return `<img src="${esc(t.favicon)}" width="${size}" height="${size}" alt="" data-l="${letter}">`;
  }
  return `<span class="fallback">${letter}</span>`;
}

// Trang trống có tên riêng, khác chữ trên nút "Tab mới" ngay phía trên nó (phiên cũ còn lưu tên "Tab mới").
const isBlank = (t) => !t.url || /newtab\.html/.test(t.url);
const tabName = (t) => t.label || (isBlank(t) ? T("Trang bắt đầu") : t.title || hostOf(t.url) || t.url);

// Khi cập nhật trạng thái từ Rust, danh sách được dựng lại. Chỉ giữ focus đã nhận bằng bàn phím,
// không xin focus từ trang khác hay lấy nét khỏi một ô đang nhập.
function sidebarFocus(root = document) {
  const doc = root.ownerDocument || root;
  const el = doc.activeElement;
  if (!el || !root.contains(el) || !el.dataset.sbKey || !el.matches(":focus-visible") || !doc.hasFocus()) return null;
  return { doc, el, key: el.dataset.sbKey, tab: el.closest("[data-tab]")?.dataset.tab };
}
function sidebarFocusRestore(state) {
  if (!state || state.el.isConnected || !state.doc.hasFocus() || state.doc.activeElement !== state.doc.body) return;
  const find = (key) => state.doc.querySelector(`[data-sb-key="${CSS.escape(key)}"]`);
  const focus = (el) => {
    if (!el || el.disabled || !el.getClientRects().length) return false;
    el.focus({ preventScroll: true });
    return state.doc.activeElement === el;
  };
  if (focus(find(state.key))) return;
  // Nút đóng chỉ hiện khi hàng đang có focus. Giữ đúng hàng trước rồi mới trả về nút.
  if (state.tab && focus(find("tab:" + state.tab))) {
    focus(find(state.key));
    return;
  }
  if (state.tab && (focus(find("tab:" + S.active)) || focus(state.doc.querySelector(".new-tab")))) return;
  if (state.key.startsWith("island-add:") && focus(find(state.key.replace("island-add:", "island:")))) {
    focus(find(state.key));
    return;
  }
  if (state.key.startsWith("space:")) focus(state.doc.querySelector(".sp.active"));
}
// Các tab đang mở dùng nút riêng, để nút đóng/tắt tiếng không nằm *trong* một nút khác.
function tabA11yName(t) {
  return esc(tabName(t) + (t.sleeping ? " · " + T("Đang ngủ") : "") + (t.shared ? T(" · mọi không gian") : ""));
}
// Liquid Glass: tab vừa ngủ thì băng mọc vào từ hai đầu, vừa dậy thì băng tan. Danh sách hay được vẽ lại mấy lượt liền,
// nên nhớ lúc bắt đầu để lượt vẽ sau chạy tiếp đúng chỗ, không đứt và không chạy lại từ đầu.
const ICE_MS = 700, iceRun = new Map();
/// Tab đã đóng hay ở không gian khác không còn được vẽ: bỏ các lượt băng đã hết giờ.
function iceTidy() { const now = performance.now(); for (const [id, r] of iceRun) if (now - r.at > ICE_MS) iceRun.delete(id); }
function iceStep(t) {
  if (document.documentElement.dataset.look !== "glass") return null;
  const now = performance.now(), want = t.sleeping ? "freeze" : "thaw", was = t.sleeping ? render.awake : render.asleep;
  let r = iceRun.get(t.id);
  if (was && was.has(t.id)) iceRun.set(t.id, r = { kind: want, at: now });
  if (r && (r.kind !== want || now - r.at > ICE_MS)) { iceRun.delete(t.id); r = null; }
  return r ? [r.kind, Math.round(now - r.at)] : null;
}
function tabRow(t, ctx) {
  if (!t) return "";
  const active = S.active === t.id;
  const split = S.split && S.split.includes(t.id);
  const detached = (S.detached || []).includes(t.id);
  const temp = tempsOn() ? tempOf(t) : "";
  const ice = iceStep(t), thaw = ice ? ice[0] === "thaw" : !t.sleeping && render.asleep && render.asleep.has(t.id);
  const cls = ["tab", active && "active", t.sleeping && "sleeping", split && "split", detached && "detached", temp && "t-" + temp, thaw && "thaw", ice && ice[0] === "freeze" && "freeze"].filter(Boolean).join(" ");
  return `<div class="${cls}" draggable="true" data-tab="${t.id}" data-ctx="${ctx}" title="${esc(tabName(t))}${isBlank(t) ? "" : "\n" + esc(t.url)}"${ice ? ` style="--ice-at:${-ice[1]}ms"` : ""}>
    <button type="button" class="tab-main" data-sb-key="tab:${t.id}" aria-label="${tabA11yName(t)}" aria-current="${active ? "page" : "false"}">
    <span class="fav">${t.url === "deskway://settings" ? `<svg class="gear" viewBox="0 0 24 24"><path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/></svg>` : fav(t)}${t.loading && !t.sleeping ? '<span class="spin"></span>' : ""}</span>
    <span class="title">${esc(tabName(t))}</span></button>
    ${t.muted ? `<button type="button" class="snd" data-mute="${t.id}" data-sb-key="mute:${t.id}" aria-label="${T("Bật tiếng tab")}: ${esc(tabName(t))}" title="${T("Đã tắt tiếng, bấm để bật")}">${ICON.muted}</button>` : t.audible ? `<button type="button" class="snd" data-mute="${t.id}" data-sb-key="mute:${t.id}" aria-label="${T("Tắt tiếng tab")}: ${esc(tabName(t))}" title="${T("Đang phát âm thanh, bấm để tắt tiếng")}">${ICON.sound}</button>` : ""}
    ${t.sleeping ? `<span class="zz ice" title="${T("Đang ngủ, không giữ RAM. Bấm vào là mở lại")}">${sleepIcon()}</span>` : temp ? `<i class="tdot" title="${esc(tempText(t, temp))}"></i>` : ""}
    <button type="button" class="x" data-close="${t.id}" data-sb-key="close:${t.id}" aria-label="${T("Đóng tab")}: ${esc(tabName(t))}" title="${T("Đóng (Ctrl+W)")}">${ICON.close}</button>
  </div>`;
}

function hexRgb(v) {
  v = (v || "").trim();
  const m = v.match(/^#([0-9a-f]{6})$/i);
  if (m) return [0, 2, 4].map((i) => parseInt(m[1].slice(i, i + 2), 16));
  const r = v.match(/rgba?\(([^)]+)\)/);
  return r ? r[1].split(",").slice(0, 3).map((x) => parseFloat(x)) : null;
}

// ---------------- Nhiệt độ tab ----------------
// Nóng: đang xem hoặc vừa dùng. Nguội dần theo thời gian để yên. Đóng băng: đã cho ngủ, không giữ RAM.
let MEM = { tabs: {}, total: 0 };
// Trang tab mới đọc trang ghim, tab gần đây và giao diện sáng tối từ đây (cùng nguồn trang).
function sendNewtab() {
  try {
    const host = (u) => { try { return new URL(u).host; } catch (e) { return ""; } };
    const tiles = S.space.pinned.map((t) => ({ title: t.label || t.title, url: t.pinUrl || t.url, favicon: t.favicon || favFor(t.pinUrl || t.url) }))
      .concat((S.settings.panels || []).map((p) => ({ title: p.name, url: p.url, favicon: favFor(p.url) || (host(p.url) ? `https://${host(p.url)}/favicon.ico` : "") })));
    const pick = (list) => list.sort((a, b) => (b.lastActive || 0) - (a.lastActive || 0)).slice(0, 5)
      .map((t) => ({ id: t.id, title: t.label || t.title, url: t.url, favicon: t.favicon || favFor(t.url), at: t.lastActive || 0, sleeping: !!t.sleeping }));
    const web = deskTabs().filter((t) => t.url && /^https?:/.test(t.url) && t.id !== S.active);
    const data = { theme: document.documentElement.dataset.theme, look: lookOf(S.settings.look), pinned: tiles };
    // Liquid Glass: trang tab mới dùng cùng ảnh nền.
    if (data.look === "glass") Object.assign(data, { pic: S.settings.glass_pic, own: S.settings.glass_own });
    if (calm()) {
      // Con số đổi liên tục nên chỉ gửi khi đang đứng ở trang tab mới.
      const s = S.stats || {};
      Object.assign(data, { recent: pick(web.filter((t) => !t.sleeping)), asleep: pick(web.filter((t) => t.sleeping)) });
      if (!S.activeUrl || /newtab\.html/.test(S.activeUrl)) data.stat = { awake: s.awake || 0, asleep: Math.max(0, (s.tabs || 0) - (s.awake || 0)), mb: MEM.total || 0 };
    } else data.recent = pick(web);
    const nt = JSON.stringify(data);
    if (nt !== sendNewtab.last) { sendNewtab.last = nt; if (!privateNow()) localStorage.setItem("dw.nt", nt); send({ cmd: "newtab_data", data: nt }); }
  } catch (e) {}
}
function tempsOn() { return !S || !S.settings || S.settings.tab_temps !== false; }
function tempOf(t) {
  if (t.sleeping) return "frozen";
  if (S.active === t.id || (S.split || []).includes(t.id)) return "hot";
  if (!t.lastActive) return "warm";
  const age = Date.now() / 1000 - t.lastActive;
  const m = Math.max(5, (S.settings && S.settings.sleep_minutes) || 30) * 60;
  if (age < Math.min(300, m / 6)) return "hot";
  if (age < m / 2) return "warm";
  return "cool";
}
function agoText(t) {
  if (!t.lastActive) return "";
  const m = Math.floor((Date.now() / 1000 - t.lastActive) / 60);
  return m < 1 ? T("vừa dùng") : m < 60 ? T("{n} phút trước", { n: m }) : T("{n} giờ trước", { n: Math.floor(m / 60) });
}
function memText(id) {
  const m = MEM.tabs[id];
  if (!m) return "";
  return (m.shared ? "≈ " : "") + m.mb + " MB";
}
function tempText(t, temp) {
  const mb = memText(t.id);
  const word = { hot: T("Đang dùng"), warm: T("Vừa dùng"), cool: T("Để yên đã lâu, sắp được cho ngủ") }[temp] || "";
  return [word, agoText(t), mb && T("giữ {mb}", { mb })].filter(Boolean).join(" · ");
}
function spaceTabs() {
  const out = [];
  for (const t of (S.space.pinned || [])) if (!t.shared) out.push(t);
  for (const it of S.space.items) {
    if (it.kind === "tab") out.push(it.tab);
    else if (it.kind === "island") out.push(...it.tabs);
  }
  return out.filter(Boolean);
}
function renderMem() {
  const el = $("#mem");
  if (!el) return;
  if (!S || !tempsOn()) { el.hidden = true; closeMemPop(); return; }
  const tabs = spaceTabs();
  const live = tabs.filter((t) => !t.sleeping && MEM.tabs[t.id]).sort((a, b) => MEM.tabs[b.id].mb - MEM.tabs[a.id].mb);
  const asleep = tabs.filter((t) => t.sleeping).length;
  const approx = Object.values(MEM.tabs).some((m) => m.shared);
  const seg = live.map((t) => `<i class="seg-${tempOf(t)}" style="flex:${Math.max(1, MEM.tabs[t.id].mb)}"></i>`).join("");
  const here = live.reduce((a, t) => a + MEM.tabs[t.id].mb, 0);
  const other = Math.max(0, (MEM.total || 0) - here);
  // Phần RAM các tab đang ngủ từng giữ (đo ngay trước khi cho ngủ): đoạn băng ở cuối dải, không tính vào tổng.
  const saved = tabs.reduce((a, t) => a + (t.sleeping ? t.savedMb || 0 : 0), 0);
  el.hidden = false;
  if (calm()) {
    // Calm Workspace: một dòng chữ, bấm vào mới xem từng tab.
    // RAM tính cho tab ở mọi không gian, nên số tab ngủ cũng vậy; trang tab mới dùng đúng hai số này.
    const zz = S.stats ? Math.max(0, (S.stats.tabs || 0) - (S.stats.awake || 0)) : asleep;
    el.innerHTML = `<span class="ml">${T("RAM của tab")} <b class="num">${approx ? "≈ " : ""}${MEM.total || 0} MB</b>${zz ? T(" · {n} tab ngủ", { n: zz }) : ""}</span>${ICON.chev}`;
    el.classList.remove("has-saved");
    el.title = T("RAM các tab đang giữ{detail}. Bấm để xem từng tab", { detail: saved ? T(". {count} tab đang ngủ ở không gian này trước đó giữ khoảng {mb} MB", { count: asleep, mb: saved }) : "" });
    el.setAttribute("aria-label", el.title);
    if ($("#mempop")) renderMemPop();
    if (deskOpen) renderDesk();
    return;
  }
  el.innerHTML = `<div class="ml"><span><span class="lbl">RAM<span class="of"> ${T("của tab")}</span> </span><b class="num">${approx ? "≈ " : ""}${MEM.total || 0} MB</b></span>
    <span class="mi" ${saved ? `title="${T("{count} tab đang ngủ, trước khi ngủ giữ khoảng {mb} MB", { count: asleep, mb: saved })}"` : ""}>${!asleep ? "" : saved ? `${sleepIcon()}<span><span class="mn">${T("{n} tab", { n: asleep })} <span class="mz">${T("ngủ,")} </span></span>${T("đỡ {mb} MB", { mb: saved })}</span>` : sleepIcon() + T("{count} tab ngủ", { count: asleep })}</span></div>
    <div class="mbar">${seg}${other ? `<i class="seg-other" style="flex:${other}" title="${T("Tab ở không gian và cửa sổ khác")}"></i>` : ""}${saved ? `<i class="seg-saved" style="flex:${saved}"></i>` : ""}</div>`;
  el.classList.toggle("has-saved", !!saved);
  el.title = T("Bấm để xem từng tab giữ bao nhiêu RAM");
  el.setAttribute("aria-label", el.title);
  if ($("#mempop")) renderMemPop();
  if (deskOpen) renderDesk();
}
function renderMemPop() {
  let el = $("#mempop");
  if (!el) { closeSidebarMenu(); el = document.createElement("div"); el.id = "mempop"; el.className = "mempop"; document.body.appendChild(el); }
  document.body.classList.add("mem-open");
  const tabs = spaceTabs();
  const live = tabs.filter((t) => !t.sleeping).sort((a, b) => ((MEM.tabs[b.id] || {}).mb || 0) - ((MEM.tabs[a.id] || {}).mb || 0));
  const asleep = tabs.filter((t) => t.sleeping);
  const front = (id) => S.active === id || (S.split || []).includes(id);
  const row = (t) => {
    const temp = tempOf(t);
    const right = t.sleeping ? `<span class="mp-ice" title="${T("Đang ngủ")}">${sleepIcon()}</span>`
      : front(t.id) ? `<span class="mp-on" title="${T("Tab đang mở")}">${ICON.eye || "●"}</span>`
      : `<button class="mp-sleep" data-sleep="${t.id}" aria-label="${T("Cho tab này ngủ, trả RAM cho máy")}: ${esc(tabName(t))}" title="${T("Cho tab này ngủ, trả RAM cho máy")}">${sleepIcon()}</button>`;
    return `<div class="mp-row t-${temp}"><span class="fav">${fav(t)}</span><span class="mp-t">${esc(tabName(t))}<small>${esc(t.sleeping ? (t.savedMb ? T("đỡ {mb} MB", { mb: t.savedMb }) : T("không giữ RAM")) : agoText(t))}</small></span>
      <b class="num">${t.sleeping ? "0 MB" : (memText(t.id) || T("đang đọc"))}</b>${right}</div>`;
  };
  const can = live.filter((t) => !front(t.id)).length;
  const approx = Object.values(MEM.tabs).some((m) => m.shared);
  el.innerHTML = `<div class="mp-h"><strong>${T("RAM của {space}", { space: esc(S.space.name) })}</strong><span class="num">${MEM.total || 0} MB</span></div>
    <div class="mp-list">${live.map(row).join("")}${asleep.map(row).join("")}</div>
    ${approx ? `<div class="mp-note">${T("Số có dấu ≈ là ước lượng: vài tab dùng chung một tiến trình.")}</div>` : ""}
    ${MEM.app ? `<div class="mp-note">${T("Cả Deskway (giao diện, đồ hoạ, mạng và mọi tab): {mb} MB, gần với số Task Manager hiện.", { mb: MEM.app })}</div>` : ""}
    <div class="mp-f"><span>${T("Tự cho ngủ sau {minutes} phút để yên", { minutes: (S.settings && S.settings.sleep_minutes) || 0 })}</span>
    ${can ? `<button class="btn primary" data-act="sleep-all">${sleepIcon() + T("Cho ngủ {count} tab", { count: can })}</button>` : ""}</div>`;
}
function closeMemPop() { const el = $("#mempop"); if (el) el.remove(); document.body.classList.remove("mem-open"); }
document.addEventListener("click", (e) => {
  if (e.target.closest("#mem")) { if ($("#mempop")) closeMemPop(); else renderMemPop(); return; }
  const sl = e.target.closest("[data-sleep]");
  if (sl) { send({ cmd: "sleep", tab: +sl.dataset.sleep }); return; }
  if (e.target.closest('[data-act="sleep-all"]')) {
    for (const t of spaceTabs()) if (!t.sleeping && S.active !== t.id && !(S.split || []).includes(t.id)) send({ cmd: "sleep", tab: t.id });
    return;
  }
  if ($("#mempop") && !e.target.closest("#mempop")) closeMemPop();
});
document.addEventListener("keydown", (e) => { if (e.key === "Escape") closeMemPop(); });
// Chìa khoá: chưa lưu (Không, Không bao giờ) thì hỏi lại; đã lưu thì mở thẻ nhỏ "đã lưu", bấm lần nữa để đóng.
let keyCard = 0;
$("#bar-key").addEventListener("click", (e) => {
  e.stopPropagation();
  const b = $("#bar-key"), id = +b.dataset.id;
  if (!id) return;
  if (b.dataset.after === "saved") { keyCard = keyCard === id ? 0 : id; renderCards(); return; }
  send({ cmd: "login_reoffer", id });
});
// Nút của ô tìm trong trang: trước, sau, đóng. Giữ con trỏ trong ô gõ để gõ tiếp được ngay.
$("#findctl").addEventListener("mousedown", (e) => e.preventDefault());
$("#findctl").addEventListener("click", (e) => {
  const b = e.target.closest("[data-find]");
  if (!b || barMode !== "find") return;
  const v = $("#bar-input").value;
  if (b.dataset.find === "close") { $("#bar-input").blur(); closeBar(); return; }
  if (v) send({ cmd: "find", text: v, forward: b.dataset.find === "next", next: true });
  $("#bar-input").focus();
});
// Chấm nhiệt độ nguội dần theo thời gian: vẽ lại mỗi phút.
setInterval(() => { if (S && tempsOn() && !barMode) render(); }, 60000);

// Thanh lệnh nổi: báo chiều cao nội dung để khung co vừa ô lệnh và gợi ý.
// Đo chiều cao thật của ô lệnh và danh sách gợi ý (không theo khung đang có), để khung lớn lên được khi có gợi ý.
function reportBarHeight() {
  if (!document.body.classList.contains("centerbar")) return;
  const sug = $("#suggest");
  const h = Math.ceil($("#bar").getBoundingClientRect().height + (sug.hidden ? 0 : Math.min(sug.scrollHeight, 420) + 6) + 20);
  if (h !== reportBarHeight.last) { reportBarHeight.last = h; send({ cmd: "bar_height", px: h }); }
}
const barRO = new ResizeObserver(reportBarHeight);
barRO.observe(document.querySelector(".bar-wrap"));
barRO.observe(document.querySelector("#suggest"));
new MutationObserver(reportBarHeight).observe(document.querySelector("#suggest"), { childList: true, attributes: true, attributeFilter: ["hidden"] });

// ---------------- Mặt bàn ----------------
// Thu nhỏ ra: mọi tab của không gian thành các tờ (ảnh lưu sẵn, không phải trang đang chạy), đảo tab là một khoảng,
// đảo con là một chồng. Tờ mang nhiệt độ như thanh bên. Khung thanh bên phủ cả cửa sổ, trang web nằm nguyên bên dưới.
let deskOpen = false;
const THUMBS = {};
const deskWant = new Set();
// Ảnh từ Deskway là JPEG dạng base64 (bắt đầu bằng "/9j/"); bản xem trước ngoài ứng dụng dùng đường dẫn ảnh thường.
const imgSrc = (d) => !d ? "" : d.startsWith("data:") ? d : d.startsWith("/9j/") ? "data:image/jpeg;base64," + d : d;
function sbw() { return folded() ? 0 : ((S && S.settings && S.settings.sidebar_width) || 264); }
// Gợi ý nhỏ nằm trong luồng bố cục, không phủ trang web hoặc lấy focus.
let hintLocalSeen = 0, hintScope = "", hintShowing = "";
function syncFeatureHint() {
  const body = document.body;
  const valid = S?.space && S.space.profile !== "private" && !body.classList.contains("inactive");
  const compact = ["compact", "icons", "centerbar", "mem-open"].some(c => body.classList.contains(c));
  const kind = !valid ? "" : deskOpen ? (deskMode === "space" ? "desk" : "") :
    compact ? "" : S.peek ? "peek" : (S.split || []).length > 1 ? "split" : "";
  const scope = kind ? S.space.id + ":" + kind : "";
  if (scope !== hintScope) { hintScope = scope; hintShowing = ""; }
  const bit = { split: 1, peek: 2, desk: 4 }[kind] || 0;
  // #cards có thể đã dời sang popup native; mẹo phải luôn nằm trong thanh bên thật.
  const anchor = kind === "desk" ? $("#desk .dscroll") : document.querySelector("#pinned");
  let el = document.getElementById("feature-hint");
  if (!kind || !anchor || (!hintShowing && ((hintLocalSeen | (S.settings.feature_hints_seen || 0)) & bit))) {
    if (el) el.remove();
    return;
  }
  if (el && el.dataset.hint === kind && el.isConnected) return;
  if (el) el.remove();
  const text = kind === "split" ? T("Kéo vạch chia để chỉnh độ rộng. Chọn nút thu về trên trang để trở lại một tab.") :
    kind === "peek" ? T("Dùng nút mở thành tab nếu muốn giữ trang xem nhanh. Esc để đóng.") :
    T("Bấm một tờ để mở · Kéo tờ vào đảo để xếp lại · Ctrl+Shift+E bật tắt mặt bàn");
  el = document.createElement("div");
  el.id = "feature-hint";
  el.className = "feature-hint";
  el.dataset.hint = kind;
  el.innerHTML = `<span role="status">${esc(text)}</span><button type="button" class="btn" data-act="hint-close" data-sb-key="hint-close" aria-label="${T("Đóng gợi ý")}">${T("Đóng")}</button>`;
  anchor.before(el);
  hintShowing = kind;
  if (!(hintLocalSeen & bit)) {
    hintLocalSeen |= bit;
    send({ cmd: "feature_hint_seen", feature: kind });
  }
}
function closeFeatureHint() {
  hintShowing = "";
  document.getElementById("feature-hint")?.remove();
}
function toggleDesk() { deskOpen ? closeDesk() : openDesk(); }
function openDesk() {
  if (!S || deskOpen) return;
  window.__dw.closeTabSearch?.(false);
  closeMemPop();
  deskOpen = true;
  document.body.classList.add("desk");
  send({ cmd: "desk", on: true });
  popsForDesk();
  renderDesk();
  const el = $("#desk");
  if (el && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
    el.animate([{ opacity: 0, transform: "scale(1.015)" }, { opacity: 1, transform: "none" }], { duration: 200, easing: "cubic-bezier(.22, 1, .36, 1)" });
  }
  for (const t of deskTabs()) if (!(t.id in THUMBS)) { deskWant.add(t.id); send({ cmd: "thumb", tab: t.id }); }
}
function closeDesk(go) {
  if (!deskOpen) return;
  deskMode = "space"; ovDel = null;
  const finish = () => {
    if (go != null) send({ cmd: "activate", tab: go });
    deskOpen = false;
    document.body.classList.remove("desk");
    const d = $("#desk"); if (d) d.remove();
    const g = $("#desk-grow"); if (g) g.remove();
    send({ cmd: "desk", on: false });
    popsForDesk();
    syncFeatureHint();
  };
  const sh = go != null && document.querySelector(`.dsheet[data-desk-tab="${go}"] .th`);
  if (!sh || matchMedia("(prefers-reduced-motion: reduce)").matches) return finish();
  // Tờ lớn dần thành trang: ảnh của tờ phóng tới đúng chỗ trang sẽ hiện.
  const r = sh.getBoundingClientRect(), d = $("#desk").getBoundingClientRect();
  const g = document.createElement("div");
  g.id = "desk-grow";
  g.innerHTML = THUMBS[go] ? `<img src="${imgSrc(THUMBS[go])}">` : "";
  Object.assign(g.style, { left: r.left + "px", top: r.top + "px", width: r.width + "px", height: r.height + "px" });
  document.body.appendChild(g);
  $("#desk").classList.add("leaving");
  g.animate([{ left: r.left + "px", top: r.top + "px", width: r.width + "px", height: r.height + "px" },
    { left: d.left + "px", top: d.top + "px", width: d.width + "px", height: d.height + "px" }],
    { duration: 230, easing: "cubic-bezier(.22, 1, .36, 1)", fill: "forwards" }).onfinish = finish;
}
function deskTabs() {
  const out = [];
  for (const it of S.space.items) out.push(...(it.kind === "tab" ? [it.tab] : it.tabs));
  return out.filter(Boolean);
}
function deskSetThumb(tab) {
  const th = document.querySelector(`.dsheet[data-desk-tab="${tab}"] .th`);
  if (!th || !THUMBS[tab]) return;
  const ph = th.querySelector(".ph"); if (ph) ph.remove();
  let img = th.querySelector("img.shot");
  if (!img) { img = document.createElement("img"); img.className = "shot"; img.alt = ""; th.prepend(img); }
  img.src = imgSrc(THUMBS[tab]);
}
function hostName(u) { try { return new URL(u).hostname.replace(/^www\./, ""); } catch (e) { return ""; } }
function deskSheet(t) {
  const temp = tempsOn() ? tempOf(t) : "";
  const active = S.active === t.id;
  const mb = memText(t.id);
  const badge = !temp ? "" : t.sleeping ? `<span class="tb ice">${sleepIcon() + T("ngủ")}</span>` : mb ? `<span class="tb ${temp === "hot" ? "hot" : ""}">${mb}</span>` : "";
  const shot = THUMBS[t.id] ? `<img class="shot" src="${imgSrc(THUMBS[t.id])}" alt="">`
    : `<span class="ph"><span class="phf">${fav(t, 28)}</span><span>${esc(hostName(t.url) || tabName(t))}</span></span>`;
  return `<div class="dsheet ${active ? "on" : ""} ${temp ? "t-" + temp : ""}" data-desk-tab="${t.id}" draggable="true" title="${esc(t.title)}\n${esc(t.url)}">
    <div class="th">${shot}${t.sleeping ? '<i class="frost"></i>' : ""}${badge}</div>
    <div class="tt"><span class="fav">${fav(t)}</span><span class="n">${esc(tabName(t))}</span>
    <button class="dx" data-desk-close="${t.id}" title="${T("Đóng tab")}">${ICON.close}</button></div></div>`;
}
function renderDesk() {
  if (!deskOpen || !S) return;
  let el = $("#desk");
  if (!el) { el = document.createElement("div"); el.id = "desk"; document.body.appendChild(el); }
  document.body.style.setProperty("--sbw", sbw() + "px");
  if (deskMode === "all") { renderOverview(el); syncFeatureHint(); return; }
  const loose = S.space.items.filter((it) => it.kind === "tab").map((it) => it.tab);
  const isl = S.space.items.filter((it) => it.kind === "island");
  const tops = isl.filter((i) => !i.parent);
  const kids = (id) => isl.filter((i) => i.parent === id);
  const tabs = deskTabs();
  const asleep = tabs.filter((t) => t.sleeping).length;
  const pile = (i) => {
    const first = i.tabs[0];
    if (!first) return "";
    return `<div class="dpile" data-color="${esc(i.color)}" data-desk-tab="${first.id}" title="${esc(i.tabs.map((t) => t.title).join("\n"))}">
      <i class="pl"></i><i class="pl"></i>${deskSheet(first).replace('class="dsheet', 'class="dsheet inpile')}
      <span class="pn num">${i.tabs.length}</span><span class="pc"><i></i>${esc(i.name)}</span></div>`;
  };
  const zone = (i) => `<section class="dzone" data-color="${esc(i.color)}" data-desk-island="${i.id}">
    <div class="zl"><i></i>${esc(i.name)}<em>${T("{n} tab", { n: i.tabs.length })}</em></div>
    <div class="dgrid">${i.tabs.map(deskSheet).join("")}${kids(i.id).map(pile).join("")}</div></section>`;
  const scroll = el.querySelector(".dscroll") ? el.querySelector(".dscroll").scrollTop : 0;
  el.innerHTML = `<div class="dtop"><span class="dn">${spaceIcon(S.space)}${esc(S.space.name)}</span>
      <span class="dm">${T("{n} tab", { n: tabs.length })}${tops.length ? T(" · {count} đảo", { count: tops.length }) : ""}</span><span class="dsp"></span>
      ${tempsOn() ? `<span class="dm">${T("RAM của tab")} <b class="num">${MEM.total || 0} MB</b>${asleep ? T(" · {n} tab ngủ", { n: asleep }) : ""}</span>` : ""}
      <button class="dbtn" data-ov-open="1" title="${T("Mọi không gian cạnh nhau")}">${ICON.desk + T("Mọi không gian")}</button>
      <button class="dclose" data-act="desk" title="${T("Về trang (Esc)")}"><span class="kbd">Esc</span>${T("Về trang")}</button></div>
    <div class="dscroll">
      <div class="dgrid dloose" data-desk-loose="1">${loose.map(deskSheet).join("")}
        <button class="dnew" data-desk-new="1">${ICON.plus || "+"}<span>${T("Tab mới")}</span></button></div>
      ${tops.map(zone).join("")}
    </div>
    `;
  el.querySelector(".dscroll").scrollTop = scroll;
  syncFeatureHint();
}
// Thanh bên vẽ lại cả danh sách mỗi khi có tin mới (tab vừa dậy vì rê chuột, trang bắt đầu tải). Nếu lần vẽ đó
// rơi vào giữa lúc nhấn và nhả chuột thì phần tử lúc nhấn đã bị thay, trình duyệt gửi cú bấm cho khung cha và cú bấm
// mất (tab ngủ phải bấm hai lần). Nhớ chỗ nhấn; lúc nhả, nếu phần tử đó đã bị thay mà chuột gần như không dời,
// bấm hộ vào phần tử mới cùng loại, cùng số, trong cùng khung, và bỏ cú bấm lạc của trình duyệt.
const PRESS_ATTRS = ["data-close", "data-mute", "data-desk-close", "data-tab", "data-desk-tab", "data-ov-tab", "data-island-head", "data-island-add", "data-space"];
const PRESS_SEL = PRESS_ATTRS.map((a) => `[${a}]`).join(",");
let pressAt = null, pressEat = 0;
document.addEventListener("pointerdown", (e) => {
  holdTab = e.button === 0 && !!(e.target.closest && e.target.closest("[draggable='true'][data-tab]"));
}, true);
const holdEnd = () => {
  if (!holdTab) return;
  holdTab = false;
  // Cú kéo đã bắt đầu thì dragend vẽ lại; không thì vẽ phần đã để dành.
  if (pendingRender && dragTab == null) setTimeout(() => { if (pendingRender && dragTab == null && !holdTab) render(); }, 0);
};
document.addEventListener("pointerup", holdEnd, true);
document.addEventListener("pointercancel", holdEnd, true);
window.addEventListener("blur", holdEnd);
document.addEventListener("pointerdown", (e) => {
  pressAt = null;
  if (e.button !== 0 || !e.isPrimary || !e.target.closest) return;
  const el = e.target.closest(PRESS_SEL);
  if (!el || e.target.closest("input, textarea")) return;
  const attr = PRESS_ATTRS.find((a) => el.hasAttribute(a));
  const box = el.parentElement && el.parentElement.closest("[id]");
  pressAt = { el, attr, val: el.getAttribute(attr), box: box ? box.id : "", x: e.clientX, y: e.clientY, t: performance.now() };
}, true);
document.addEventListener("pointerup", (e) => {
  const p = pressAt; pressAt = null;
  if (!p || e.button !== 0 || p.el.isConnected) return;
  if (Math.abs(e.clientX - p.x) > 6 || Math.abs(e.clientY - p.y) > 6 || performance.now() - p.t > 1500) return;
  const box = p.box ? document.getElementById(p.box) : document;
  const twin = box && box.querySelector(`[${p.attr}="${CSS.escape(p.val)}"]`);
  if (!twin) return;
  // Cú bấm lạc của trình duyệt đến ngay sau pointerup, trong cùng lượt; hết lượt thì thôi nuốt.
  pressEat = 1; setTimeout(() => { pressEat = 0; }, 0);
  twin.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, view: window, clientX: e.clientX, clientY: e.clientY, button: 0, detail: 1, shiftKey: e.shiftKey, ctrlKey: e.ctrlKey, altKey: e.altKey, metaKey: e.metaKey }));
}, true);
document.addEventListener("click", (e) => {
  if (e.isTrusted && pressEat) { pressEat = 0; e.stopImmediatePropagation(); e.preventDefault(); }
}, true);
document.addEventListener("click", (e) => {
  if (!deskOpen) return;
  const x = e.target.closest("[data-desk-close]");
  if (x) { e.stopPropagation(); send({ cmd: "close", tab: +x.dataset.deskClose }); return; }
  if (e.target.closest("[data-desk-new]")) { closeDesk(); send({ cmd: "new" }); return; }
  const sh = e.target.closest("[data-desk-tab]");
  if (sh) { closeDesk(+sh.dataset.deskTab); return; }
}, true);
document.addEventListener("auxclick", (e) => {
  if (!deskOpen || e.button !== 1) return;
  const sh = e.target.closest(".dsheet[data-desk-tab]");
  if (sh) { e.preventDefault(); send({ cmd: "close", tab: +sh.dataset.deskTab }); }
});
document.addEventListener("keydown", (e) => {
  if (e.ctrlKey && e.shiftKey && (e.key === "E" || e.key === "e")) { e.preventDefault(); toggleDesk(); return; }
  if (deskOpen && deskMode === "all" && ovKey(e)) return;
  if (deskOpen && e.key === "Escape") { e.preventDefault(); closeDesk(); }
});
// Kéo tờ: thả vào đảo khác thì vào đảo đó, thả ra vùng tab lẻ thì ra khỏi đảo.
let deskDrag = null;
document.addEventListener("dragstart", (e) => {
  const sh = deskOpen && e.target.closest && e.target.closest(".dsheet[data-desk-tab]");
  if (!sh) return;
  deskDrag = +sh.dataset.deskTab; sh.classList.add("dragging");
  e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", String(deskDrag));
  e.stopPropagation();
}, true);
document.addEventListener("dragover", (e) => {
  if (deskDrag == null) return;
  const z = e.target.closest("[data-desk-island], [data-desk-loose]");
  document.querySelectorAll(".ddrop").forEach((x) => x !== z && x.classList.remove("ddrop"));
  if (z) { e.preventDefault(); z.classList.add("ddrop"); }
}, true);
document.addEventListener("drop", (e) => {
  if (deskDrag == null) return;
  const z = e.target.closest("[data-desk-island], [data-desk-loose]");
  e.preventDefault(); e.stopPropagation();
  if (z && z.dataset.deskIsland) {
    const i = S.space.items.find((x) => x.kind === "island" && x.id === +z.dataset.deskIsland);
    send({ cmd: "move", tab: deskDrag, space: S.space.id, target: { to: "island", island: +z.dataset.deskIsland, index: i ? i.tabs.length : 0 } });
  } else if (z) {
    send({ cmd: "move", tab: deskDrag, space: S.space.id, target: { to: "list", index: S.space.items.length } });
  }
}, true);
document.addEventListener("dragend", () => {
  if (deskDrag == null) return;
  deskDrag = null;
  document.querySelectorAll(".ddrop, .dsheet.dragging").forEach((x) => x.classList.remove("ddrop", "dragging"));
}, true);

function tintBg() {
  // Calm Workspace không nhuộm thanh bên theo màu không gian: màu chỉ ở chấm và biểu tượng.
  if (calm()) return "";
  // Liquid Glass: khung quanh trang web lấy màu của ảnh nền. Ảnh chưa nạp xong thì dùng màu lần trước.
  if (document.documentElement.dataset.look === "glass") {
    const k = "dw.frame." + document.documentElement.dataset.theme, c = window.DwGlass ? window.DwGlass.frame() : "";
    try { if (c) localStorage.setItem(k, c); return c || localStorage.getItem(k) || ""; } catch (e) { return c; }
  }
  const bg = hexRgb(getComputedStyle(document.documentElement).getPropertyValue("--bg"));
  const c = hexRgb(getComputedStyle($("#app")).getPropertyValue("--c"));
  if (!bg || !c) return "";
  // Kiểu A: chỉ ngả rất nhẹ theo màu không gian, nền vẫn trung tính.
  const k = parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--tint-k")) || (document.documentElement.dataset.theme === "light" ? 0.03 : 0.045);
  return `rgb(${bg.map((x, i) => Math.round(x + (c[i] - x) * k)).join(", ")})`;
}

// Nền thanh bên và khung quanh trang. Đứng riêng để Liquid Glass đổi màu khung khi ảnh nền đổi mà không dựng lại danh sách tab.
function chromeSync(pops) {
  const centered = document.body.classList.contains("centerbar");
  document.body.style.backgroundColor = centered || S.settings.spaceTint === false ? "" : tintBg();
  // Màu khung quanh trang web phải trùng màu nền thanh bên, như Zen: trang nổi thành một thẻ.
  const chrome = getComputedStyle(document.body).backgroundColor;
  if (!centered && chrome !== render.chrome) { render.chrome = chrome; send({ cmd: "chrome_color", color: chrome }); }
  if (pops) for (const k in POPS) popSync(POPS[k]);
}

// Đổi không gian thì danh sách tab trượt vào từ phía không gian mới, như Zen.
function slideSpace() {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const ids = S.spaces.map((x) => x.id);
  const dir = ids.indexOf(S.space.id) > ids.indexOf(render.space) ? 1 : -1;
  const [px, opacity, duration] = calm() ? [12, 0, 160] : [28, 0.25, 240];
  for (const sel of ["#list", "#pinned", ".space-head"]) {
    const el = $(sel);
    if (el) el.animate([{ transform: `translateX(${dir * px}px)`, opacity }, { transform: "none", opacity: 1 }],
      { duration, easing: "cubic-bezier(.22, 1, .36, 1)" });
  }
}

function stepSpace(dir) {
  if (!S || S.spaces.length < 2) return;
  send({ cmd: "space_step", dir });
}

// Ctrl+lăn chuột hoặc vuốt ngang trên thanh bên để đổi không gian, như Zen.
let swipeAcc = 0, swipeLock = 0;
document.addEventListener("wheel", (e) => {
  const horiz = Math.abs(e.deltaX) > Math.abs(e.deltaY) * 1.5;
  if (!e.ctrlKey && !horiz) return;
  e.preventDefault();
  const now = Date.now();
  if (now < swipeLock) return;
  swipeAcc += horiz ? e.deltaX : e.deltaY;
  if (Math.abs(swipeAcc) >= (horiz ? 90 : 40)) {
    stepSpace(swipeAcc > 0 ? 1 : -1);
    swipeAcc = 0; swipeLock = now + 450;
  }
}, { passive: false });

// Thanh bên thu gọn hiện thoáng rồi ẩn lại; đang hiện lâu hơn thì không rút ngắn.
let flashEnd = 0;
function flashSidebar(ms) {
  if (document.body.classList.contains("tab-search-open")) return;
  if (!flashT) send({ cmd: "peek", on: true });
  flashEnd = Math.max(flashT ? flashEnd : 0, Date.now() + ms);
  clearTimeout(flashT);
  flashT = setTimeout(() => { flashT = 0; if (!hover && !barMode && folded()) { send({ cmd: "peek", on: false }); render(); } }, flashEnd - Date.now());
}

function render() {
  if (!S) return;
  const keyboardFocus = sidebarFocus();
  pendingRender = false;
  const st = S.settings || {};
  // Khung xem nhanh che trang: thẻ nổi của trang tạm ẩn.
  const cb = document.body.classList.contains("centerbar");
  if (!!S.peek !== render.peek || cb !== render.cb) { render.peek = !!S.peek; render.cb = cb; popsForDesk(); }
  if (topOn) requestAnimationFrame(topDragSync);
  // Bảng Boost đóng khi sang trang khác.
  if (boostHost && hostOf(S.activeUrl || "") !== boostHost) closeBoost();
  if ($("#siteinfo") && (!siteInfoTarget || S.active !== siteInfoTarget.tab || S.activeUrl !== siteInfoTarget.url || (S.activeProfile || "") !== siteInfoTarget.profile)) closeSiteInfo();
  // Mod giao diện: CSS riêng của người dùng cho thanh bên.
  let us = document.getElementById("user-css");
  if (!us) { us = document.createElement("style"); us.id = "user-css"; document.head.appendChild(us); }
  if (us.textContent !== (st.ui_css || "")) us.textContent = st.ui_css || "";
  setGlassPic(st.glass_pic, st.glass_own);
  setLook(st.look, render);
  document.documentElement.dataset.theme = st.theme === "auto"
    ? (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark") : st.theme;
  // Như Zen: thanh bên thu gọn hiện thoáng khi đổi không gian, để thấy mình đang ở đâu.
  // Đổi tab bằng phím (Ctrl+Tab, Ctrl+số) cũng hiện thoáng, như Zen ở chế độ thu gọn.
  // (Bấm qua lại giữa hai trang đang chia thì không: thanh bên sẽ nháy đè lên trang.)
  const tabMoved = render.activeSeen != null && S.active != null && render.activeSeen !== S.active && !(S.splitFold && (S.split || []).includes(S.active));
  if (hover && !folded()) hover = false;
  render.activeSeen = S.active;
  if (folded() && ((render.space != null && render.space !== S.space.id) || tabMoved) && !hover && !barMode) {
    flashSidebar(1400);
  }
  document.body.classList.toggle("right", !!st.sidebar_right);
  document.body.classList.toggle("compact", !!st.compact && !barMode && !hover && !flashT);
  document.body.classList.toggle("icons", !st.compact && (!!st.sidebar_icons || !!S.splitFold) && !barMode && !hover && !flashT);
  document.body.classList.toggle("floating", folded() && (!!barMode || hover || !!flashT) && !document.body.classList.contains("centerbar"));
  if ($("#app").dataset.color !== S.space.color && render.space != null && render.space !== S.space.id) slideSpace();
  render.space = S.space.id;
  $("#app").dataset.color = S.space.color;
  // Như Zen: mỗi không gian nhuộm nền thanh bên và khung quanh trang bằng màu của nó.
  // Thanh lệnh nổi: nền trong suốt, để góc bo của khung không lộ màu xám ra ngoài.
  chromeSync();
  applyBarPlace();
  splitDivSync();
  panelHeaderSync();
  const cb2 = $('.foot [data-act="compact"]');
  if (cb2) {
    cb2.title = S.splitFold ? T("Giữ thanh bên mở khi chia màn hình (Ctrl+Shift+S)") : T("Thu gọn thanh bên (Ctrl+Shift+S)");
    cb2.setAttribute("aria-label", cb2.title);
  }
  for (const k in POPS) popSync(POPS[k]);

  $("#btn-back").disabled = !S.canBack;
  // Đã trả lời lời hỏi lưu mật khẩu (Lưu, Không hay Không bao giờ): nút chìa khoá để đổi ý (như Chrome),
  // hết sau 10 phút hay khi đóng tab.
  const later = (S.prompts || []).find((p) => p.kind === "loginLater");
  const kb = $("#bar-key");
  kb.hidden = !later || barMode === "find";
  kb.dataset.id = later ? later.id : "";
  kb.dataset.after = later ? later.after || "later" : "";
  kb.classList.toggle("saved", !!later && later.after === "saved");
  if (later) {
    const o = { origin: later.origin };
    kb.title = later.after === "saved" ? T("Đã lưu mật khẩu cho {origin}", o)
      : later.after === "never" ? T("Bạn đã chọn không bao giờ lưu mật khẩu cho {origin}. Bấm để đổi ý", o)
      : T("Lưu mật khẩu cho {origin}?", o);
    kb.setAttribute("aria-label", kb.title);
  }
  if (keyCard && !(later && later.id === keyCard && later.after === "saved")) keyCard = 0;
  $("#btn-fwd").disabled = !S.canForward;
  // Vạch chạy dưới ô địa chỉ khi trang đang tải, kể cả lúc máy chủ chưa trả lời (trang cũ còn hiện).
  $("#bar").classList.toggle("loading", !!S.loading);
  $("#btn-reload").innerHTML = S.loading ? ICON.close : ICON.reload;
  $("#btn-reload").dataset.act = S.loading ? "stop" : "reload";
  $("#btn-reload").title = S.loading ? T("Dừng") : T("Tải lại (Ctrl+R)");
  $("#btn-reload").setAttribute("aria-label", $("#btn-reload").title);
  $("#bar-ico").setAttribute("tabindex", document.body.classList.contains("icons") ? "0" : "-1");

  if (!barMode) {
    const host = prettyUrl(S.activeUrl);
    $("#bar-host").textContent = host || T("Tìm hoặc nhập địa chỉ");
    $("#bar-ico").style.color = S.danger ? "var(--danger)" : "";
    $("#bar-ico").innerHTML = S.danger ? WARN_ICON : S.activeUrl.startsWith("https://")
      ? ICON.lock
      : '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>';
  }
  renderZoom();
  const ab = S.adblock || {};
  const shield = $("#shield");
  const webPage = /^https?:/i.test(S.activeUrl || "") && !!ab.site;
  if (!S.activeUrl) { shield.textContent = ""; shield.className = "shield"; }
  else if (!webPage) { shield.textContent = ""; shield.className = "shield site-local"; }
  else if (st.adblock === false || ab.siteAllowed) { shield.textContent = T("tắt"); shield.className = "shield off"; }
  else { shield.textContent = String(ab.page || 0); shield.className = "shield"; }
  shield.title = T("Thông tin trang");
  shield.setAttribute("aria-label", shield.title);
  shield.setAttribute("aria-haspopup","dialog");
  shield.setAttribute("aria-expanded",String(!!$("#siteinfo")));
  shield.tabIndex = barMode === "find" || !S.activeUrl ? -1 : 0;

  // Trang ghim và bảng web (Zalo, Messenger...) chung một lưới ô to ở đầu thanh bên, như Zen.
  const panelTiles = (st.panels || []).map((p, i) => {
    let host = ""; try { host = new URL(p.url).host; } catch (e) {}
    const icon = favFor(p.url) || (host ? `https://${host}/favicon.ico` : "");
    return `<button class="pn ${S.panel === i ? "active" : ""}" data-panel="${i}" data-sb-key="panel:${esc(p.url)}:${esc(p.name)}" aria-pressed="${S.panel === i}" aria-label="${T("{name} (bảng bên cạnh)", { name: esc(p.name) })}" title="${T("{name} (bảng bên cạnh)", { name: esc(p.name) })}">${fav({ title: p.name, favicon: icon }, 20)}</button>`;
  }).join("");
  $("#pinned").innerHTML = S.space.pinned.map((t) =>
    `<button type="button" class="pin ${S.active === t.id ? "active" : ""} ${t.sleeping ? "sleeping" : ""} ${t.shared ? "shared" : ""}" draggable="true" data-tab="${t.id}" data-ctx="pinned" data-shared="${t.shared ? 1 : ""}" data-sb-key="tab:${t.id}" aria-label="${tabA11yName(t)}" aria-current="${S.active === t.id ? "page" : "false"}">${fav(t, 20)}</button>`
  ).join("") + panelTiles;
  $("#panels").innerHTML = "";

  renderCards();
  renderMem();
  sendNewtab();
  const running = (S.downloads || []).filter((d) => d.state === "running");
  // Tải xuống mới: mũi tên rơi vào nút tải xuống (như hiệu ứng của Zen).
  const ids = (S.downloads || []).map((d) => d.id);
  if (render.dlSeen && ids.some((i) => !render.dlSeen.includes(i))) {
    const b = $("#dl-btn");
    b.classList.remove("dl-new"); void b.offsetWidth; b.classList.add("dl-new");
    setTimeout(() => b.classList.remove("dl-new"), 1300);
  }
  render.dlSeen = ids;
  $("#dl-badge").textContent = running.length ? String(running.length) : "";
  $("#dl-btn").style.display = (S.downloads || []).length ? "" : "none";

  const loose = S.space.items.filter((i) => i.kind === "tab").map((i) => i.tab);
  const clr = $(".clear-btn");
  clr.hidden = !loose.length || (loose.length === 1 && isBlank(loose[0]));
  clr.title = T("Đóng {count} tab lẻ của không gian này. Tab ghim và đảo tab giữ nguyên, hoàn tác được.", { count: loose.length });
  clr.setAttribute("aria-label", clr.title);
  $("#space-ico").innerHTML = spaceIcon(S.space);
  // Calm Workspace để tên không gian ở hàng dưới cùng; dòng đầu danh sách chỉ hiện khi có điều cần nói (riêng tư, đăng nhập riêng).
  $(".space-head").classList.toggle("plain", !S.space.profile);
  $("#space-name").textContent = S.space.name + (S.space.profile === "private" ? T(" · không lưu lịch sử") : S.space.profile ? T(" · đăng nhập riêng") : "");

  const scroll = $("#list").scrollTop;
  // Đảo con (lồng một tầng, như thư mục con của Zen): vẽ bên trong đảo cha, sau các tab của đảo cha.
  const islIds = new Set(S.space.items.filter((i) => i.kind !== "tab").map((i) => i.id));
  const isChild = (it) => it.kind !== "tab" && it.parent != null && it.parent !== it.id && islIds.has(it.parent);
  const islandHtml = (it) => {
    const kids = S.space.items.filter((c) => isChild(c) && c.parent === it.id);
    const n = it.tabs.length + kids.reduce((a, c) => a + c.tabs.length, 0);
    const editing = renaming === it.id;
    const head = editing
      ? `<input id="rename" aria-label="${T("Đổi tên đảo")}" value="${esc(it.name)}" maxlength="40">`
      : `<span class="name">${esc(it.name)}</span>`;
    const toggle = editing ? "div" : "button";
    return `<section class="island ${it.collapsed ? "collapsed" : ""}" data-color="${esc(it.color)}" data-island="${it.id}">
      <div class="island-head" data-island-head="${it.id}">
        <${toggle} class="island-toggle" ${editing ? "" : `type="button" data-sb-key="island:${it.id}" aria-expanded="${!it.collapsed}" aria-label="${it.collapsed ? T("Mở rộng đảo") : T("Thu gọn đảo")}: ${esc(it.name)}"`}><span class="dot"></span>${head}${it.feed ? `<span class="feed" title="${T("Thư mục sống: {feed}", { feed: esc(it.feed) })}"><svg viewBox="0 0 24 24"><path d="M5 5a14 14 0 0 1 14 14M5 11a8 8 0 0 1 8 8"/><circle cx="6" cy="18" r="1.5"/></svg></span>` : ""}<span class="count">${n}</span></${toggle}>
        <button type="button" class="isl-add" data-island-add="${it.id}" data-sb-key="island-add:${it.id}" aria-label="${T("Thêm tab vào đảo này")}: ${esc(it.name)}" title="${T("Thêm tab vào đảo này")}"><svg viewBox="0 0 24 24"><path d="M12 6v12M6 12h12"/></svg></button>
        ${ICON.chev}
      </div>
      <div class="tabs">${it.tabs.map((t) => tabRow(t, "island:" + it.id)).join("")}</div>
      ${kids.length ? `<div class="sub-islands">${kids.map(islandHtml).join("")}</div>` : ""}
    </section>`;
  };
  if (iceRun.size) iceTidy();
  $("#list").innerHTML = S.space.items.map((it) => {
    if (it.kind === "tab") return tabRow(it.tab, "list");
    if (isChild(it)) return "";
    return islandHtml(it);
  }).join("");
  $("#list").scrollTop = scroll;
  // Nhớ tab nào đang ngủ, để lần vẽ sau tab vừa thức dậy có hiệu ứng băng tan.
  render.asleep = new Set(spaceTabs().filter((t) => t.sleeping).map((t) => t.id));
  render.awake = new Set(spaceTabs().filter((t) => !t.sleeping).map((t) => t.id));
  if (renaming) { const r = $("#rename"); r.focus(); r.select(); }

  $("#spaces").innerHTML = S.spaces.map((sp) =>
    `<button class="sp ${sp.id === S.space.id ? "active" : ""} ${sp.locked ? "locked" : ""}" data-color="${esc(sp.color)}" data-space="${sp.id}" data-sb-key="space:${sp.id}" aria-current="${sp.id === S.space.id ? "true" : "false"}" aria-label="${T("{name}{locked} (Alt+số)", { name: esc(sp.name), locked: sp.locked ? T(" (khoá bằng Windows Hello)") : "" })}" title="${T("{name}{locked} (Alt+số)", { name: esc(sp.name), locked: sp.locked ? T(" (khoá bằng Windows Hello)") : "" })}">${spaceIcon(sp)}${calm() && sp.id === S.space.id ? `<span class="spn">${esc(sp.name)}</span>` : ""}</button>`
  ).join("") + `<button class="sp add" data-act="space-add" data-sb-key="space-add" aria-label="${T("Thêm không gian")}" title="${T("Thêm không gian")}"><svg viewBox="0 0 24 24"><path d="M12 6v12M6 12h12"/></svg></button>`;

  if (!$("#panel").hidden) (panelMode === "downloads" ? renderDownloads() : renderSettings());
  if (deskOpen) renderDesk(); else syncFeatureHint();
  sidebarFocusRestore(keyboardFocus);
}

// Calm Workspace: mỗi thẻ có một biểu tượng nét mảnh ở bên trái, nói thẻ thuộc loại gì.
const cardIcon = (k) => `<span class="ci"><svg viewBox="0 0 24 24">${k === " file" ? '<path d="M12 4v10M8 10.5l4 4 4-4M5 19h14"/>' : k === " perm" ? '<path d="M12 3 5 6v5c0 4.5 3 8 7 10 4-2 7-5.5 7-10V6z"/><path d="M12 9v3.5M12 16v.01"/>' : '<circle cx="8" cy="14" r="4"/><path d="m11 11 8-8M16 6l2.5 2.5"/>'}</svg></span>`;
function renderCards() {
  let h = "";
  for (const p of S.prompts || []) {
    // Khi Glance mở, chỉ hỏi quyền từ đúng khung Glance; các thẻ trang nền đợi đóng khung.
    if (S.peek && !p.peek) continue;
    // Mục loginLater chỉ là nút chìa khoá trên thanh địa chỉ, không phải thẻ.
    if (p.kind === "loginLater") continue;
    if (p.kind === "file") { h += fileCard(p); continue; }
    if (p.kind === "translate") {
      h += `<div class="card perm"><div class="t">${esc(p.text)}</div>
        <div class="d">${T("Mô hình được lưu trong hồ sơ, kể cả khi dịch ở không gian riêng tư.")}</div>
        <div class="row"><button class="btn primary" data-translate-consent="1" data-token="${esc(p.token)}">${T("Tải mô hình")}</button>
        <button class="btn" data-translate-consent="0" data-token="${esc(p.token)}">${T("Không")}</button></div></div>`;
      continue;
    }
    if (p.kind === "genpw") {
      h += `<div class="card"><div class="t">${T("Dùng mật khẩu mạnh cho {origin}?", { origin: esc(p.origin) })}</div>
        <div class="d">${T("Deskway tạo một mật khẩu ngẫu nhiên 17 ký tự, điền vào ô và lưu lại khi bạn đăng ký.")}</div>
        <div class="row"><button class="btn primary" data-act="genpw-yes" data-card-id="${p.id}">${T("Dùng")}</button>
        <button class="btn" data-act="genpw-no" data-card-id="${p.id}">${T("Không")}</button></div></div>`;
      continue;
    }
    if (p.kind === "fill") {
      h += `<div class="card"><div class="t">${T("Điền mật khẩu đã lưu cho {origin}?", { origin: esc(p.origin) })}</div>
        ${p.user ? `<div class="d">${esc(p.user)}</div>` : ""}
        <div class="row"><button class="btn primary" data-act="login-fill" data-card-id="${p.id}">${T("Điền")}</button>
        <button class="btn" data-act="login-fill-no" data-card-id="${p.id}">${T("Không")}</button></div></div>`;
      continue;
    }
    if (p.kind === "login") {
      h += `<div class="card"><div class="t">${p.update ? T("Cập nhật mật khẩu cho {origin}?", { origin: esc(p.origin) }) : T("Lưu mật khẩu cho {origin}?", { origin: esc(p.origin) })}</div>
        ${p.user ? `<div class="d">${esc(p.user)}</div>` : ""}
        <div class="row"><button class="btn primary" data-act="login-save" data-card-id="${p.id}">${p.update ? T("Cập nhật") : T("Lưu")}</button>
        <button class="btn" data-act="login-no" data-card-id="${p.id}">${T("Không")}</button>
        <button class="btn" data-act="login-never" data-card-id="${p.id}">${T("Không bao giờ")}</button></div></div>`;
      continue;
    }
    // Không ghi nhớ sẵn: "Cho phép lần này" hết khi không còn tab nào mở trang này; "Luôn cho phép" và "Chặn" mới ghi nhớ. Nút × để hỏi lại sau.
    const what = p.perms.length > 1 ? p.perms.slice(0, -1).join(", ") + T(" và ") + p.perms[p.perms.length - 1] : p.perms[0];
    h += `<div class="card perm"><button class="x" data-perm="${p.id}" data-allow="0" data-remember="0" title="${T("Để sau, lần tới trang hỏi lại")}" aria-label="${T("Để sau")}">${ICON.close}</button>
      <div class="t"><b>${esc(p.origin)}</b> ${what === T("thông báo") ? T("muốn gửi thông báo") : T("muốn dùng {permission}", { permission: esc(what) })}</div>
      <div class="row"><button class="btn primary" data-perm="${p.id}" data-allow="1" data-remember="0" title="${T("Tới khi không còn tab nào mở trang này")}">${T("Cho phép lần này")}</button>
      <button class="btn" data-perm="${p.id}" data-allow="1" data-remember="1">${T("Luôn cho phép")}</button>
      <button class="btn" data-perm="${p.id}" data-allow="0" data-remember="1" title="${T("Trang này sẽ không hỏi lại")}">${T("Chặn")}</button></div></div>`;
  }
  const saved = keyCard && (S.prompts || []).find((p) => p.kind === "loginLater" && p.id === keyCard && p.after === "saved");
  if (saved) {
    h += `<div class="card key-saved"><div class="t">${T("Đã lưu mật khẩu cho {origin}", { origin: esc(saved.origin) })}</div>
      ${saved.user ? `<div class="d">${esc(saved.user)}</div>` : ""}
      <div class="row"><button class="btn primary" data-act="key-done">${T("Xong")}</button>
      <button class="btn" data-act="key-manage">${T("Quản lý mật khẩu")}</button></div></div>`;
  }
  if (calm()) h = h.replace(/<div class="card( perm| file)?"([^>]*)>/g, (m, k, rest) => `<div class="card${k || ""} has-ci"${rest}>${cardIcon(k)}`);
  // Chỉ vẽ lại khi thẻ đổi: thanh bên cập nhật liên tục, vẽ lại giữa lúc bấm thì cú bấm bị mất.
  if (h === renderCards.last) return;
  renderCards.last = h;
  $("#cards").innerHTML = h;
}

function fmtBytes(n) {
  if (!(n > 0)) return "";
  const u = ["B", "KB", "MB", "GB"]; let i = 0;
  while (n >= 1024 && i < 3) { n /= 1024; i++; }
  return (i ? n.toFixed(1) : n) + " " + u[i];
}

function renderDownloads() {
  const list = S.downloads || [];
  const st = { running: T("Đang tải"), paused: T("Tạm dừng"), held: T("Chờ bạn chọn giữ hay bỏ"), done: T("Xong"), canceled: T("Đã huỷ"), failed: T("Lỗi") };
  $("#panel-head-title").textContent = T("Tải xuống");
  $("#panel-body").innerHTML = (list.length ? list.map((d) => `<div class="dl">
      <div class="n" title="${esc(d.path)}">${esc(d.name || d.path.split(/[\\/]/).pop())}</div>
      <div class="m">${st[d.state] || d.state} · ${fmtBytes(d.received)}${d.total > 0 ? " / " + fmtBytes(d.total) : ""}${d.state === "running" && d.speed > 0 ? " · " + fmtBytes(d.speed) + "/s" : ""}</div>
      ${d.state === "running" ? `<div class="bar"><i style="width:${Math.max(2, d.percent)}%"></i></div>` : ""}
      <div class="row">${d.state === "done" ? `<button class="btn" data-dl="open" data-id="${d.id}">${T("Mở")}</button><button class="btn" data-dl="show" data-id="${d.id}">${T("Mở thư mục")}</button>` : ""}
      ${d.state === "held" ? `<button class="btn" data-dl="keep" data-id="${d.id}">${T("Giữ file")}</button><button class="btn" data-dl="discard" data-id="${d.id}">${T("Bỏ file")}</button>` : ""}
      ${d.state === "running" ? `<button class="btn" data-dl="cancel" data-id="${d.id}">${T("Huỷ")}</button>` : ""}</div></div>`).join("")
    : `<div class="stat">${T("Chưa có gì.")}</div>`) + (list.some((d) => d.state !== "running") ? `<button class="link-btn" data-dl="clear">${T("Xoá danh sách đã xong")}</button>` : "");
}

// Trang nội bộ của Deskway: gõ địa chỉ hay tên đều mở đúng trang, hiện tên dễ đọc thay cho địa chỉ.
const INTERNAL = [
  ["deskway://settings", T("Cài đặt"), "cai dat settings", () => send({ cmd: "open_settings" })],
  ["deskway://library", T("Thư viện (lịch sử, dấu trang)"), "thu vien library lich su history", () => send({ cmd: "open_library", section: "history" })],
  ["deskway://desk", T("Mặt bàn"), "mat ban desk", () => openDesk()],
  ["deskway://spaces", T("Mọi không gian"), "moi khong gian spaces workspaces", () => openOverview()],
];
function internalOf(q) {
  const t = (q || "").trim().toLowerCase().replace(/\/+$/, "");
  return INTERNAL.find(([u]) => t === u);
}
function prettyUrl(u) {
  if (!u) return "";
  const inn = INTERNAL.find(([x]) => u === x || u.startsWith(x + "?") || u.startsWith(x + "#"));
  if (inn) return inn[1];
  if (u.startsWith("file:") && u.includes("newtab.html")) return "";
  try { const x = new URL(u); return x.protocol.startsWith("http") ? x.host.replace(/^www\./, "") + (x.pathname !== "/" ? x.pathname : "") : u; }
  catch { return u; }
}

// ---------------- Biểu tượng tiện ích dưới thanh địa chỉ (như Zen) ----------------

function renderExts() {
  const el = $("#exts");
  const keyboardFocus = sidebarFocus(el);
  // Thanh chỉ hiện tiện ích đang bật và được ghim (như Chrome); mọi tiện ích khác nằm trong menu của nút mảnh ghép.
  const shown = extList.filter((e) => e.enabled !== false && e.pinned);
  el.innerHTML = shown.map((e) => { const name = e.name && e.name !== e.id ? e.name : T("Tiện ích chưa rõ tên"); return `<button class="ext" data-ext-popup="${esc(e.id)}" data-sb-key="ext:${esc(e.id)}" aria-label="${esc(name)}" title="${esc(name)}">${e.icon ? `<img src="${esc(e.icon)}" alt="">` : `<span class="fallback">${esc((e.name && e.name !== e.id ? e.name : "?")[0])}</span>`}</button>`; }).join("")
    + (extList.length ? `<button class="ext more" data-ext-manage data-sb-key="ext-manage" aria-label="${T("Tiện ích")}" title="${T("Tiện ích")}"><svg viewBox="0 0 24 24"><path d="M9 4h4v3a2 2 0 1 0 4 0V4h3v6h-3a2 2 0 1 0 0 4h3v6h-6v-3a2 2 0 1 0-4 0v3H4v-6h3a2 2 0 1 0 0-4H4V4z"/></svg></button>` : "");
  sidebarFocusRestore(keyboardFocus);
}
// Menu của nút mảnh ghép: tiện ích đang bật (bấm để mở, ghim hay bỏ ghim), tiện ích đang tắt (mở trang để bật).
function extMenuHtml() {
  const pinSvg = (on) => `<svg class="pin${on ? " on" : ""}" viewBox="0 0 24 24"><path d="M14 4l6 6-3 1-3 3 1 4-2 2-4-4-4 4-1-1 4-4-4-4 2-2 4 1 3-3z"/></svg>`;
  const icon = (e) => e.icon ? `<img class="exi" src="${esc(e.icon)}" alt="">` : `<span class="exi fallback">${esc((e.name && e.name !== e.id ? e.name : "?")[0])}</span>`;
  const on = extList.filter((e) => e.enabled !== false), off = extList.filter((e) => e.enabled === false);
  const row = (e, enabled) => {
    const name = e.name && e.name !== e.id ? e.name : T("Tiện ích chưa rõ tên");
    const detail = !enabled ? T("Mở cài đặt để bật") : e.popup ? T("Mở bảng điều khiển") : T("Mở thông tin tiện ích");
    const action = enabled && e.popup ? "extpop" : "extpage";
    return `<div class="exrow${enabled ? "" : " off"}"><button class="exmain" data-m="${action}:${esc(e.id)}" title="${esc(name)}" aria-label="${esc(name)}: ${esc(detail)}">${icon(e)}<span class="extext"><strong>${esc(name)}</strong><small>${esc(detail)}</small></span>${enabled ? "" : '<span class="exoff">›</span>'}</button>${enabled ? `<button class="expin" data-m="extpin:${esc(e.id)}:${!e.pinned}" aria-pressed="${!!e.pinned}" aria-label="${e.pinned ? T("Bỏ ghim khỏi thanh") : T("Ghim lên thanh")}: ${esc(name)}" title="${e.pinned ? T("Bỏ ghim khỏi thanh") : T("Ghim lên thanh")}">${pinSvg(e.pinned)}</button>` : ""}</div>`;
  };
  const section = (title, list, enabled) => list.length ? `<div class="exsection"><div class="mhead"><span><i class="exdot${enabled ? " on" : ""}"></i>${title}</span><b>${list.length}</b></div>${list.map(e => row(e, enabled)).join("")}</div>` : "";
  return `<header class="popup-head exhead"><div class="popup-mark"><svg viewBox="0 0 24 24"><path d="M9 4h4v3a2 2 0 1 0 4 0V4h3v6h-3a2 2 0 1 0 0 4h3v6h-6v-3a2 2 0 1 0-4 0v3H4v-6h3a2 2 0 1 0 0-4H4V4z"/></svg></div><div class="popup-heading"><strong>${T("Tiện ích")}</strong><small>${T("{count} đang bật · {pinned} đã ghim", {count:on.length,pinned:on.filter(e=>e.pinned).length})}</small></div><button class="popup-close" data-m="extclose" aria-label="${T("Đóng")}" title="${T("Đóng")}">${ICON.close}</button></header>
    <div class="exlist">${section(T("Đang bật"),on,true)}${section(T("Đang tắt"),off,false)}${extList.length ? "" : `<p class="popup-empty">${T("Chưa cài tiện ích nào.")}</p>`}</div>
    <footer class="exfoot"><button data-m="extmanage"><svg viewBox="0 0 24 24"><path d="M4 6h16M4 12h16M4 18h16"/><circle cx="8" cy="6" r="2"/><circle cx="15" cy="12" r="2"/><circle cx="9" cy="18" r="2"/></svg><span>${T("Quản lý tiện ích")}</span><i>›</i></button>
    <button data-m="webstore"><svg viewBox="0 0 24 24"><path d="M4 8h16v12H4zM8 8V6a4 4 0 0 1 8 0v2M8 14h8"/></svg><span>${T("Cửa hàng Chrome")}</span><i>›</i></button></footer>`;
}
function askExts() { send({ cmd: "extension_list" }); }
setInterval(askExts, 15000);
window.addEventListener("focus", askExts);
setTimeout(askExts, 1500);
document.addEventListener("click", (e) => {
  const b = e.target.closest("[data-ext-popup]");
  if (b) send({ cmd: "extension_popup", id: b.dataset.extPopup });
  const m = e.target.closest("[data-ext-manage]");
  if (m) {
    // Mở menu ngay dưới nút (dùng chung đường hiện menu với chuột phải, chạy được cả ở thanh trên).
    const r = m.getBoundingClientRect();
    const ev = new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.right, clientY: r.bottom + 4, view: m.ownerDocument.defaultView });
    // menu canh mép phải theo nút (nút nằm sát mép phải ở thanh trên)
    ev.dwRight = true;
    ev.dwKeyboard = e.detail === 0;
    m.dispatchEvent(ev);
  }
});

// ---------------- Thu gọn kiểu Zen: rê chuột ra mép trái để hiện thanh bên ----------------

let hover = false, leaveT = 0, flashT = 0;
// Thu gọn (khe 8 px) hoặc chỉ còn biểu tượng: cả hai đều hiện đầy đủ đè lên trang khi rê chuột vào.
// splitFold: thanh bên tự thu còn cột biểu tượng khi hai trang chia cột quá hẹp (Deskway quyết định).
const folded = () => !!(S && S.settings && (S.settings.compact || S.settings.sidebar_icons || S.splitFold));
function peekIn(e) {
  clearTimeout(leaveT);
  if (document.body.classList.contains("tab-search-open")) return;
  // Cột biểu tượng có sẵn nút thu nhỏ và đóng cửa sổ: chuột ở đó thì đừng bung thanh bên, kẻo nút chạy mất dưới tay.
  if (e.target.closest && e.target.closest(".icons .wc")) return;
  if (!folded() || hover || document.body.classList.contains("centerbar")) return;
  hover = true;
  clearTimeout(flashT); flashT = 0;
  send({ cmd: "peek", on: true });
  render();
}
// không dùng mouseenter: nó không cho biết chuột vào đúng nút nào
document.documentElement.addEventListener("mouseover", peekIn);
document.documentElement.addEventListener("mouseleave", () => {
  if (!folded() || !hover) return;
  clearTimeout(leaveT);
  leaveT = setTimeout(() => {
    if (barMode || !$("#menu").hidden || document.body.classList.contains("tab-search-open")) return;
    hover = false;
    send({ cmd: "peek", on: false });
    render();
  }, 350);
});

// ---------------- Thanh lệnh ----------------

// Thanh địa chỉ trên trang: gõ ở thanh lệnh nổi giữa cửa sổ (như Zen), vì cửa sổ con của thanh trên
// không nhận được bàn phím trên Windows. Khung địa chỉ tạm về thanh bên, thanh bên nổi lên giữa.
// Giữ input thật luôn thuộc document thanh bên: nếu bị adopt sang document popup rồi về lại,
// Chromium có thể giữ activeElement đúng nhưng mất focus của WebContents (gõ phím không vào).
const barInputHome = document.createElement("div");
barInputHome.hidden = true;
document.body.appendChild(barInputHome);
function parkBar(wrap, target) {
  const input = document.getElementById("bar-input");
  if (input) barInputHome.appendChild(input);
  park("bar", wrap);
  target.appendChild(wrap);
}
function unparkBar() {
  const wrap = $(".bar-wrap");
  unpark("bar", wrap);
  const bar = wrap?.querySelector("#bar"), input = document.getElementById("bar-input");
  if (bar && input && input.parentNode !== bar) bar.insertBefore(input, bar.querySelector("#zoom"));
}
function topFloatOn() {
  if (topFloatOn.on) return;
  topFloatOn.on = true;
  if (HOME.sug) unpark("sug", $("#suggest"));
  if (POPS["dw-sug"] && POPS["dw-sug"].shown) popShow("dw-sug", null);
  unparkBar();
  document.body.classList.add("centerbar");
  send({ cmd: "peek", on: true, center: true });
  popsForDesk();
}
function topFloatOff() {
  if (!topFloatOn.on) return;
  topFloatOn.on = false;
  document.body.classList.remove("centerbar");
  send({ cmd: "peek", on: false });
  const p = POPS["dw-top"], wrap = document.querySelector("#app .bar-wrap");
  if (topOn && p && p.doc && wrap) parkBar(wrap, p.doc.querySelector(".tb-bar"));
}
function openBar(mode) {
  closeSidebarMenu();
  clearTimeout(barBlurT);
  ++barEpoch;
  window.__dw.closeTabSearch?.(false);
  if (topOn && window.__dwErrs && __dwErrs.length < 10) __dwErrs.push("openBar " + mode);
  if (topOn) topFloatOn();
  barMode = mode;
  if (!topOn) document.body.classList.remove("compact", "icons");
  if (folded() && !topOn) {
    // Như Zen: thanh bên đang thu gọn thì thanh lệnh nổi giữa màn hình, không bung cả thanh bên.
    const center = !hover && mode !== "find" && S.settings.floating_bar !== false;
    document.body.classList.toggle("centerbar", center);
    document.body.classList.toggle("floating", !center);
    send({ cmd: "peek", on: true, center });
    if (center) popsForDesk();
  }
  const bar = $("#bar"), input = $("#bar-input");
  bar.classList.add("focus");
  input.value = mode === "go" && S ? S.activeUrl.replace(/^file:.*newtab\.html.*$/, "") : "";
  input.placeholder = mode === "new" ? T("Mở tab mới: tìm kiếm hoặc nhập địa chỉ") : mode === "find" ? T("Tìm trong trang") : T("Tìm kiếm hoặc nhập địa chỉ");
  if (mode === "find") {
    resetSuggestions(null); input.value = lastFind; input.focus(); input.select();
    if (native) send({ cmd: "bar_editing", on: true, focused: document.hasFocus() });
    $("#suggest").hidden = true; $("#findctl").hidden = false;
    // Mở lại với từ cũ: tới luôn kết quả đầu để bộ đếm có đủ vị trí và tổng (như Chrome).
    if (lastFind) send({ cmd: "find", text: lastFind, forward: true, next: true });
    return;
  }
  input.focus();
  input.select();
  if (native) send({ cmd: "bar_editing", on: true, focused: document.hasFocus() });
  resetSuggestions(input.value.trim());
}

function closeBar(redraw = true) {
  if (!barMode) return;
  clearTimeout(barBlurT);
  ++barEpoch;
  if (barMode === "find") { send({ cmd: "find_stop" }); $("#findctl").hidden = true; $("#shield").title = ""; }
  const wasCompact = folded() && !topOn;
  barMode = null;
  if (native) send({ cmd: "bar_editing", on: false });
  resetSuggestions(null);
  $("#bar-input").placeholder = T("Tìm kiếm hoặc nhập địa chỉ");
  $("#bar").classList.remove("focus");
  $("#suggest").hidden = true;
  const wasCenter = document.body.classList.contains("centerbar");
  if (topFloatOn.on && window.__dwErrs && __dwErrs.length < 10) __dwErrs.push("closeBar " + ((new Error().stack || "").split("\n").slice(2, 5).join(" < ")));
  if (topFloatOn.on) { topFloatOff(); if (redraw) render(); return; }
  document.body.classList.remove("centerbar");
  if (wasCompact && (!hover || wasCenter)) { if (wasCenter) hover = false; send({ cmd: "peek", on: false }); }
  if (redraw) render();
}

let lastList = [], engine = { q: "", list: [] };

function suggestionKey(s) {
  if (!s) return null;
  const id = s.type === "tab" ? s.tab
    : s.type === "action" ? (s.internal ?? s.command)
    : s.type === "kw" ? s.kw
    : s.type === "calc" ? s.value
    : s.type === "go" ? (s.query ?? s.title)
    : s.type === "search" ? s.title : s.url;
  return JSON.stringify([s.type, id]);
}
function refreshSuggestions(preserve) {
  const key = preserve ? suggestionKey(sugItems[sugSel]) : null;
  sugItems = buildSuggestions(lastList);
  const index = key === null ? -1 : sugItems.findIndex((s) => suggestionKey(s) === key);
  sugSel = index < 0 ? 0 : index;
  renderSuggest();
}
function resetSuggestions(q) {
  ++sugEpoch;
  sugQuery = q;
  sugReady = -1;
  sugQueued = null;
  lastList = [];
  engine = { q: "", list: [] };
  sugSel = 0;
  if (q === null || !barMode || barMode === "find") {
    sugItems = [];
    $("#suggest").hidden = true;
  } else {
    refreshSuggestions(false);
  }
}
function currentSuggestionRequest(request) {
  return barMode && barMode !== "find" && request.epoch === sugEpoch &&
    request.q === sugQuery && $("#bar-input").value.trim() === request.q;
}
function pumpSuggestions() {
  if (sugInFlight || !sugQueued) return;
  const request = sugQueued;
  sugQueued = null;
  if (!currentSuggestionRequest(request)) return;
  const cmd = { cmd: "suggest", q: request.q };
  // Cầu Rust bỏ tin trên 64 KiB; đừng giữ một yêu cầu sẽ không bao giờ có phản hồi.
  if (request.q.length > 64 * 1024 || new TextEncoder().encode(JSON.stringify(cmd)).length > 64 * 1024) return;
  sugInFlight = request;
  send(cmd);
}
function requestSuggestions(q) {
  if (q === sugQuery) return;
  resetSuggestions(q);
  // Trong lúc chờ phản hồi local, chỉ giữ chữ mới nhất, không giữ hàng đợi dài.
  sugQueued = { q, epoch: sugEpoch };
  pumpSuggestions();
}

// Bảng lệnh như Zen: gõ tên việc muốn làm ở thanh lệnh (không dấu cũng được).
const ACTIONS = [
  [T("Không gian mới"), "tao them khong gian moi space new", () => doAct("space-add"), ["khong gian moi", "tao khong gian", "new space"]],
  [T("Cửa sổ mới"), "cua so moi new window ctrl n", () => send({ cmd: "new_window" }), ["cua so moi", "new window"]],
  [T("Thoát Deskway"), "thoat tat han dong het quit exit", () => send({ cmd: "quit" })],
  [T("Đóng cửa sổ này"), "dong cua so nay close window", () => send({ cmd: "close_window" })],
  [T("Không gian riêng tư"), "rieng tu an danh private incognito", () => send({ cmd: "space_private" }), ["rieng tu", "an danh", "private", "incognito", "private space"]],
  [T("Chia đôi màn hình"), "chia doi man hinh split", () => S.active && send({ cmd: "split", tab: S.active }), ["chia doi", "chia doi man hinh", "split", "split view"]],
  [T("Thôi chia màn hình"), "bo thoi chia doi unsplit", () => send({ cmd: "unsplit" }), ["thoi chia", "thoi chia man hinh", "bo chia", "unsplit"]],
  [T("Thanh bên chỉ còn biểu tượng hoặc đầy đủ"), "thanh ben bieu tuong icon thu nho", () => send({ cmd: "settings", patch: { sidebar_icons: !S.settings.sidebar_icons, compact: false } }), ["thanh ben bieu tuong", "sidebar icons"]],
  [T("Boost trang này: màu, nền tối, phông, CSS"), "boost tang cuong mau nen toi phong css trang", () => { const t = S.active != null && findTab(S.active); if (t) openBoost(t.url); }, ["boost", "boost trang"]],
  [T("Liên kết từ ứng dụng khác mở ở cửa sổ nhỏ (bật/tắt)"), "cua so nho little lien ket ung dung khac", () => send({ cmd: "settings", patch: { little_window: !S.settings.little_window } })],
  [T("Thêm đảo con vào đảo đang mở"), "dao con thu muc con long nhau nested folder subfolder", () => { const isl = S.space.items.find((i) => i.kind !== "tab" && i.tabs.some((t) => t.id === S.active)); if (isl) send({ cmd: "island_child", island: isl.parent != null ? isl.parent : isl.id }); else toast(T("Tab đang mở không nằm trong đảo nào")); }],
  [T("Thư mục sống từ nguồn tin RSS…"), "thu muc song rss atom nguon tin feed bao", () => { const u = prompt(T("Địa chỉ nguồn tin RSS hoặc Atom"), "https://vnexpress.net/rss/tin-moi-nhat.rss"); if (u && u.trim()) send({ cmd: "feed_new", url: u.trim() }); }],
  [T("Khoá không gian này bằng Windows Hello (bật/tắt)"), "khoa khong gian windows hello pin van tay", () => send({ cmd: "space_lock", space: S.space.id, on: !(S.spaces.find((x) => x.id === S.space.id) || {}).locked })],
  [T("Thông tin trang: kết nối, quyền, chặn quảng cáo, cookie"), "thong tin trang quyen cookie bao mat ket noi", () => S.adblock && S.adblock.site && renderSiteInfo(), ["thong tin trang", "site info", "page info"]],
  [T("Chia sẻ trang này (bảng Chia sẻ của Windows)"), "chia se trang share gui zalo mail", () => S.active && send({ cmd: "share_page", tab: S.active })],
  [T("Đổi thanh bên sang phải hoặc trái"), "thanh ben ben phai trai doi ben", () => send({ cmd: "settings", patch: { sidebar_right: !S.settings.sidebar_right } }), ["doi ben", "doi thanh ben", "switch sidebar side"]],
  [T("Tách tab ra cửa sổ riêng"), "tach cua so moi rieng new window", () => S.active && send({ cmd: "detach", tab: S.active }), ["tach tab", "detach tab"]],
  [T("Chia lưới 4 ô"), "chia luoi grid 4 o", () => send({ cmd: "split_mode", mode: 2 }), ["chia luoi", "chia luoi 4 o", "grid", "split grid"]],
  [T("Chia cột cạnh nhau"), "chia cot doc vertical", () => send({ cmd: "split_mode", mode: 0 }), ["chia cot", "chia doc", "vertical", "split columns"]],
  [T("Chia hàng chồng nhau"), "chia hang ngang horizontal", () => send({ cmd: "split_mode", mode: 1 }), ["chia hang", "chia ngang", "horizontal", "split rows"]],
  [T("Ghim hoặc bỏ ghim tab"), "ghim pin tab", () => S.active && send({ cmd: "pin", tab: S.active, on: !S.space.pinned.some((t) => t.id === S.active) }), ["ghim tab", "pin tab"]],
  [T("Ghim tab ở mọi không gian"), "essentials ghim chung moi khong gian", () => S.active && send({ cmd: "share", tab: S.active, on: !S.space.pinned.some((t) => t.id === S.active && t.shared) }), ["ghim chung", "essentials"]],
  [T("Thu gọn thanh bên"), "thu gon an thanh ben compact", () => doAct("compact"), ["thu gon thanh ben", "thu gon", "compact sidebar"]],
  [T("Chụp màn hình trang"), "chup man hinh anh trang screenshot", () => send({ cmd: "screenshot" })],
  [T("Chế độ đọc"), "che do doc bai viet reader", () => send({ cmd: "reader" }), ["che do doc", "reader", "reader mode"]],
  [T("Dọn tab chưa ghim"), "don dong tab clear", () => send({ cmd: "clear_space" })],
  [T("Mở lại tab vừa đóng"), "mo lai tab vua dong reopen", () => send({ cmd: "reopen_closed" }), ["mo lai tab", "reopen tab"]],
  [T("Lịch sử"), "lich su history", () => send({ cmd: "open_library", section: "history" }), ["lich su", "history"]],
  [T("Dấu trang"), "dau trang bookmark", () => send({ cmd: "open_library", section: "bookmarks" }), ["dau trang", "bookmark", "bookmarks"]],
  [T("Cài đặt"), "cai dat settings tuy chon", () => doAct("settings"), ["cai dat", "settings", "tuy chon"]],
  [T("Tiện ích Chrome"), "tien ich extension", () => send({ cmd: "extensions" }), ["tien ich", "extensions"]],
  [T("Cửa hàng Chrome"), "cua hang chrome web store", () => send({ cmd: "web_store" }), ["cua hang chrome", "web store"]],
  [T("Mặt bàn"), "mat ban desk tong quan tat ca tab", () => openDesk(), ["mat ban", "desk", "overview"]],
  [T("In trang"), "in trang print", () => send({ cmd: "print" })],
  [T("Cho các tab khác ngủ"), "ngu tab khac giai phong ram bo nho", () => send({ cmd: "sleep_space", space: S.space.id })],
];
const fold = (t) => t.normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/đ/g, "d").replace(/Đ/g, "D").toLowerCase();

// Từ khoá @ (khớp danh sách SITE_KEYWORDS trong settings.rs).
const SITE_KW = [[["yt", "youtube"], "YouTube"], [["w", "wiki"], "Wikipedia"], [["gh", "github"], "GitHub"], [["maps", "bando"], "Google Maps"],
  [["dich", "translate"], T("Google Dịch")], [["g", "google"], "Google"], [["b", "bing"], "Bing"], [["ddg", "duckduckgo"], "DuckDuckGo"], [["img", "anh"], T("Ảnh Google")]];

// Máy tính ở thanh lệnh: + - * / ^ % ( ), dấu phẩy thập phân kiểu Việt. Tự phân tích, không dùng eval.
function calc(q) {
  const src = q.replace(/^=\s*/, "").replace(/\s+/g, "").replace(/×/g, "*").replace(/÷/g, "/").replace(/:/g, "/");
  if (!/^[\d.,+\-*/^%()]+$/.test(src) || !/[+\-*/^%]/.test(src.replace(/^-/, "")) || !/\d/.test(src)) return null;
  const toks = src.replace(/(\d),(\d)/g, "$1.$2").match(/\d+(?:\.\d+)?|[+\-*/^%()]/g);
  if (!toks || toks.join("") !== src.replace(/(\d),(\d)/g, "$1.$2")) return null;
  let i = 0;
  const peek = () => toks[i], take = () => toks[i++];
  const prim = () => {
    const t = take();
    if (t === "(") { const v = add(); if (take() !== ")") throw 0; return v; }
    if (t === "-") return -prim();
    if (t === "+") return prim();
    if (t === undefined || isNaN(+t)) throw 0;
    let v = +t;
    if (peek() === "%") { take(); v /= 100; }
    return v;
  };
  const pow = () => { const b = prim(); if (peek() === "^") { take(); return Math.pow(b, pow()); } return b; };
  const mul = () => { let v = pow(); while (peek() === "*" || peek() === "/") { const o = take(); const r = pow(); v = o === "*" ? v * r : v / r; } return v; };
  const add = () => { let v = mul(); while (peek() === "+" || peek() === "-") { const o = take(); const r = mul(); v = o === "+" ? v + r : v - r; } return v; };
  try {
    const v = add();
    if (i !== toks.length || !isFinite(v)) return null;
    return +v.toPrecision(12);
  } catch (e) { return null; }
}

function buildSuggestions(list) {
  const q = $("#bar-input").value.trim();
  const out = [];
  const c = q ? calc(q) : null;
  if (c !== null) out.push({ type: "calc", title: c.toLocaleString(document.documentElement.lang, { maximumFractionDigits: 10 }), value: String(c) });
  // Từ khoá tìm trên một trang: gõ @ để thấy danh sách, như Zen.
  const kwm = q.match(/^@(\S*)(\s+(.*))?$/);
  if (kwm) {
    const k = kwm[1].toLowerCase();
    const hit = SITE_KW.filter(([names]) => names.some((n) => n.startsWith(k)));
    if (kwm[3] && kwm[3].trim()) {
      const exact = SITE_KW.find(([names]) => names.includes(k));
      if (exact) { out.push({ type: "go", title: T("Tìm “{query}” trên {site}", { query: kwm[3].trim(), site: exact[1] }), url: "", query: q }); return out; }
    } else {
      for (const [names, label] of hit) out.push({ type: "kw", title: label, kw: names[0] });
    }
  }
  // Địa chỉ nội bộ (deskway://...): mở trang đó, không tìm kiếm.
  const inn = internalOf(q) || (q.toLowerCase().startsWith("deskway://") ? INTERNAL.find(([u]) => u.startsWith(q.toLowerCase().replace(/\/+$/, ""))) : null);
  if (inn) { out.push({ type: "action", title: inn[1], run: inn[3], internal: inn[0] }); }
  else if (q) out.push({ type: "go", title: q, url: "" });
  let exactCommand = -1;
  if (q.length >= 2 && barMode !== "find") {
    const f = fold(q).replace(/^>\s*/, "").trim().replace(/\s+/g, " ");
    const words = f.split(" ").filter(Boolean);
    // Chỉ lệnh có danh sách alias an toàn được ưu tiên khi khớp chính xác.
    // Thoát, đóng cửa sổ, dọn tab, xoá hoặc thao tác nhạy cảm vẫn phải chọn rõ.
    const matches = [];
    ACTIONS.forEach(([name, kw, run, aliases], command) => {
      const exact = !!aliases && (fold(name) === f || aliases.includes(f));
      const hay = fold(name) + " " + kw + " " + (aliases || []).join(" ");
      if (exact && exactCommand < 0) exactCommand = command;
      if (words.length && (exact || words.every((w) => hay.includes(w)))) {
        matches.push({ type: "action", title: name, run, command });
      }
    });
    const exact = matches.find((s) => s.command === exactCommand);
    if (exact) out.push(exact);
    out.push(...matches.filter((s) => s.command !== exactCommand).slice(0, exact ? 2 : 3));
  }
  // Tab đang mở, trang hay vào khớp đầu tên miền hay tiêu đề lên trước các dòng tìm kiếm; bỏ trang trùng,
  // mỗi tên miền tối đa 2 dòng lịch sử.
  const fq = fold(q).replace(/^https?:\/\/(www\.)?/, "");
  const lead = [], rest = [], seen = new Set(), perHost = {};
  for (const s of list) {
    const key = (s.url || "").replace(/^https?:\/\/(www\.)?/, "").replace(/[?#].*$/, "").replace(/\/$/, "");
    if (key && seen.has(key)) continue;
    seen.add(key);
    const h = hostOf(s.url || "");
    perHost[h] = (perHost[h] || 0) + 1;
    if (s.type !== "tab" && perHost[h] > 2) continue;
    const starts = fq && (h.startsWith(fq) || fold(s.title || "").startsWith(fq) || baseDomain(h).startsWith(fq));
    (starts ? lead : rest).push(s);
  }
  lead.sort((a, b) => (b.type === "tab") - (a.type === "tab"));
  // Gõ đúng đầu tên một trang (một từ, không dấu cách): Enter mở trang đó, dòng tìm kiếm ở ngay dưới.
  const clear = lead[0] && fq.length >= 2 && !/\s/.test(q) && !/[./:]/.test(q.slice(-1)) && hostOf(lead[0].url || "").startsWith(fq);
  if (clear) {
    const gi = out.findIndex((x) => x.type === "go" && !x.query);
    if (gi >= 0) out.splice(gi, 0, lead.shift());
  }
  for (const s of lead) out.push(s);
  if (q && engine.q === q) for (const t of engine.list.slice(0, lead.length ? 3 : 5)) out.push({ type: "search", title: t, url: "" });
  for (const s of rest) out.push(s);
  // Tên/alias khớp chính xác của lệnh an toàn được đưa lên đầu ngay cả khi chưa có gợi ý mạng.
  if (exactCommand >= 0) {
    const ai = out.findIndex((x) => x.type === "action" && x.command === exactCommand);
    if (ai > 0) out.unshift(out.splice(ai, 1)[0]);
  }
  return calm() ? groupSuggestions(out) : out;
}
// Calm Workspace: gợi ý xếp theo nhóm có tên. Dòng đầu (việc phím Enter sẽ làm) và dòng tìm đúng chữ đang gõ
// ngay dưới nó giữ nguyên chỗ, nên gõ rồi Enter hay mũi tên xuống Enter vẫn như cũ. Các dòng sau gom theo nhóm.
const SUG_GROUPS = [["tab", T("Tab đang mở")], ["history", T("Lịch sử")], ["bookmark", T("Dấu trang")], ["action", T("Lệnh")], ["search", T("Tìm kiếm")]];
const sugGroup = (s) => (s.type === "archived" ? "history" : s.type === "go" || s.type === "kw" || s.type === "calc" ? "search" : SUG_GROUPS.some(([g]) => g === s.type) ? s.type : "history");
let sugTop = 1;
function groupSuggestions(out) {
  sugTop = out[1] && out[1].type === "go" ? 2 : 1;
  const rest = out.slice(sugTop);
  return out.slice(0, sugTop).concat(...SUG_GROUPS.map(([g]) => rest.filter((s) => sugGroup(s) === g)));
}
const sugHead = (i) => {
  if (!calm() || i < sugTop) return "";
  const g = sugGroup(sugItems[i]);
  return i === sugTop || sugGroup(sugItems[i - 1]) !== g ? `<div class="sg">${SUG_GROUPS.find(([k]) => k === g)[1]}</div>` : "";
};
// Phím tắt của một lệnh, để hiện ở cuối dòng.
const ACTION_KEY = { [T("Cửa sổ mới")]: "new_window", [T("Không gian riêng tư")]: "private", [T("Chia đôi màn hình")]: "split", [T("Thôi chia màn hình")]: "unsplit", [T("Chia lưới 4 ô")]: "split_grid", [T("Chia cột cạnh nhau")]: "split_cols", [T("Chia hàng chồng nhau")]: "split_rows", [T("Ghim hoặc bỏ ghim tab")]: "pin", [T("Thu gọn thanh bên")]: "compact", [T("Dọn tab chưa ghim")]: "clear_space", [T("Mở lại tab vừa đóng")]: "reopen", [T("Lịch sử")]: "history", [T("Dấu trang")]: "bookmarks", [T("Mặt bàn")]: "desk", [T("In trang")]: "print" };
function actionKey(title) {
  const k = (S.shortcuts || []).find((x) => x.name === ACTION_KEY[title]);
  return k && k.combo ? `<span class="k">${esc(k.combo)}</span>` : "";
}

function renderSuggest() {
  const box = $("#suggest");
  if (!barMode || !sugItems.length) { box.hidden = true; return; }
  box.hidden = false;
  box.innerHTML = sugItems.map((s, i) => sugHead(i) + sugRow(s, i)).join("");
  // Danh sách theo nhóm có thể dài hơn khung: dòng đang chọn luôn ở trong tầm nhìn.
  const el = box.querySelector(".sug.sel");
  if (el) el.scrollIntoView({ block: "nearest", inline: "nearest" });
}
function sugRow(s, i) {
    const sel = i === sugSel ? "sel" : "";
    if (s.type === "kw") {
      return `<div class="sug ${sel}" data-sug="${i}"><svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="6"/><path d="m20 20-4.5-4.5"/></svg><span class="t">${T("@{keyword} · tìm trên {site}", { keyword: esc(s.kw), site: esc(s.title) })}</span><span class="k">Tab</span></div>`;
    }
    if (s.type === "calc") {
      return `<div class="sug ${sel}" data-sug="${i}"><svg viewBox="0 0 24 24"><rect x="5" y="3" width="14" height="18" rx="2"/><path d="M8 7h8M8 12h2M14 12h2M8 16h2M14 16h2"/></svg><span class="t">= ${esc(s.title)}</span><span class="k">${T("Enter để chép")}</span></div>`;
    }
    if (s.type === "action") {
      if (s.internal) return `<div class="sug ${sel}" data-sug="${i}"><svg class="sico" viewBox="0 0 24 24"><path d="m9 6 6 6-6 6"/></svg><span class="t">${T("Mở {title}", { title: esc(s.title) })}<br><span class="u">${esc(s.internal)}</span></span><span class="k">Enter</span></div>`;
      return `<div class="sug ${sel}" data-sug="${i}"><svg class="sico" viewBox="0 0 24 24"><path d="m9 6 6 6-6 6"/></svg><span class="t">${esc(s.title)}</span>${calm() ? actionKey(s.title) : `<span class="k">${T("Lệnh")}</span>`}</div>`;
    }
    if (s.type === "search") {
      return `<div class="sug ${sel}" data-sug="${i}">${ICON.search}<span class="t">${esc(s.title)}</span></div>`;
    }
    if (s.type === "go" && s.query) {
      return `<div class="sug ${sel}" data-sug="${i}">${ICON.search}<span class="t">${esc(s.title)}</span><span class="k">Enter</span></div>`;
    }
    if (s.type === "go") {
      const looksUrl = /^[^\s]+\.[a-z]{2,}(\/|$)|^https?:|^localhost/i.test(s.title);
      return `<div class="sug ${sel}" data-sug="${i}">${ICON.search}
        <span class="t">${looksUrl ? T("Mở “{title}”", { title: esc(s.title) }) : T("Tìm “{title}”", { title: esc(s.title) })}</span><span class="k">Enter</span></div>`;
    }
    const label = calm() && i >= sugTop && s.type !== "archived" ? "" : s.type === "tab" ? `<span class="k">${T("Đang mở")}</span>` : s.type === "bookmark" ? `<span class="k">${T("Dấu trang")}</span>` : s.type === "archived" ? `<span class="k">${T("Đã lưu trữ")}</span>` : "";
    return `<div class="sug ${sel}" data-sug="${i}">${fav(s)}<span class="t">${esc(s.title || s.url)}<br><span class="u">${esc(prettyUrl(s.url))}</span></span>${label}</div>`;
}

function pickSuggestion(i) {
  const s = sugItems[i];
  if (!s) return;
  const newTab = barMode === "new";
  if (s.type === "kw") { const inp = $("#bar-input"); inp.value = `@${s.kw} `; inp.focus(); inp.dispatchEvent(new Event("input")); return; }
  if (s.type === "calc") { __dw.copy(s.value); toast(T("Đã chép {value}", { value: s.title })); $("#bar-input").blur(); closeBar(); return; }
  if (s.type === "action") { $("#bar-input").blur(); closeBar(); s.run(); return; }
  if (s.type === "search") { send({ cmd: "go", text: s.title, new_tab: barMode === "new" || !S.active }); $("#bar-input").blur(); closeBar(); return; }
  if (s.type === "tab") send({ cmd: "activate", tab: s.tab });
  else if (s.type === "archived") send({ cmd: "unarchive", url: s.url });
  else if (s.type === "go") send({ cmd: "go", text: s.query || s.title, new_tab: newTab || !S.active });
  else send({ cmd: "go", text: s.url, new_tab: newTab || !S.active });
  $("#bar-input").blur();
  closeBar();
}

$("#bar").addEventListener("mousedown", (e) => {
  if (e.target.id === "shield" || e.target.closest("#zoom")) return;
  if (!barMode) { e.preventDefault(); openBar("go"); }
});
$("#bar-host").addEventListener("click", (e) => {
  if (e.detail === 0 && !barMode) openBar("go");
});
$("#bar-ico").addEventListener("click", (e) => {
  if (e.detail === 0 && !barMode) openBar("go");
});
$("#bar-input").addEventListener("input", () => {
  const q = $("#bar-input").value;
  if (barMode === "find") { lastFind = q; send({ cmd: "find", text: q, forward: true, next: false }); return; }
  // Đang gõ chữ khác địa chỉ trang: biểu tượng kính lúp (ổ khoá chỉ đúng với trang đang mở).
  $("#bar-ico").innerHTML = q && q !== S.activeUrl && q !== prettyUrl(S.activeUrl) ? '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>'
    : (S.activeUrl.startsWith("https://") ? ICON.lock : '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>');
  requestSuggestions(q.trim());
});
$("#bar-input").addEventListener("keydown", (e) => {
  if (barMode === "find") {
    const step = (forward) => { const v = $("#bar-input").value; if (v) send({ cmd: "find", text: v, forward, next: true }); e.preventDefault(); };
    if (e.key === "Enter" || e.key === "F3") step(!e.shiftKey);
    else if (e.key === "ArrowDown") step(true);
    else if (e.key === "ArrowUp") step(false);
    else if (e.key === "Escape") { $("#bar-input").blur(); closeBar(); }
    return;
  }
  if (e.key === "ArrowDown") { sugSel = Math.max(0, Math.min(sugSel + 1, sugItems.length - 1)); renderSuggest(); e.preventDefault(); }
  else if (e.key === "ArrowUp") { sugSel = Math.max(sugSel - 1, 0); renderSuggest(); e.preventDefault(); }
  else if (e.key === "Enter") { pickSuggestion(sugSel); e.preventDefault(); }
  else if (e.key === "Tab" && !e.shiftKey) {
    const i = sugItems[sugSel]?.type === "kw" ? sugSel : sugItems.findIndex((x) => x.type === "kw");
    if (i >= 0) { pickSuggestion(i); e.preventDefault(); }
  }
  else if (e.key === "Escape") { $("#bar-input").blur(); closeBar(); }
});
$("#bar-input").addEventListener("blur", () => {
  const epoch = barEpoch;
  clearTimeout(barBlurT);
  barBlurT = setTimeout(() => { if (barEpoch === epoch && !$("#bar-input").matches(":focus")) closeBar(); }, 120);
});
$("#suggest").addEventListener("mousedown", (e) => {
  const el = e.target.closest("[data-sug]");
  if (el) { e.preventDefault(); pickSuggestion(+el.dataset.sug); }
});
// Mức phóng to (Khánh: "cần có 1 chỗ để báo người dùng đang zoom bao nhiêu % và reset về 100%").
// Trang không ở 100%: chip "110%" nằm trong ô địa chỉ. Mỗi lần phóng to thu nhỏ (phím, nút, Ctrl+lăn chuột),
// chip mở rộng thành − 110% + Về 100% vài giây rồi thu lại; con trỏ đang ở trên thì giữ nguyên.
const zoomUi = { until: 0, hover: false, t: 0, html: "" };
function renderZoom() {
  const el = $("#zoom"); if (!el || !S) return;
  const z = S.zoom;
  const keyboardFocus = sidebarFocus(el);
  const open = !!z && (zoomUi.hover || zoomUi.until > Date.now() || !!keyboardFocus);
  if (!z || (z === 100 && !open)) { el.hidden = true; zoomUi.html = ""; return; }
  el.hidden = false;
  el.classList.toggle("open", open);
  const html = open
    ? `<button class="zb" data-zoom="-1" data-sb-key="zoom:-1" title="${T("Thu nhỏ (Ctrl+-)")}" aria-label="${T("Thu nhỏ (Ctrl+-)")}">−</button><span class="zp">${z}%</span><button class="zb" data-zoom="1" data-sb-key="zoom:1" title="${T("Phóng to (Ctrl+=)")}" aria-label="${T("Phóng to (Ctrl+=)")}">+</button><button class="zr" data-zoom="0" data-sb-key="zoom:0" aria-label="${T("Về cỡ gốc (Ctrl+0)")}" title="${T("Về cỡ gốc (Ctrl+0)")}" ${z === 100 ? "disabled" : ""}>${T("Về 100%")}</button>`
    : `<button type="button" class="zp" aria-label="${T("Trang đang phóng {zoom}%. Bấm để chỉnh hoặc về 100%.", { zoom: z })}">${z}%</button>`;
  if (html !== zoomUi.html) { el.innerHTML = html; zoomUi.html = html; sidebarFocusRestore(keyboardFocus); }
  el.title = open ? "" : T("Trang đang phóng {zoom}%. Bấm để chỉnh hoặc về 100%.", { zoom: z });
}
function zoomKeepOpen(ms) {
  zoomUi.until = Date.now() + ms;
  clearTimeout(zoomUi.t); zoomUi.t = setTimeout(renderZoom, ms + 30);
  renderZoom();
}
window.__dw.zoomFlash = (z) => {
  if (S) S.zoom = z;
  zoomKeepOpen(2500);
  // Thanh bên đang thu gọn (không thấy ô địa chỉ): báo bằng một dòng nhắc ngắn.
  if (folded() && !topOn && !document.body.classList.contains("floating")) toast(z === 100 ? T("Trang về cỡ 100%") : T("Trang đang phóng {zoom}% · Ctrl+0 để về 100%", { zoom: z }));
};
$("#zoom").addEventListener("mousedown", (e) => e.preventDefault());
$("#zoom").addEventListener("click", (e) => {
  e.stopPropagation();
  const b = e.target.closest("[data-zoom]");
  if (b) { if (!b.disabled) send({ cmd: "zoom", dir: +b.dataset.zoom }); zoomKeepOpen(3000); return; }
  zoomKeepOpen(4000);
  if (e.detail === 0) $("#zoom").querySelector("button")?.focus({ preventScroll: true });
});
$("#zoom").addEventListener("focusout", () => setTimeout(renderZoom, 0));
$("#zoom").addEventListener("mouseenter", () => { zoomUi.hover = true; });
$("#zoom").addEventListener("mouseleave", () => { zoomUi.hover = false; zoomKeepOpen(1200); });

// Bảng thông tin trang: trạng thái kết nối, bảo vệ theo trang, quyền và công cụ.
$("#shield").addEventListener("click", () => {
  if (!S || barMode === "find" || !S.activeUrl) return;
  if ($("#siteinfo")) return closeSiteInfo();
  closeSidebarMenu(); closeBoost();
  renderSiteInfo();
});
const PERM_NAMES = [[4, "camera"], [4096, T("micro")], [256, T("vị trí")], [32768, T("thông báo")], [16, T("bộ nhớ tạm")], [16384, T("tải nhiều file")], [128, T("phông chữ máy")], [8192, T("thiết bị MIDI")], [8388608, T("quản lý cửa sổ")], [16777216, T("đọc ghi file")], [65536, T("khoá bàn phím")], [131072, T("khoá chuột")], [67108864, T("mạng nội bộ")], [268435456, T("cảm biến")]];
function permText(bits) { const n = PERM_NAMES.filter(([b]) => bits & b).map(([, x]) => x); return n.length ? n.join(", ") : T("quyền khác"); }
let siteInfoTarget = null;
function closeSiteInfo() { const el = $("#siteinfo"); if (el) el.remove(); siteInfoTarget = null; $("#shield")?.setAttribute("aria-expanded","false"); }
function siteConnection(url, danger) {
  let u; try { u = new URL(url); } catch { return {kind:"local",host:"",title:T("Trang hiện tại"),detail:T("Không có kết nối web.")}; }
  const web = u.protocol === "https:" || u.protocol === "http:";
  const host = web ? u.hostname : "";
  if (danger && web) return {kind:"warning", host, title:T("Trang có cảnh báo bảo mật"), detail:T("Không nhập thông tin nhạy cảm ở trang này.")};
  if (u.protocol === "https:") return {kind:"secure", host, title:T("Kết nối HTTPS"), detail:T("Dữ liệu kết nối được mã hoá; không bảo đảm nội dung trang đáng tin.")};
  if (u.protocol === "http:") return {kind:"warning", host, title:T("Kết nối không mã hoá"), detail:T("Kết nối không mã hoá: đừng nhập mật khẩu hay số thẻ ở trang này.")};
  if (["deskway:", "chrome:", "chrome-extension:", "about:"].includes(u.protocol)) return {kind:"local",host:"",title:T("Trang nội bộ"),detail:T("Đây không phải kết nối tới một trang web.")};
  if (u.protocol === "file:") return {kind:"local",host:"",title:T("Tệp trên máy"),detail:T("Tệp cục bộ, không dùng kết nối HTTPS.")};
  return {kind:"local",host:"",title:T("Trang hiện tại"),detail:T("Không có kết nối web.")};
}
function renderSiteInfo() {
  const url = S.activeUrl || "", st = S.settings || {}, ab = S.adblock || {}, info = siteConnection(url, S.danger);
  const host = info.host, web = !!host && !!ab.site;
  siteInfoTarget = { tab: S.active, url, host: ab.site || host, profile: S.activeProfile || "" };
  const norm = host.replace(/^www\./, "");
  const perms = web ? Object.entries(st.site_permissions || {}).filter(([o]) => hostOf(o) === norm) : [];
  const zapped = web ? (st.zapped || {})[norm] || [] : [];
  const blocking = st.adblock !== false && !ab.siteAllowed;
  const person = web ? host : prettyUrl(url) || T("Trang hiện tại");
  const mark = info.kind === "secure" ? ICON.lock : info.kind === "warning" ? '<path d="M12 3 2 21h20L12 3zM12 9v5M12 17h.01"/>' : '<path d="M4 5h16v14H4zM4 9h16"/>';
  let el = $("#siteinfo");
  if (!el) { el = document.createElement("div"); el.id = "siteinfo"; el.className = "card siteinfo"; el.setAttribute("role","dialog"); el.setAttribute("aria-label",T("Thông tin trang")); document.querySelector("#app .bar-wrap, #app #pinned").before(el); floatCard(el); }
  $("#shield")?.setAttribute("aria-expanded","true");
  el.innerHTML = `<header class="popup-head"><div class="popup-mark ${info.kind}"><svg viewBox="0 0 24 24">${mark}</svg></div><div class="popup-heading"><strong title="${esc(person)}">${esc(person)}</strong><small>${info.title}</small></div><button class="popup-close" data-si="close" title="${T("Đóng")}" aria-label="${T("Đóng")}">${ICON.close}</button></header>
    <div class="si-connection ${info.kind}">${esc(info.detail)}</div>
    ${web ? `<section class="si-section si-protect"><div class="si-metric"><div><small>${T("Quảng cáo và theo dõi đã chặn")}</small><strong>${Math.max(0,Number(ab.page)||0)}</strong></div><svg viewBox="0 0 24 24"><path d="M12 3 5 6v5c0 4.5 3 8.3 7 10 4-1.7 7-5.5 7-10V6z"/><path d="m9 12 2 2 4-5"/></svg></div><div class="si-row"><div class="si-desc"><strong>${T("Chặn quảng cáo")}</strong><small>${st.adblock === false ? T("Đã tắt trong Cài đặt") : blocking ? T("Đang bảo vệ trang này") : T("Đã tắt cho trang này")}</small></div><button class="si-toggle" role="switch" aria-label="${T("Chặn quảng cáo ở trang này")}" aria-checked="${blocking}" data-si="adblock" ${st.adblock === false ? "disabled" : ""}><i></i></button></div></section>
    <section class="si-section"><div class="si-label">${T("Quyền của trang")}</div>${perms.length ? perms.map(([o,[a,d]]) => `<div class="si-row"><div class="si-desc" title="${esc(o)}">${a ? `<span>${T("Cho phép")}: ${esc(permText(a))}</span>` : ""}${d ? `<span>${T("Chặn")}: ${esc(permText(d))}</span>` : ""}</div><button class="btn" data-si-forget="${esc(o)}">${T("Quên")}</button></div>`).join("") : `<p class="popup-empty">${T("Chưa lưu quyền riêng cho trang này.")}</p>`}
    ${zapped.length ? `<div class="si-row"><span>${T("Phần tử đã ẩn: {count}",{count:zapped.length})}</span><button class="btn" data-si="unzap">${T("Hiện lại")}</button></div>` : ""}</section>
    <footer class="si-actions"><button class="si-action" data-si="boost"><svg viewBox="0 0 24 24"><path d="m12 3 2.5 6.5L21 12l-6.5 2.5L12 21l-2.5-6.5L3 12l6.5-2.5z"/></svg><span><strong>${T("Boost trang")}</strong><small>${T("Màu, phông và nền tối")}</small></span><b>›</b></button>
    <button class="si-action" data-si="cookies"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8"/><path d="M8 10h.01M14 8h.01M15 14h.01M10 16h.01"/></svg><span><strong>${T("Xoá cookie")}</strong><small>${T("Chỉ hồ sơ đang dùng")}</small></span><b>›</b></button></footer>` : ""}`;
}
document.addEventListener("keydown", e => { if (e.key === "Escape" && $("#siteinfo")) { e.preventDefault(); e.stopImmediatePropagation(); closeSiteInfo(); $("#shield")?.focus({preventScroll:true}); } }, true);
document.addEventListener("click", (e) => {
  if (!$("#siteinfo")) return;
  if (!e.target.closest("#siteinfo, #shield")) { closeSiteInfo(); return; }
  const f = e.target.closest("[data-si-forget]");
  if (f) { const target = siteInfoTarget; send({ cmd: "site_perm_forget", origin: f.dataset.siForget }); setTimeout(() => { if (siteInfoTarget === target && $("#siteinfo")) renderSiteInfo(); }, 300); return; }
  const b = e.target.closest("[data-si]");
  if (!b || b.disabled) return;
  const target = siteInfoTarget;
  if (b.dataset.si === "close") return closeSiteInfo();
  if (!target || S.active !== target.tab || S.activeUrl !== target.url || (S.activeProfile || "") !== target.profile) return closeSiteInfo();
  const host = target.host;
  switch (b.dataset.si) {
    case "adblock": send({ cmd: "site_adblock", on: !!S.adblock.siteAllowed }); toast(S.adblock.siteAllowed ? T("Đã bật lại chặn quảng cáo trên {host}", { host }) : T("Đã tắt chặn quảng cáo trên {host}", { host })); return closeSiteInfo();
    case "unzap": send({ cmd: "unzap", host: host.replace(/^www\./, "") }); return closeSiteInfo();
    case "boost": closeSiteInfo(); return openBoost(target.url);
    case "cookies":
      if (confirm(T("Xoá cookie của {host} trong hồ sơ đang dùng? Bạn có thể bị đăng xuất khỏi trang này.", { host }))) { send({ cmd: "site_clear_cookies", tab: target.tab, url: target.url, profile: target.profile }); closeSiteInfo(); }
  }
});

// ---------------- Bấm chuột ----------------

document.addEventListener("click", (e) => {
  const translateConsent = e.target.closest("[data-translate-consent]");
  if (translateConsent) {
    if (translateConsent.disabled) return;
    for (const b of translateConsent.closest(".card").querySelectorAll("button")) b.disabled = true;
    send({ cmd: "translate_consent", token: translateConsent.dataset.token, allow: translateConsent.dataset.translateConsent === "1" });
    return;
  }
  const perm = e.target.closest("[data-perm]");
  if (perm) {
    const id = +perm.dataset.perm;
    send({ cmd: "permission", id, allow: perm.dataset.allow === "1", remember: perm.dataset.remember === "1" });
    return;
  }
  const dl = e.target.closest("[data-dl]");
  if (dl) {
    const k = dl.dataset.dl, id = +dl.dataset.id;
    if (k === "clear") send({ cmd: "downloads_clear" });
    else send({ cmd: "download_" + k, id, card: !!dl.closest("#cards") });
    return;
  }
  const pnl = e.target.closest("[data-panel]");
  if (pnl) { send({ cmd: "panel", index: +pnl.dataset.panel }); return; }
  const muteBtn = e.target.closest("[data-mute]");
  if (muteBtn) {
    const id = +muteBtn.dataset.mute;
    const t = findTab(id);
    send({ cmd: "mute", tab: id, on: !(t && t.muted) });
    return;
  }
  const closeBtn = e.target.closest("[data-close]");
  if (closeBtn) { send({ cmd: "close", tab: +closeBtn.dataset.close }); return; }
  const act = e.target.closest("[data-act]");
  if (act) return doAct(act.dataset.act, act);
  const islAdd = e.target.closest("[data-island-add]");
  if (islAdd) { send({ cmd: "new", island: +islAdd.dataset.islandAdd }); return; }
  const head = e.target.closest("[data-island-head]");
  if (head && !e.target.closest("input")) {
    const id = +head.dataset.islandHead;
    const isl = S.space.items.find((i) => i.id === id);
    send({ cmd: "collapse", island: id, collapsed: !isl.collapsed });
    return;
  }
  const tab = e.target.closest("[data-tab]");
  if (tab) { send({ cmd: "activate", tab: +tab.dataset.tab }); return; }
  const sp = e.target.closest("[data-space]");
  if (sp) { send({ cmd: "space_switch", space: +sp.dataset.space }); return; }
});

document.addEventListener("auxclick", (e) => {
  // Chuột giữa đóng tab.
  const tab = e.target.closest("[data-tab]");
  if (e.button === 1 && tab) send({ cmd: "close", tab: +tab.dataset.tab });
});

document.addEventListener("dblclick", (e) => {
  const head = e.target.closest("[data-island-head]");
  if (head) { renaming = +head.dataset.islandHead; render(); return; }
  if (e.target.closest(".top") && !e.target.closest("button")) send({ cmd: "window", action: "maximize" });
});

function doAct(a, el) {
  switch (a) {
    case "hint-close": return closeFeatureHint();
    case "win-close": return send({ cmd: "window", action: "close" });
    case "win-min": return send({ cmd: "window", action: "minimize" });
    case "win-max": return send({ cmd: "window", action: "maximize" });
    case "back": case "forward": case "reload": case "stop": return send({ cmd: a });
    case "new": return openBar("new");
    case "clear-undo": showUndo(0); return send({ cmd: "clear_undo" });
    case "compact":
      if (S.splitFold) { hover = false; clearTimeout(flashT); flashT = 0; return send({ cmd: "split_keep_sidebar" }); }
      return send({ cmd: "settings", patch: { compact: !S.settings.compact } });
    case "icons": return send({ cmd: "settings", patch: { sidebar_icons: !S.settings.sidebar_icons, compact: false } });
    case "settings": return send({ cmd: "open_settings" });
    case "desk": return toggleDesk();
    case "library": return send({ cmd: "open_library", section: "history" });
    case "clear-space": return send({ cmd: "clear_space" });
    case "downloads": panelMode = "downloads"; $("#panel").hidden = false; return renderDownloads();
    case "genpw-yes": return send({ cmd: "gen_password", id: +el?.dataset.cardId, use_it: true });
    case "genpw-no": return send({ cmd: "gen_password", id: +el?.dataset.cardId, use_it: false });
    case "login-fill": return send({ cmd: "login_fill", id: +el?.dataset.cardId, fill: true });
    case "login-fill-no": return send({ cmd: "login_fill", id: +el?.dataset.cardId, fill: false });
    case "login-save": return send({ cmd: "login_save", id: +el?.dataset.cardId, save: true });
    case "login-no": return send({ cmd: "login_save", id: +el?.dataset.cardId, save: false });
    case "login-never": return send({ cmd: "login_save", id: +el?.dataset.cardId, save: false, never: true });
    case "key-done": keyCard = 0; return renderCards();
    case "key-manage": keyCard = 0; renderCards(); return send({ cmd: "open_settings" });
    case "peek-tab": return send({ cmd: "peek_to_tab" });
    case "peek-close": return send({ cmd: "peek_close" });
    case "settings-close": $("#panel").hidden = true; return;
    case "space-add": {
      const n = S.spaces.length;
      return send({ cmd: "space_add", name: T("Không gian {n}", { n: n + 1 }), icon: ICONS[n % ICONS.length], color: COLORS[(n * 3) % COLORS.length] });
    }
    case "island-new": {
      if (S.active) send({ cmd: "group", tabs: [S.active], name: "" });
      return;
    }
  }
}

document.addEventListener("keydown", (e) => {
  if (renaming && e.target.id === "rename") {
    if (e.key === "Enter") finishRename(true);
    if (e.key === "Escape") finishRename(false);
  }
});
document.addEventListener("focusout", (e) => { if (e.target.id === "rename") finishRename(true); });
function finishRename(save) {
  const id = renaming;
  const v = $("#rename")?.value.trim();
  renaming = null;
  if (save && v) send({ cmd: "rename_island", island: id, name: v });
  render();
}

// ---------------- Menu chuột phải ----------------

const menu = $("#menu");
// Menu tab có các trang con ngay trong cùng khung: không mở lớp nổi mới, không tràn khỏi thanh bên.
let tabMenu = null, menuOpenSerial = 0, keyboardMenuAnchor = null;
document.addEventListener("keydown", (e) => {
  if (e.defaultPrevented || !e.target.closest || e.target.closest("input, textarea, select, [contenteditable=true]")) return;
  if (e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey)) {
    const target = e.target.closest("[data-sb-key], .brand-mark, #bar-host");
    if (!target) return;
    e.preventDefault();
    const r = target.getBoundingClientRect();
    const ev = new target.ownerDocument.defaultView.MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left, clientY: r.bottom });
    ev.dwKeyboard = true;
    target.dispatchEvent(ev);
    return;
  }
  // Tab/đảo có thể bị thay DOM giữa lúc nhấn và nhả phím Space (như cú bấm chuột).
  // Kích hoạt một lần ở keydown, không để trình duyệt phát thêm click vào lần nhả.
  // Các điều khiển role=button không phải nút thật cũng dùng cách này.
  if ((e.key === "Enter" || e.key === " ") && !e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey &&
      e.target.matches('button[data-sb-key], [role="button"]:not(button)')) {
    e.preventDefault();
    if (!e.repeat && !e.target.disabled) e.target.dispatchEvent(new e.target.ownerDocument.defaultView.MouseEvent("click", { bubbles: true, cancelable: true }));
  }
});
function restoreMenuAnchor() {
  const anchor = keyboardMenuAnchor;
  keyboardMenuAnchor = null;
  if (!anchor) return;
  const el = anchor.el.isConnected ? anchor.el :
    (anchor.key ? anchor.doc.querySelector(`[data-sb-key="${CSS.escape(anchor.key)}"]`) : null);
  if (el && el.getClientRects().length) el.focus({ preventScroll: true });
  else if (anchor.key && /^(close|mute):/.test(anchor.key)) {
    anchor.doc.querySelector(`[data-sb-key="${CSS.escape(anchor.key.replace(/^(close|mute):/, "tab:"))}"]`)?.focus({ preventScroll: true });
  }
}
function tabMenuLink(page, label, arrow = "") {
  return `<button type="button" data-tab-menu-page="${page}" aria-label="${esc(label)}" title="${esc(label)}"><span>${esc(label)}</span>${arrow ? `<span class="tm-arrow" aria-hidden="true">${arrow}</span>` : ""}</button>`;
}
function placeTabMenu() {
  if (!tabMenu) return;
  const { x, y, right } = tabMenu.anchor;
  // Giữ nhãn đầy đủ khi thanh bên hẹp và chữ bị rút gọn.
  for (const b of menu.querySelectorAll("button[data-m]")) b.title = b.firstElementChild.textContent;
  menu.style.left = Math.max(6, Math.min(right ? x - menu.offsetWidth : x, innerWidth - menu.offsetWidth - 6)) + "px";
  menu.style.top = Math.max(6, Math.min(y, innerHeight - menu.offsetHeight - 6)) + "px";
}
function showTabMenuPage(page, index = 0) {
  if (!tabMenu) return;
  if (page === "root") {
    menu.innerHTML = tabMenu.root;
  } else {
    const items = tabMenu[page];
    if (!Array.isArray(items)) return;
    // Nhiều đảo/không gian: chia trang thay vì bắt cuộn hoặc cắt bớt đích.
    const size = Math.max(1, Math.min(15, Math.floor((innerHeight - 22) / 30) - 3));
    const count = Math.max(1, Math.ceil(items.length / size));
    index = Math.max(0, Math.min(index, count - 1));
    menu.innerHTML = [
      tabMenuLink("root", T("Quay lại"), "‹"), "<hr>",
      ...items.slice(index * size, (index + 1) * size),
      count > 1 ? "<hr>" : "",
      index > 0 ? tabMenuLink(page + ":" + (index - 1), T("Trang trước"), "‹") : "",
      index + 1 < count ? tabMenuLink(page + ":" + (index + 1), T("Trang sau"), "›") : "",
    ].join("");
  }
  tabMenu.page = page;
  menu.scrollTop = 0;
  placeTabMenu();
  menu.querySelector("button")?.focus({ preventScroll: true });
}
menu.addEventListener("click", (e) => {
  const b = e.target.closest("[data-tab-menu-page]");
  if (!b || !tabMenu) return;
  const [page, index] = b.dataset.tabMenuPage.split(":");
  showTabMenuPage(page, Number(index || 0));
});
function closeSidebarMenu() {
  const m = $("#menu");
  if (m && !m.hidden) m.hidden = true;
}
document.addEventListener("keydown", (e) => {
  if (e.key !== "Escape" || menu.hidden) return;
  e.preventDefault();
  e.stopImmediatePropagation();
  closeSidebarMenu();
  restoreMenuAnchor();
}, true);
// Khi cửa sổ con menu nhận bàn phím, blur thanh bên không phải bấm ra ngoài.
// Chờ focus chuyển xong, kiểm tra menu hiện tại (không đụng menu vừa mở lại).
window.addEventListener("blur", () => {
  if (menu.hidden) return;
  const opened = menuOpenSerial;
  setTimeout(() => {
    const pop = POPS["dw-menu"];
    if (opened === menuOpenSerial && !menu.hidden &&
        !document.hasFocus() && !(pop?.shown && pop.doc?.hasFocus())) closeSidebarMenu();
  }, 60);
});
new MutationObserver(() => {
  if (menu.hidden) { tabMenu = null; delete menu.dataset.tabMenu; delete menu.dataset.extMenu; }
}).observe(menu, { attributes: true, attributeFilter: ["hidden"] });
document.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  keyboardMenuAnchor = e.dwKeyboard ? { el: e.target, doc: e.target.ownerDocument, key: e.target.dataset.sbKey } : null;
  tabMenu = null;
  delete menu.dataset.tabMenu;
  delete menu.dataset.extMenu;
  menu.style.maxHeight = "";
  const tabEl = e.target.closest("[data-tab]");
  const head = e.target.closest("[data-island-head]");
  const sp = e.target.closest("[data-space]");
  const onBar = e.target.closest(".bar-wrap, .topbar");
  const extBtn = e.target.closest("[data-ext-manage]");
  let html = "";
  if (extBtn) {
    closeSiteInfo();
    menu.dataset.extMenu = "1";
    html = extMenuHtml();
  } else if (onBar && !tabEl) {
    const top = !!S.settings.bar_top;
    html = [
      item("barcopy", T("Chép địa chỉ trang"), "Ctrl+Shift+C"),
      "<hr>",
      item(top ? "barplace:side" : "barplace:top", top ? T("Đưa thanh địa chỉ vào thanh bên") : T("Đặt thanh địa chỉ lên trên trang")),
    ].join("");
  } else if (tabEl) {
    const id = +tabEl.dataset.tab;
    const t = findTab(id);
    const pinned = tabEl.dataset.ctx === "pinned";
    const inIsland = tabEl.dataset.ctx.startsWith("island:");
    const myIsland = inIsland ? +tabEl.dataset.ctx.split(":")[1] : null;
    const islands = S.space.items.filter((i) => i.kind === "island" && i.id !== myIsland);
    const order = allTabs();
    const below = order.slice(order.indexOf(id) + 1).length;
    const more = [
      item(`label:${id}`, t && t.label ? T("Đổi tên tab (đang đặt riêng)") : T("Đổi tên tab")),
      item(`tabicon:${id}`, t && t.icon ? T("Đổi biểu tượng tab (emoji)") : T("Dùng emoji làm biểu tượng tab")),
      pinned && findTab(id)?.pinUrl && findTab(id).pinUrl !== findTab(id).url ? item(`pinreset:${id}`, T("Về trang đã ghim")) : "",
      pinned && findTab(id)?.pinUrl && findTab(id).pinUrl !== findTab(id).url ? item(`pinset:${id}`, T("Lấy trang này làm trang ghim")) : "",
      (S.detached || []).includes(id) ? item(`reattach:${id}`, T("Đưa về cửa sổ chính")) : item(`detach:${id}`, T("Tách ra cửa sổ riêng")),
      item(`share:${id}:${!tabEl.dataset.shared}`, tabEl.dataset.shared ? T("Chỉ ghim ở không gian này") : T("Ghim ở mọi không gian")),
      t ? item(`awake:${id}:${!t.keepAwake}`, t.keepAwake ? T("Cho phép tự ngủ") : T("Không bao giờ cho ngủ")) : "",
      t && !t.sleeping ? item(`zap:${id}`, T("Ẩn phần tử trên trang…")) : "",
      t && /^https?:/.test(t.url || "") ? item(`sharepage:${id}`, T("Chia sẻ trang…")) : "",
    ].filter(Boolean);
    const move = [
      inIsland ? item(`out:${id}`, T("Đưa ra khỏi đảo")) : (pinned ? "" : item(`group:${id}`, T("Tạo đảo mới từ tab này"))),
      ...(pinned ? [] : islands.map((i) => item(`toisland:${id}:${i.id}`, T("Đưa vào đảo “{name}”", { name: i.name })))),
      ...moveToSpaceItems(id),
    ].filter(Boolean);
    html = [
      item(`new-after:${id}`, inIsland ? T("Tab mới trong đảo này") : T("Tab mới"), inIsland ? "" : "Ctrl+T"),
      item(`reload:${id}`, T("Tải lại")),
      item(`dup:${id}`, T("Nhân bản tab")),
      t && /^https?:/.test(t.url) ? item(`bm:${id}`, id === S.active ? (S.bookmarked ? T("Bỏ dấu trang") : T("Thêm dấu trang")) : T("Thêm hoặc bỏ dấu trang"), id === S.active ? "Ctrl+D" : "") : "",
      t && t.url ? item(`copyurl:${id}`, T("Chép địa chỉ"), "Ctrl+Shift+C") : "",
      "<hr>",
      item(`pin:${id}:${!pinned}`, pinned ? T("Bỏ ghim") : T("Ghim lên đầu"), "Ctrl+Shift+P"),
      S.split && S.split.includes(id)
        ? item(`splitmv:${id}:-1`, T("Dời trang sang trước")) + item(`splitmv:${id}:1`, T("Dời trang sang sau")) + (S.split.length > 2 ? item(`splitrm:${id}`, T("Bỏ khỏi màn hình chia")) : item("unsplit", T("Thôi chia màn hình"), "Ctrl+Alt+U"))
        : (S.split && S.split.includes(S.active) && S.split.length < 4 ? item(`split:${id}`, T("Thêm vào màn hình chia"))
          : item(`split:${id}`, T("Chia đôi với tab đang mở"), "Ctrl+Shift+D")),
      move.length ? tabMenuLink("move", T("Đảo và không gian"), "›") : "",
      "<hr>",
      t && !t.sleeping && S.active !== id ? item(`sleep:${id}`, T("Cho ngủ ngay")) : "",
      t ? item(`mute:${id}:${!t.muted}`, t.muted ? T("Bật tiếng tab") : T("Tắt tiếng tab")) : "",
      t && /^https?:/.test(t.url || "") ? item(`boost:${id}`, T("Boost: chỉnh màu, phông cho trang này…")) : "",
      tabMenuLink("more", T("Thêm…"), "›"),
      "<hr>",
      item(`close:${id}`, T("Đóng tab"), "Ctrl+W", "danger"),
      order.length > 1 ? item(`closeothers:${id}`, T("Đóng các tab khác"), "", "danger") : "",
      below ? item(`closebelow:${id}`, T("Đóng {count} tab bên dưới", { count: below }), "", "danger") : "",
    ].join("");
    tabMenu = { root: html, more, move, page: "root", anchor: { x: e.clientX, y: e.clientY, right: !!e.dwRight } };
    menu.dataset.tabMenu = "1";
  } else if (head) {
    const id = +head.dataset.islandHead;
    const isl = S.space.items.find((i) => i.id === id);
    html = [
      item(`isladd:${id}`, T("Thêm tab vào đảo")),
      item(`collapse:${id}:${!isl.collapsed}`, isl.collapsed ? T("Mở rộng đảo") : T("Thu gọn đảo")),
      item(`rename:${id}`, T("Đổi tên đảo")),
      `<div class="swatches">${COLORS.map((c) => `<span role="button" tabindex="0" data-color="${c}" data-m="color:${id}:${c}" aria-label="${COLOR_NAME[c]}" title="${COLOR_NAME[c]}"></span>`).join("")}</div>`,
      "<hr>",
      item(`islfeed:${id}`, isl.feed ? T("Thôi theo dõi nguồn tin") : T("Thư mục sống: theo dõi nguồn tin RSS…")),
      item(`islsleep:${id}`, T("Cho cả đảo ngủ")),
      item(`islcopy:${id}`, T("Chép mọi địa chỉ trong đảo")),
      item(`ungroup:${id}`, T("Bỏ nhóm, giữ các tab")),
      ...(() => {
        const isls = S.space.items.filter((i) => i.kind !== "tab");
        const has = (pid) => isls.some((i) => i.id === pid);
        if (isl.parent != null && has(isl.parent)) return ["<hr>", item(`islparent:${id}:`, T("Đưa ra khỏi đảo cha"))];
        const hasKids = isls.some((i) => i.parent === id);
        const homes = hasKids ? [] : isls.filter((i) => i.id !== id && !(i.parent != null && has(i.parent)));
        return ["<hr>", item(`islchild:${id}`, T("Thêm đảo con")),
          ...homes.slice(0, 8).map((h) => item(`islparent:${id}:${h.id}`, T("Lồng vào đảo “{name}”", { name: esc(h.name || T("Không tên")) })))];
      })(),
      "<hr>",
      item(`closeisland:${id}`, T("Đóng cả đảo"), "", "danger"),
    ].join("");
  } else if (sp) {
    const id = +sp.dataset.space;
    const spObj = S.spaces.find((x) => x.id === id);
    html = [
      item(`spswitch:${id}`, T("Chuyển sang không gian này"), T("Alt+số")),
      item(`sprename:${id}`, T("Đổi tên không gian")),
      `<div class="swatches">${COLORS.map((c) => `<span role="button" tabindex="0" data-color="${c}" data-m="spcolor:${id}:${c}" aria-label="${COLOR_NAME[c]}" title="${COLOR_NAME[c]}"></span>`).join("")}</div>`,
      `<div class="swatches icons">${ICONS.map((c) => `<span role="button" tabindex="0" data-m="spicon:${id}:${c}" aria-label="${SPACE_ICON_NAME[c]}" title="${SPACE_ICON_NAME[c]}"><svg viewBox="0 0 24 24">${SPACE_ICONS[c]}</svg></span>`).join("")}</div>`,
      item(`spemoji:${id}`, T("Dùng emoji làm biểu tượng…")),
      id !== S.space.id ? item(`spmoveall:${id}`, T("Chuyển mọi tab đang xem sang đây")) : "",
      id !== S.space.id ? item(`spwindow:${id}`, T("Mở trong cửa sổ mới")) : "",
      spObj && spObj.profile !== "private" ? item(`splock:${id}:${!spObj.locked}`, spObj.locked ? T("Bỏ khoá Windows Hello") : T("Khoá bằng Windows Hello")) : "",
      item(`spexternal:${id}`, S.settings.external_space === id ? T("Thôi nhận liên kết từ ứng dụng khác") : T("Nhận liên kết từ ứng dụng khác ở đây")),
      "<hr>",
      spObj && spObj.profile !== "private" ? item(`spprofile:${id}:${spObj.profile ? 0 : 1}`, spObj.profile ? T("Dùng chung đăng nhập với không gian khác") : T("Đăng nhập riêng cho không gian này")) : "",
      item("private-new", T("Không gian riêng tư"), "Ctrl+Shift+N"),
      item(`spsleep:${id}`, T("Cho cả không gian ngủ")),
      S.spaces.length > 1 ? item(`spsleepother:${id}`, T("Cho các không gian khác ngủ")) : "",
      item("space-add", T("Thêm không gian mới")),
      item("ovmanage", T("Quản lý mọi không gian")),
      S.spaces.length > 1 ? item(`spremove:${id}`, T("Xoá không gian…"), "", "danger") : "",
    ].join("");
  } else {
    html = [
      item("new", T("Tab mới"), "Ctrl+T"),
      S.canReopen ? item("reopen", T("Mở lại tab vừa đóng"), "Ctrl+Shift+T") : "",
      S.active ? item("island-new", T("Gom tab đang mở vào đảo mới")) : "",
      item("space-add", T("Thêm không gian mới")),
      S.split ? item("unsplit", T("Thôi chia màn hình"), "Ctrl+Alt+U") : "",
      "<hr>",
      item("compact", S.settings.compact ? T("Mở rộng thanh bên") : T("Thu gọn thanh bên"), "Ctrl+Shift+S"),
      item("icons", S.settings.sidebar_icons ? T("Thanh bên đầy đủ") : T("Thanh bên chỉ còn biểu tượng")),
      item("settings", T("Cài đặt")),
      item("newwin", T("Cửa sổ mới"), "Ctrl+N"),
      "<hr>",
      item("quit", T("Thoát Deskway")),
    ].join("");
  }
  if (!html) return;
  menu.innerHTML = html;
  ++menuOpenSerial;
  menu.hidden = false;
  // Bấm chuột phải ở thanh địa chỉ trên trang: menu hiện ngay chỗ bấm, trong một cửa sổ con.
  if (e.target.ownerDocument !== document && menuFloat(e)) return;
  if (HOME.menu) { unpark("menu", menu); popShow("dw-menu", null); }
  menu.querySelector("button")?.focus({ preventScroll: true });
  if (tabMenu) { menu.scrollTop = 0; placeTabMenu(); return; }
  const r = menu.getBoundingClientRect();
  // Menu nằm gọn trong thanh bên (thanh bên là một khung riêng, phần tràn ra sẽ bị cắt).
  menu.style.left = Math.max(6, Math.min(e.dwRight ? e.clientX - r.width : e.clientX, innerWidth - r.width - 6)) + "px";
  menu.style.top = Math.max(6, Math.min(e.clientY, innerHeight - r.height - 6)) + "px";
});
function item(m, label, key = "", cls = "") {
  return `<button class="${cls}" data-m="${m}" aria-label="${esc(label)}" title="${esc(label)}"><span>${esc(label)}</span>${key ? `<span class="k">${key}</span>` : ""}</button>`;
}
function allTabs() {
  const out = [];
  for (const it of S.space.items) {
    if (it.kind === "tab") out.push(it.tab.id);
    else for (const t of it.tabs) out.push(t.id);
  }
  return out;
}
function islandOf(id) {
  return S.space.items.find((i) => i.kind === "island" && i.tabs.some((t) => t.id === id));
}
function moveToSpaceItems(id) {
  return S.spaces.filter((s) => s.id !== S.space.id)
    .map((s) => item(`tospace:${id}:${s.id}`, T("Chuyển sang {space}", { space: s.name })));
}
document.addEventListener("mousedown", (e) => {
  if (!menu.hidden && !e.target.closest("#menu")) closeSidebarMenu();
});
menu.addEventListener("click", (e) => {
  const el = e.target.closest("[data-m]");
  if (!el) return;
  // Ghim hay bỏ ghim tiện ích: menu vẫn mở để chỉnh tiếp nhiều tiện ích.
  if (el.dataset.m.startsWith("extpin:")) {
    const [, a, b] = el.dataset.m.split(":");
    extList = extList.map((x) => x.id === a ? { ...x, pinned: b === "true" } : x);
    const scroll = menu.querySelector(".exlist")?.scrollTop || 0;
    const wasFocused = el.matches(":focus");
    renderExts(); menu.innerHTML = extMenuHtml();
    const list = menu.querySelector(".exlist"); if (list) list.scrollTop = scroll;
    if (wasFocused) [...menu.querySelectorAll(".expin")].find(x => x.dataset.m.split(":")[1] === a)?.focus({ preventScroll: true });
    return send({ cmd: "ext_pin", id: a, on: b === "true" });
  }
  menu.hidden = true;
  const [k, a, b] = el.dataset.m.split(":");
  const id = +a;
  const sp = S.spaces.find((s) => s.id === id);
  switch (k) {
    case "barplace": return send({ cmd: "settings", patch: { bar_top: a === "top" } });
    case "barcopy": if (S.activeUrl) __dw.copy(S.activeUrl); return;
    case "newwin": return send({ cmd: "new_window" });
    case "quit": return send({ cmd: "quit" });
    case "extclose": return restoreMenuAnchor();
    case "extpop": return send({ cmd: "extension_popup", id: a });
    case "extpin": extList = extList.map((x) => x.id === a ? { ...x, pinned: b === "true" } : x); renderExts(); return send({ cmd: "ext_pin", id: a, on: b === "true" });
    case "extpage": return send({ cmd: "ext_page", id: a });
    case "extmanage": return send({ cmd: "extensions" });
    case "webstore": return send({ cmd: "web_store" });
    case "pin": return send({ cmd: "pin", tab: id, on: b === "true" });
    case "share": return send({ cmd: "share", tab: id, on: b === "true" });
    case "pinreset": return send({ cmd: "pin_url", tab: id, reset: true });
    case "pinset": return send({ cmd: "pin_url", tab: id, reset: false });
    case "split": return S.split && S.split.includes(id) ? send({ cmd: "unsplit" }) : send({ cmd: "split", tab: id });
    case "splitrm": return send({ cmd: "split_remove", tab: id });
    case "splitmv": return send({ cmd: "split_move", tab: id, by: +b });
    case "detach": return send({ cmd: "detach", tab: id });
    case "reattach": return send({ cmd: "reattach", tab: id });
    case "group": return send({ cmd: "group", tabs: [id], name: "" });
    case "out": return send({ cmd: "move", tab: id, space: S.space.id, target: { to: "list", index: S.space.items.length } });
    case "dup": return send({ cmd: "duplicate", tab: id });
    case "bm": return send({ cmd: "bookmark_toggle", tab: id });
    case "sleep": return send({ cmd: "sleep", tab: id });
    case "zap": return send({ cmd: "zap", tab: id });
    case "boost": { const t = findTab(id); if (t) openBoost(t.url); return; }
    case "sharepage": return send({ cmd: "share_page", tab: id });
    case "mute": return send({ cmd: "mute", tab: id, on: b === "true" });
    case "awake": return send({ cmd: "keep_awake", tab: id, on: b === "true" });
    case "tospace": return send({ cmd: "move", tab: id, space: +b, target: { to: "list", index: 0 } });
    case "close": return send({ cmd: "close", tab: id });
    case "rename": renaming = id; return render();
    case "color": return send({ cmd: "color_island", island: id, color: b });
    case "ungroup": return send({ cmd: "ungroup", island: id });
    case "islchild": return send({ cmd: "island_child", island: id });
    case "islparent": return send({ cmd: "island_parent", island: id, parent: b ? +b : null });
    case "closeisland": {
      // Đóng cả đảo con (Rust đóng theo cây đảo), nên đếm cả tab của đảo con:
      // đúng số trên đầu đảo và đúng số tab sẽ đóng.
      const isls = S.space.items.filter((i) => i.kind !== "tab");
      const ids = new Set([id]);
      for (let grew = true; grew;) {
        grew = false;
        for (const i of isls) if (i.parent != null && ids.has(i.parent) && !ids.has(i.id)) { ids.add(i.id); grew = true; }
      }
      const n = isls.filter((i) => ids.has(i.id)).reduce((a, i) => a + i.tabs.length, 0);
      if (n >= 4 && !confirm(T("Đóng cả đảo gồm {count} tab?", { count: n }))) return;
      return send({ cmd: "close_island", island: id });
    }
    case "sprename": {
      const name = prompt(T("Tên không gian"), sp.name);
      if (name) send({ cmd: "space_edit", space: id, name, icon: sp.icon, color: sp.color });
      return;
    }
    case "spcolor": return send({ cmd: "space_edit", space: id, name: sp.name, icon: sp.icon, color: b });
    case "spicon": return send({ cmd: "space_edit", space: id, name: sp.name, icon: b, color: sp.color });
    case "spemoji": {
      const e = (prompt(T("Gõ hoặc dán một emoji (Windows: phím Win + dấu chấm)"), /[^\x00-\x7F]/.test(sp.icon) ? sp.icon : "") || "").trim();
      if (e && /[^\x00-\x7F]/.test(e) && [...e].length <= 4) send({ cmd: "space_edit", space: id, name: sp.name, icon: e, color: sp.color });
      return;
    }
    case "spmoveall": return send({ cmd: "move_all", from: S.space.id, to: id });
    case "spwindow": return send({ cmd: "new_window", space: id });
    case "splock": return send({ cmd: "space_lock", space: id, on: b === "true" });
    case "spexternal": return send({ cmd: "settings", patch: { external_space: S.settings.external_space === id ? 0 : id } });
    case "spremove": openOverview(); return ovAskDelete(id);
    case "ovmanage": return openOverview();
    case "new": return openBar("new");
    case "reopen": return send({ cmd: "reopen_closed" });
    case "unsplit": return send({ cmd: "unsplit" });
    case "new-after": {
      const isl = islandOf(id);
      return isl ? send({ cmd: "new", island: isl.id }) : openBar("new");
    }
    case "reload": return send({ cmd: "reload_tab", tab: id });
    case "copyurl": { const t = findTab(id); return t && __dw.copy(t.url); }
    case "toisland": {
      const isl = S.space.items.find((i) => i.id === +b);
      return send({ cmd: "move", tab: id, space: S.space.id, target: { to: "island", island: +b, index: isl ? isl.tabs.length : 0 } });
    }
    case "label": {
      const t = findTab(id);
      const name = prompt(T("Tên tab (để trống để dùng tiêu đề trang)"), t ? (t.label || t.title || "") : "");
      if (name !== null) send({ cmd: "tab_label", tab: id, label: name });
      return;
    }
    case "tabicon": {
      const t = findTab(id);
      const e = prompt(T("Gõ hoặc dán một emoji (Windows: phím Win + dấu chấm). Để trống để dùng lại biểu tượng trang"), t && t.icon ? t.icon : "");
      if (e !== null) send({ cmd: "tab_icon", tab: id, icon: e.trim() });
      return;
    }
    case "closeothers": {
      const n = allTabs().length - 1;
      if (n >= 4 && !confirm(T("Đóng {count} tab khác?", { count: n }))) return;
      return send({ cmd: "close_others", tab: id });
    }
    case "closebelow": {
      const order = allTabs(); const n = order.slice(order.indexOf(id) + 1).length;
      if (n >= 4 && !confirm(T("Đóng {count} tab bên dưới?", { count: n }))) return;
      return send({ cmd: "close_below", tab: id });
    }
    case "isladd": return send({ cmd: "new", island: id });
    case "collapse": return send({ cmd: "collapse", island: id, collapsed: b === "true" });
    case "islsleep": return send({ cmd: "sleep_island", island: id });
    case "islfeed": {
      const isl = S.space.items.find((i) => i.id === id);
      if (isl && isl.feed) return send({ cmd: "feed_set", island: id, url: "" });
      const u = prompt(T("Địa chỉ nguồn tin RSS hoặc Atom (ví dụ https://vnexpress.net/rss/tin-moi-nhat.rss). Bài mới sẽ tự vào đảo này thành tab đang ngủ"), "");
      if (u && u.trim()) send({ cmd: "feed_set", island: id, url: u.trim() });
      return;
    }
    case "islcopy": {
      const isl = S.space.items.find((i) => i.id === id);
      return isl && __dw.copy(isl.tabs.map((t) => t.url).filter(Boolean).join("\n"));
    }
    case "spswitch": return send({ cmd: "space_switch", space: id });
    case "spprofile": {
      if (b === "1" && !confirm(T("Không gian này sẽ có cookie và đăng nhập riêng, như một trình duyệt khác: đăng nhập tài khoản thứ hai được. Tiện ích Chrome không chạy trong không gian này. Các tab đang mở sẽ tải lại."))) return;
      return send({ cmd: "space_profile", space: id, own: b === "1" });
    }
    case "spsleep": return send({ cmd: "sleep_space", space: id });
    case "spsleepother": return send({ cmd: "sleep_space", space: id, others: true });
    case "space-add": case "island-new": case "compact": case "settings": return doAct(k);
    case "private-new": return send({ cmd: "space_private" });
  }
});

// Boosts (như Zen): bảng chỉnh cho trang đang xem. Không vẽ lại theo mỗi lần cập nhật để kéo thanh trượt không bị ngắt.
const BOOST0 = { hue: -1, dark: false, contrast: 100, brightness: 100, saturate: 100, font: "", css: "" };
let boostHost = "", boostVal = null, boostT = 0;
function hostOf(u) { try { return new URL(u).hostname.replace(/^www\./, ""); } catch (e) { return ""; } }
function openBoost(url) {
  const h = hostOf(url);
  if (!h) return;
  boostHost = h;
  boostVal = Object.assign({}, BOOST0, (S.settings.boosts || {})[h] || {});
  renderBoost();
}
function closeBoost() { boostHost = ""; boostVal = null; const el = $("#boost"); if (el) el.remove(); }
function sendBoost(now) {
  clearTimeout(boostT);
  const go = () => send({ cmd: "boost", host: boostHost, boost: boostVal });
  if (now) go(); else boostT = setTimeout(go, 60);
}
function renderBoost() {
  let el = $("#boost");
  if (!el) { el = document.createElement("div"); el.id = "boost"; el.className = "card boost"; document.querySelector("#app .bar-wrap, #app #pinned").before(el); floatCard(el); }
  const b = boostVal;
  const slider = (k, label) => `<div class="bst-row"><span>${label}</span><input type="range" min="50" max="160" step="5" value="${b[k]}" data-boost="${k}"><span class="num" data-boost-num="${k}">${b[k]}%</span></div>`;
  const hues = [-1, 0, 30, 55, 140, 190, 220, 270, 320];
  el.innerHTML = `<div class="t">${T("Boost cho {host}", { host: esc(boostHost) })}</div>
    <div class="d">${T("Chỉ đổi cách trang hiện trên máy bạn, áp ngay cho mọi tab của trang này.")}</div>
    <div class="bst-hues">${hues.map((h) => `<button class="hue ${b.hue === h ? "on" : ""}" data-boost-hue="${h}" title="${h < 0 ? T("Không phủ màu") : T("Phủ màu")}" style="${h < 0 ? "" : `background:hsl(${h} 70% 55%)`}">${h < 0 ? "∅" : ""}</button>`).join("")}</div>
    <label class="bst-dark"><input type="checkbox" data-boost-dark ${b.dark ? "checked" : ""}> ${T("Nền tối cho trang chưa có chế độ tối")}</label>
    ${slider("contrast", T("Tương phản"))}${slider("brightness", T("Độ sáng"))}${slider("saturate", T("Độ đậm màu"))}
    <div class="bst-fonts">${[["", T("Của trang")], ["sans", T("Không chân")], ["serif", T("Có chân")], ["mono", T("Đơn cách")]].map(([v, l]) => `<button class="btn ${b.font === v ? "primary" : ""}" data-boost-font="${v}">${l}</button>`).join("")}</div>
    <textarea data-boost-css placeholder="${T("CSS riêng, ví dụ: .sidebar { display: none }")}" spellcheck="false">${esc(b.css)}</textarea>
    <div class="row"><button class="btn primary" data-act="boost-done">${T("Xong")}</button><button class="btn" data-act="boost-reset">${T("Bỏ Boost")}</button></div>`;
}
document.addEventListener("input", (e) => {
  if (!boostVal) return;
  const k = e.target.dataset && e.target.dataset.boost;
  if (k) { boostVal[k] = +e.target.value; const n = $(`[data-boost-num="${k}"]`); if (n) n.textContent = e.target.value + "%"; sendBoost(); return; }
  if (e.target.matches("[data-boost-dark]")) { boostVal.dark = e.target.checked; sendBoost(true); return; }
  if (e.target.matches("[data-boost-css]")) { boostVal.css = e.target.value; clearTimeout(boostT); boostT = setTimeout(() => sendBoost(true), 400); }
});
document.addEventListener("click", (e) => {
  if (!boostVal) return;
  const hb = e.target.closest("[data-boost-hue]");
  if (hb) { boostVal.hue = +hb.dataset.boostHue; sendBoost(true); renderBoost(); return; }
  const fb = e.target.closest("[data-boost-font]");
  if (fb) { boostVal.font = fb.dataset.boostFont; sendBoost(true); renderBoost(); return; }
  const a = e.target.closest("[data-act]");
  if (a && a.dataset.act === "boost-done") { sendBoost(true); closeBoost(); }
  if (a && a.dataset.act === "boost-reset") { boostVal = Object.assign({}, BOOST0); sendBoost(true); closeBoost(); }
});

// Xem trước tab ghim khi rê chuột (như Arc): ảnh nhỏ chụp lần cuối tab hiện, kèm tiêu đề.
let pinHoverT = 0, pinHoverId = 0;
// Thanh bên vẽ lại ô ghim thường xuyên: ô cũ bị thay thì không có mouseout, nên dựa vào mouseover của phần tử khác để biết đã rời ô.
document.addEventListener("mouseover", (e) => {
  const p = e.target.closest && e.target.closest(".pin[data-tab]");
  if (!p) {
    if (pinHoverId) { pinHoverId = 0; clearTimeout(pinHoverT); pinHoverT = 0; hidePinPreview(); }
    return;
  }
  const id = +p.dataset.tab;
  if (id === pinHoverId && (pinHoverT || $("#pin-preview"))) return;
  pinHoverId = id;
  clearTimeout(pinHoverT);
  hidePinPreview();
  pinHoverT = setTimeout(() => { pinHoverT = 0; if (pinHoverId === id && S.active !== id) send({ cmd: "thumb", tab: id }); }, 400);
});
document.addEventListener("mouseout", (e) => {
  const p = e.target.closest && e.target.closest(".pin[data-tab]");
  if (p && !(e.relatedTarget && p.contains(e.relatedTarget))) { pinHoverId = 0; clearTimeout(pinHoverT); pinHoverT = 0; hidePinPreview(); }
});
function hidePinPreview() { const el = $("#pin-preview"); if (el) el.remove(); }
function showPinPreview(tab, img) {
  if (pinHoverId !== tab) return;
  const t = findTab(tab);
  const tile = document.querySelector(`.pin[data-tab="${tab}"]`);
  if (!t || !tile) return;
  hidePinPreview();
  const el = document.createElement("div");
  el.id = "pin-preview";
  el.className = "pin-preview";
  el.innerHTML = `${img ? `<img src="data:image/jpeg;base64,${img}" alt="">` : ""}<div class="pp-t">${esc(t.title || "Tab")}${t.shared ? T(" · mọi không gian") : ""}</div><div class="pp-u">${esc((t.url || "").replace(/^https?:\/\/(www\.)?/, "").slice(0, 60))}</div>`;
  document.body.appendChild(el);
  const r = tile.getBoundingClientRect();
  el.style.top = Math.min(r.bottom + 6, innerHeight - el.offsetHeight - 8) + "px";
  el.style.left = "8px";
}

function findTab(id) {
  for (const t of S.space.pinned) if (t.id === id) return t;
  for (const it of S.space.items) {
    if (it.kind === "tab" && it.tab.id === id) return it.tab;
    if (it.kind === "island") for (const t of it.tabs) if (t.id === id) return t;
  }
  return null;
}

// ---------------- Kéo thả ----------------

let dropTarget = null;
function clearDrop() {
  document.querySelectorAll(".drop-before,.drop-after,.drop-into").forEach((el) => el.classList.remove("drop-before", "drop-after", "drop-into"));
}
document.addEventListener("dragstart", (e) => {
  const el = e.target.closest("[data-tab]");
  if (!el) return;
  dragTab = +el.dataset.tab;
  el.classList.add("dragging");
  e.dataTransfer.effectAllowed = "move";
  e.dataTransfer.setData("text/plain", String(dragTab));
  // Kéo ra trang để chia màn hình: Deskway theo con trỏ và vẽ khung xem trước trên trang.
  if (native) send({ cmd: "tab_drag_start", tab: dragTab });
});
document.addEventListener("dragend", (e) => {
  if (dragTab != null && native) send({ cmd: "tab_drag_end", tab: dragTab, inside: !!(e.dataTransfer && e.dataTransfer.dropEffect !== "none") });
  dragTab = null;
  clearDrop();
  if (pendingRender) render();
});
document.addEventListener("dragover", (e) => {
  if (dragTab == null) return;
  e.preventDefault();
  clearDrop();
  dropTarget = computeDrop(e);
  if (dropTarget?.el) dropTarget.el.classList.add(dropTarget.cls);
});
document.addEventListener("drop", (e) => {
  if (dragTab == null || !dropTarget) return;
  e.preventDefault();
  const t = dropTarget;
  if (t.swap != null) { send({ cmd: "split_swap", a: dragTab, b: t.swap }); clearDrop(); return; }
  if (t.space != null) send({ cmd: "move", tab: dragTab, space: t.space, target: { to: "list", index: 0 } });
  else send({ cmd: "move", tab: dragTab, space: S.space.id, target: t.target });
  // Kéo một trang đang chia màn hình về danh sách tab: đưa trang đó ra khỏi nhóm chia (như Zen).
  if (S.split && S.split.includes(dragTab)) send({ cmd: "split_remove", tab: dragTab });
  if (t.target?.to === "pinned") send({ cmd: "pin", tab: dragTab, on: true });
  clearDrop();
});

function computeDrop(e) {
  const sp = e.target.closest("[data-space]");
  if (sp) return { el: sp, cls: "drop-into", space: +sp.dataset.space };
  if (e.target.closest("#pinned")) {
    return { el: $("#pinned"), cls: "drop-into", target: { to: "pinned", index: S.space.pinned.length } };
  }
  const head = e.target.closest("[data-island-head]");
  if (head) {
    const id = +head.dataset.islandHead;
    return { el: head.parentElement, cls: "drop-into", target: { to: "island", island: id, index: 999 } };
  }
  const row = e.target.closest(".list [data-tab]");
  // Thả lên một trang đang chia màn hình: đổi chỗ hai trang (hoặc thay trang đó bằng tab đang kéo), như Zen.
  if (row && S.split && S.split.includes(+row.dataset.tab) && +row.dataset.tab !== dragTab) {
    return { el: row, cls: "drop-swap", swap: +row.dataset.tab };
  }
  if (row) {
    const r = row.getBoundingClientRect();
    const after = e.clientY > r.top + r.height / 2;
    const ctx = row.dataset.ctx;
    const id = +row.dataset.tab;
    let target;
    if (ctx.startsWith("island:")) {
      const isl = +ctx.split(":")[1];
      const tabs = S.space.items.find((i) => i.id === isl).tabs;
      const idx = tabs.findIndex((t) => t.id === id) + (after ? 1 : 0);
      target = { to: "island", island: isl, index: idx };
    } else {
      const idx = S.space.items.findIndex((i) => i.kind === "tab" && i.tab.id === id) + (after ? 1 : 0);
      target = { to: "list", index: idx };
    }
    return { el: row, cls: after ? "drop-after" : "drop-before", target };
  }
  const isl = e.target.closest("[data-island]");
  if (isl) return { el: isl, cls: "drop-into", target: { to: "island", island: +isl.dataset.island, index: 999 } };
  if (e.target.closest("#list")) return { el: null, target: { to: "list", index: S.space.items.length } };
  return null;
}

// ---------------- Cài đặt ----------------

function renderSettings() {
  const st = S.settings;
  $("#panel-head-title").textContent = T("Cài đặt");
  const sw = (key, on) => `<button class="switch ${on ? "on" : ""}" data-sw="${key}"></button>`;
  const sel = (key, opts) => `<select data-sel="${key}">${opts.map(([v, l]) => `<option value="${v}" ${String(st[key]) === String(v) ? "selected" : ""}>${l}</option>`).join("")}</select>`;
  $("#panel-body").innerHTML = `
    <div class="group"><h4>${T("Tiết kiệm RAM")}</h4>
      <div class="field"><div>${T("Cho tab ngủ sau")}<small>${T("Tab ngủ không còn tiến trình, bấm vào sẽ tải lại")}</small></div>
        ${sel("sleep_minutes", [[5, T("5 phút")], [15, T("15 phút")], [30, T("30 phút")], [60, T("1 giờ")], [240, T("4 giờ")], [0, T("Không bao giờ")]])}</div>
      <div class="field"><div>${T("Nén tab ẩn sau")}<small>${T("Tab ẩn được xả bộ nhớ đệm, tạm dừng và nén bộ nhớ. Bấm lại là chạy tiếp ngay, không tải lại")}</small></div>
        ${sel("cold_seconds", [[10, T("10 giây")], [30, T("30 giây")], [120, T("2 phút")], [600, T("10 phút")], [0, T("Tắt")]])}</div>
      <div class="field"><div>${T("Số tab thức cùng lúc")}<small>${T("Vượt quá thì tab lâu không dùng nhất ngủ ngay. Tab đang phát nhạc không tính")}</small></div>
        ${sel("max_awake", [[3, "3 tab"], [5, "5 tab"], [8, "8 tab"], [12, "12 tab"], [0, T("Không giới hạn")]])}</div>
      <div class="field"><div>${T("Chế độ bộ nhớ")}<small>${T("\"Tiết kiệm\" thu nhỏ bộ nhớ đệm của Chromium, nhẹ hơn khoảng 15%. Cần mở lại Deskway")}</small></div>
        ${sel("memory_mode", [["balanced", T("Cân bằng")], ["saver", T("Tiết kiệm")]])}</div>
      <div class="field"><div>${T("Tự lưu trữ tab lâu không dùng")}<small>${T("Như Arc: tab đóng lại nhưng tìm lại được ở thanh lệnh ({count} tab đã lưu trữ)", { count: S.archived || 0 })}</small></div>
        ${sel("archive_hours", [[0, T("Tắt")], [12, T("12 giờ")], [24, T("1 ngày")], [168, T("7 ngày")], [720, T("30 ngày")]])}</div>
      <div class="stat">${T("{tabs} tab: {awake} đang mở, trong đó {cold} đã nén; {sleeping} đang ngủ", { tabs: S.stats.tabs, awake: S.stats.awake, cold: S.stats.cold || 0, sleeping: S.stats.tabs - S.stats.awake })}</div>
    </div>
    <div class="group"><h4>${T("Chặn quảng cáo")}</h4>
      <div class="field"><div>${T("Chặn quảng cáo và theo dõi")}<small>EasyList, EasyPrivacy, uBlock, ABPVN</small></div>${sw("adblock", st.adblock)}</div>
      <div class="field"><div>${T("SponsorBlock trên YouTube")}<small>${T("Tự bỏ qua đoạn tài trợ, tự quảng cáo, kêu gọi đăng ký (dữ liệu cộng đồng sponsor.ajay.app)")}</small></div>${sw("sponsorblock", st.sponsorblock)}</div>
      <div class="stat">${T("Đã chặn {count} yêu cầu từ lúc mở. {allowed}", { count: S.adblock.total, allowed: st.allow_sites.length ? T("Trang tắt chặn: {sites}", { sites: esc(st.allow_sites.join(", ")) }) : "" })}</div>
    </div>
    ${Object.keys(st.zapped || {}).length ? `<div class="group"><h4>${T("Phần tử đã ẩn")}</h4>
      ${Object.entries(st.zapped).map(([h, l]) => `<div class="field"><div>${esc(h)}<small>${T("{n} phần tử", { n: l.length })}</small></div><button class="btn" data-unzap="${esc(h)}">${T("Khôi phục")}</button></div>`).join("")}
    </div>` : ""}
    <div class="group"><h4>${T("Giao diện")}</h4>
      <div class="field"><div>${T("Chủ đề")}</div>${sel("theme", [["auto", T("Theo Windows")], ["dark", T("Tối")], ["light", T("Sáng")]])}</div>
      <div class="field"><div>${T("Thanh bên thu gọn")}<small>${T("Ẩn thanh bên, rê chuột ra mép cửa sổ để hiện. Ctrl+Shift+S")}</small></div>${sw("compact", st.compact)}</div>
      <div class="field"><div>${T("Độ rộng thanh bên")}</div>${sel("sidebar_width", [[232, T("Hẹp")], [264, T("Vừa")], [300, T("Rộng")]])}</div>
    </div>
    <div class="group"><h4>${T("Tìm kiếm và phiên")}</h4>
      <div class="field"><div>${T("Công cụ tìm kiếm")}</div>${sel("search", [["google", "Google"], ["coccoc", "Cốc Cốc"], ["duckduckgo", "DuckDuckGo"], ["bing", "Bing"]])}</div>
      <div class="field"><div>${T("Mở lại các tab lần trước")}</div>${sw("restore_session", st.restore_session)}</div>
    </div>
    <div class="group"><h4>${T("Bảng web bên cạnh")}</h4>
      <div class="stat">${T("Mở Zalo, Messenger, Telegram… trong khung bên phải mà không cần tab, giữ đăng nhập.")}</div>
      ${(st.panels || []).map((p, i) => `<div class="field"><div>${esc(p.name)}<small>${esc(p.url)}</small></div><button class="btn" data-panel-rm="${i}">${T("Bỏ")}</button></div>`).join("")}
      <div class="field"><div><input id="pn-url" placeholder="${T("Địa chỉ, ví dụ web.whatsapp.com")}" style="width:100%;background:var(--row-active);border:0;border-radius:6px;padding:5px 7px;color:var(--fg);font:inherit"></div><button class="btn" data-panel-add>${T("Thêm")}</button></div>
    </div>
    <div class="group"><h4>${T("Nhập dữ liệu")}</h4>
      ${importHtml()}
    </div>
    <div class="group"><h4>${T("Mật khẩu")}</h4>
      ${passwordsHtml()}
    </div>
    <div class="group"><h4>${T("Tiện ích mở rộng")}</h4>
      <div class="stat">${T("Cài và quản lý tiện ích ở cửa sổ kiểu Chrome. Tiện ích đã cài chạy trong mọi tab.")}</div>
      <button class="link-btn" data-open="web_store">${T("Mở Cửa hàng Chrome")}</button>
      <button class="link-btn" data-open="extensions">${T("Quản lý tiện ích (chrome://extensions)")}</button>
      ${extList.map((x) => x.popup ? `<button class="link-btn" data-popup="${esc(x.id)}">${T("{name} · mở bảng điều khiển", { name: esc(x.name) })}</button>` : `<div class="stat">· ${esc(x.name)}</div>`).join("")}
    </div>
    <div class="group"><h4>${T("Cập nhật")}</h4>
      ${updateHtml()}
    </div>
    <div class="group"><h4>${T("Phím tắt")}</h4>
      <div class="stat">${T("Ctrl+T tab mới · Ctrl+L thanh lệnh · Ctrl+W đóng · Ctrl+Shift+T mở lại · Ctrl+Tab chuyển tab · Ctrl+1…9 tới tab · Ctrl+Alt+1…9 đổi không gian · Ctrl+Shift+D chia đôi · Ctrl+Shift+P ghim · Ctrl+Shift+S thu gọn · Ctrl+Shift+C chép địa chỉ · Ctrl+F tìm trong trang · F12 công cụ nhà phát triển")}</div>
    </div>`;
}
function updateHtml() {
  const u = S.update || {};
  const broken = u.status === "off";
  const auto = !!S.settings.auto_update && !broken;
  const line = broken
    ? T("Bản này không tự cập nhật được{reason}", { reason: u.message ? " (" + esc(u.message) + ")" : "" })
    : {
        idle: auto ? T("Deskway tự kiểm tra bản mới khi mở và mỗi 6 giờ") : T("Tự tải đang tắt"),
        checking: T("Đang kiểm tra bản mới"),
        latest: T("Đang dùng bản mới nhất"),
        ahead: T("Đang dùng bản mới hơn bản ổn định ({version})", { version: esc(u.new) }),
        held: T("Bản {version} không chạy được trên máy này, Deskway đợi bản kế tiếp", { version: esc(u.new) }),
        ready: T("Bản {version} đã tải xong{size}, sẽ cài khi tắt Deskway", { version: esc(u.new), size: u.mb ? ` (${u.mb} MB)` : "" }),
        error: T("Không kiểm tra được: {reason}", { reason: esc(u.message || "") }),
      }[u.status] || "";
  const swHtml = broken
    ? `<button class="switch" disabled title="${T("Bản này không tự cập nhật được")}"></button>`
    : `<button class="switch ${auto ? "on" : ""}" data-sw="auto_update" title="${T("Tự tải bản mới")}"></button>`;
  return `<div class="field"><div>Deskway ${esc(u.version || "")}<small>${line}</small></div>${swHtml}</div>
    ${u.status === "ready"
      ? `<button class="link-btn" data-open="update_restart">${T("Khởi động lại để cập nhật")}</button>`
      : `<button class="link-btn" data-open="update_check">${T("Kiểm tra bản mới")}</button>`}
    ${u.status === "ready" && u.notes ? `<div class="stat">${esc(u.notes)}</div>` : ""}`;
}
const IMPORT_CAN = T("Nhập được: tab đang mở, tab ghim và đảo tab (Opera, Chrome, Edge, Brave, Cốc Cốc), không gian và thư mục của Arc và Zen, dấu trang (cả Speed Dial của Opera), lịch sử, danh sách tiện ích để cài lại. Không sửa gì ở trình duyệt cũ.");
const IMPORT_CANNOT = T("Chưa nhập được: mật khẩu đọc thẳng (dùng file CSV ở mục Mật khẩu), cookie và phiên đăng nhập (phải đăng nhập lại), Workspaces của Opera (tab vẫn sang, gom theo cửa sổ), cài đặt của trình duyệt cũ.");
function importHtml() {
  if (!importState.scanned) {
    return `<button class="link-btn" data-imp="scan">${T("Tìm Opera One, Arc, Zen, Chrome, Edge… trên máy")}</button>
      <div class="stat">${IMPORT_CAN}</div><div class="stat">${IMPORT_CANNOT}</div>`;
  }
  let h = importState.sources.length
    ? importState.sources.map((s) => `<div class="field"><div>${esc(s.name)}<small>${esc(s.path)}</small></div>
        <button class="link-btn" style="width:auto;margin:0" data-imp="${esc(s.id)}">${importState.busy === s.id ? T("Đang nhập…") : T("Nhập")}</button></div>`).join("")
    : `<div class="stat">${T("Không thấy trình duyệt nào khác trên máy.")}</div>`;
  const r = importState.result;
  if (r) {
    const s = r.summary;
    h += `<div class="stat">${T("Từ {source}: thêm {spaces} không gian, {tabs} tab (đều đang ngủ), {islands} đảo, {bookmarks} dấu trang mới, {history} mục lịch sử mới.", { source: esc(r.source), spaces: s.spaces, tabs: s.tabs, islands: s.islands, bookmarks: s.bookmarks, history: s.history })}</div>`;
    h += (r.report || []).map((p) => `<div class="part ${p.ok ? "ok" : "no"}"><span>${p.ok ? "✓" : "✕"}</span><div><b>${esc(p.what)}</b> ${esc(p.detail)}</div></div>`).join("");
    h += r.notes.map((n) => `<div class="stat">${esc(n)}</div>`).join("");
    if (r.extensions.length) {
      h += `<div class="stat">${T("Tiện ích đã dùng, bấm để cài lại:")}</div>` + r.extensions.map((x) => x.store_url
        ? `<button class="link-btn" data-ext="${esc(x.store_url)}">${esc(x.name)}</button>`
        : `<div class="stat">${T("· {name} (tiện ích Firefox, tìm bản Chrome cùng tên)", { name: esc(x.name) })}</div>`).join("");
    }
  }
  return h;
}

function passwordsHtml() {
  if (!pwState.loaded) { send({ cmd: "passwords_list" }); pwState.loaded = true; }
  const steps = `<div class="stat">${T("Lấy mật khẩu từ Opera One: mở Cài đặt, vào Nâng cao › Quyền riêng tư và bảo mật › Mật khẩu, bấm dấu ⋮ cạnh “Mật khẩu đã lưu”, chọn Xuất mật khẩu và lưu file CSV. Chrome, Edge, Brave, Firefox, Zen và Bitwarden đều xuất được file như vậy.")}</div>`;
  let h = `<div class="field"><div>${T("Tự điền khi đăng nhập")}<small>${T("{summary}. Chỉ điền ở trang https đúng tên miền", { summary: pwState.count ? T("{count} mật khẩu đã lưu, mã hoá theo tài khoản Windows này", { count: pwState.count }) : T("Chưa có mật khẩu nào") })}</small></div><button class="switch ${S.settings.autofill_passwords ? "on" : ""}" data-sw="autofill_passwords"></button></div>
    ${steps}
    <button class="link-btn" data-pw="pick">${T("Nhập từ file CSV…")}</button>
    <input type="file" id="pw-file" accept=".csv,text/csv" hidden>`;
  if (pwState.msg) h += `<div class="part ${pwState.msg.ok ? "ok" : "no"}"><span>${pwState.msg.ok ? "✓" : "✕"}</span><div>${esc(pwState.msg.text)}${pwState.msg.ok && pwState.msg.imported ? T(". Giờ xoá file CSV đi (cả trong Thùng rác), vì nó chứa mật khẩu ở dạng chữ thường.") : ""}</div></div>`;
  if (pwState.count) {
    h += `<button class="link-btn" data-pw="toggle">${pwState.open ? T("Ẩn danh sách") : T("Xem {n} trang đã lưu", { n: pwState.count })}</button>`;
    if (pwState.open) h += pwState.sites.map((x) => `<div class="field"><div>${esc(x.host)}<small>${esc(x.user || T("(không có tên đăng nhập)"))}</small></div><button class="btn" data-pw-rm="${esc(x.host)}" data-pw-user="${esc(x.user)}">${T("Xoá")}</button></div>`).join("");
    h += `<button class="link-btn danger" data-pw="clear">${pwState.confirm ? T("Bấm lần nữa để xoá hết mật khẩu") : T("Xoá hết mật khẩu đã lưu")}</button>`;
  }
  return h;
}

$("#panel-body").addEventListener("change", (e) => {
  if (e.target.id !== "pw-file" || !e.target.files[0]) return;
  const f = e.target.files[0];
  if (f.size > 5e6) { toast(T("File quá lớn, đây không giống file mật khẩu")); return; }
  const rd = new FileReader();
  rd.onload = () => { send({ cmd: "passwords_import", csv: String(rd.result) }); e.target.value = ""; };
  rd.readAsText(f);
});

$("#panel-body").addEventListener("click", (e) => {
  const pw = e.target.closest("[data-pw]");
  if (pw) {
    const a = pw.dataset.pw;
    if (a === "pick") $("#pw-file").click();
    if (a === "toggle") { pwState.open = !pwState.open; renderSettings(); }
    if (a === "clear") { if (pwState.confirm) send({ cmd: "passwords_clear" }); else { pwState.confirm = true; renderSettings(); } }
    return;
  }
  const pr = e.target.closest("[data-pw-rm]");
  if (pr) { send({ cmd: "password_remove", host: pr.dataset.pwRm, user: pr.dataset.pwUser }); return; }
  const imp = e.target.closest("[data-imp]");
  if (imp) {
    if (imp.dataset.imp === "scan") send({ cmd: "import_scan" });
    else if (!importState.busy) { importState.busy = imp.dataset.imp; send({ cmd: "import", source: imp.dataset.imp }); renderSettings(); }
    return;
  }
  const uz = e.target.closest("[data-unzap]");
  if (uz) { send({ cmd: "unzap", host: uz.dataset.unzap }); return; }
  const rm = e.target.closest("[data-panel-rm]");
  if (rm) { if (!confirm(T("Bỏ bảng web này?"))) return; send({ cmd: "panel_remove", index: +rm.dataset.panelRm }); return; }
  if (e.target.closest("[data-panel-add]")) {
    const u = $("#pn-url").value.trim();
    if (u) { let name = u.replace(/^https?:\/\//, "").split(/[/.]/)[0]; if (name === "www" || name === "web") name = u.replace(/^https?:\/\//, "").split(".")[1] || name; send({ cmd: "panel_add", name: name.charAt(0).toUpperCase() + name.slice(1), url: u }); }
    return;
  }
  const pop = e.target.closest("[data-popup]");
  if (pop) { send({ cmd: "extension_popup", id: pop.dataset.popup }); return; }
  const ext = e.target.closest("[data-ext]");
  if (ext) { send({ cmd: "new", url: ext.dataset.ext }); return; }
  const sw = e.target.closest("[data-sw]");
  if (sw) { const k = sw.dataset.sw; send({ cmd: "settings", patch: { [k]: !S.settings[k] } }); return; }
  const op = e.target.closest("[data-open]");
  if (op) { send({ cmd: op.dataset.open }); }
});
$("#panel-body").addEventListener("change", (e) => {
  const s = e.target.closest("[data-sel]");
  if (!s) return;
  const k = s.dataset.sel;
  const v = /^\d+$/.test(s.value) ? +s.value : s.value;
  send({ cmd: "settings", patch: { [k]: v } });
});

// Dọn xong: một dòng ở chân thanh bên, bấm Hoàn tác là mọi tab về đúng chỗ. Đang rê chuột trên đó thì chưa tắt.
const undoBar = { t: 0, n: 0 };
function showUndo(n) {
  const el = $("#undo");
  clearTimeout(undoBar.t);
  undoBar.n = n;
  el.hidden = !n;
  if (!n) return;
  el.innerHTML = `<span>${T("Đã đóng {count} tab", { count: n })}</span><button data-act="clear-undo" aria-label="${T("Đưa các tab về chỗ cũ (Ctrl+Shift+T)")}" title="${T("Đưa các tab về chỗ cũ (Ctrl+Shift+T)")}">${T("Hoàn tác")}</button>`;
  // Thanh bên đang thu gọn (dọn bằng phím tắt): cho hiện ra một lúc để thấy nút Hoàn tác.
  if (folded() && !hover && !barMode) flashSidebar(6000);
  undoBar.t = setTimeout(undoGone, 10000);
}
function undoGone() {
  const el = $("#undo");
  if (el.matches(":hover")) { undoBar.t = setTimeout(undoGone, 1500); return; }
  el.hidden = true;
}

function toast(msg) {
  const t = $("#toast");
  t.textContent = msg;
  t.hidden = false;
  clearTimeout(toast.t);
  toast.t = setTimeout(() => (t.hidden = true), 2200);
}

matchMedia("(prefers-color-scheme: light)").addEventListener("change", render);

// ---------------- Kéo mép để chỉnh độ rộng ----------------

(() => {
  const r = $("#resizer");
  let start = null, raf = 0, px = 0;
  r.addEventListener("pointerdown", (e) => {
    if (!S || folded() || e.button !== 0) return;
    start = { x: e.screenX, w: S.settings.sidebar_width };
    r.setPointerCapture(e.pointerId);
    document.body.classList.add("resizing");
  });
  r.addEventListener("pointermove", (e) => {
    if (!start) return;
    // Nhả chuột khi con trỏ đang ở trên trang (view khác) thì thanh bên không nhận pointerup: thấy không còn
    // nút nào được giữ thì kết thúc, không để thanh bên tiếp tục đổi rộng theo chuột.
    if (!(e.buttons & 1)) { end(); return; }
    const dx = (e.screenX - start.x) * (S.settings.sidebar_right ? -1 : 1);
    px = Math.max(200, Math.min(420, Math.round((start.w + dx) / 4) * 4));
    if (!raf) raf = requestAnimationFrame(() => { raf = 0; if (px) send({ cmd: "sidebar_resize", px }); });
  });
  const end = () => {
    if (!start) return;
    start = null;
    document.body.classList.remove("resizing");
    if (raf) { cancelAnimationFrame(raf); raf = 0; }
    if (px) { send({ cmd: "sidebar_resize", px }); send({ cmd: "settings", patch: { sidebar_width: px } }); }
    px = 0;
  };
  r.addEventListener("pointerup", end);
  r.addEventListener("pointercancel", end);
  r.addEventListener("lostpointercapture", end);
  window.addEventListener("blur", end);
  r.addEventListener("dblclick", () => send({ cmd: "settings", patch: { sidebar_width: 264 } }));
})();

// ---------------- Chế độ xem thử (không có vỏ Rust) ----------------

const demo = (() => {
  let id = 100;
  const now = Date.now() / 1000;
  const demoTab = (title, url, extra = {}) => ({ id: ++id, title, url, favicon: "", sleeping: false, loading: false, blocked: 0, keepAwake: false, lastActive: now - 60 * (extra.ago || 3), ...extra });
  const gh = demoTab("GitHub · rust-lang/rust", "https://github.com/rust-lang/rust");
  const yt = demoTab("YouTube", "https://www.youtube.com/", { sleeping: true, savedMb: 212 });
  const mail = demoTab(T("Hộp thư · Gmail"), "https://mail.google.com/");
  const vne = demoTab(T("VnExpress - Báo tiếng Việt nhiều người xem nhất"), "https://vnexpress.net/", { blocked: 37 });
  const a1 = demoTab(T("Thời tiết Hà Nội cuối tuần"), "https://vnexpress.net/thoi-tiet", { ago: 9 });
  const a2 = demoTab(T("Giá xăng dầu hôm nay"), "https://vnexpress.net/kinh-doanh", { ago: 21 });
  const rs = demoTab("Lofi chill mix · YouTube Music", "https://music.youtube.com/watch?v=x", { audible: true });
  const rs2 = demoTab("adblock - Rust", "https://docs.rs/adblock/", { muted: true, ago: 25 });
  const fb = demoTab("Facebook", "https://www.facebook.com/", { sleeping: true, savedMb: 158 });
  const st = {
    spaces: [{ id: 1, name: T("Cá nhân"), icon: "home", color: "violet" }, { id: 2, name: T("Công việc"), icon: "work", color: "blue" }, { id: 3, name: T("Học Rust"), icon: "book", color: "green" }],
    space: {
      id: 1, name: T("Cá nhân"), icon: "home", color: "violet",
      pinned: [mail, yt, fb, gh],
      items: [
        { kind: "island", id: 50, name: "Vnexpress", color: "orange", collapsed: false, tabs: [vne, a1, a2] },
        { kind: "tab", tab: demoTab("Shopee Việt Nam", "https://shopee.vn/", { sleeping: true }) },
        { kind: "island", id: 51, name: "Rust", color: "green", collapsed: false, tabs: [rs, rs2] },
        { kind: "tab", tab: demoTab(T("Google Dịch"), "https://translate.google.com/") },
        { kind: "tab", tab: demoTab(T("Tab mới"), "") },
      ],
    },
    active: vne.id, activeUrl: vne.url, canBack: true, canForward: false, loading: false, split: null,
    settings: { sleep_minutes: 30, search: "google", adblock: true, allow_sites: [], compact: false, sidebar_width: 264, theme: "dark", extension_bar: false, memory_mode: "balanced", restore_session: true, sponsorblock: true, archive_hours: 0,
      panels: [{ name: "Zalo", url: "https://chat.zalo.me/" }, { name: "Messenger", url: "https://www.messenger.com/" }, { name: "Telegram", url: "https://web.telegram.org/a/" }] },
    maximized: false, adblock: { total: 412, site: "vnexpress.net", siteAllowed: false, page: 37 },
    stats: { tabs: 13, awake: 7 }, canReopen: true,
    prompts: [{ id: 1, origin: "meet.google.com", perms: ["camera", T("micro")] }],
    peek: null,
    downloads: [{ id: 1, name: "bao-cao-quy-4.pdf", path: "C:\\Users\\an\\Downloads\\bao-cao-quy-4.pdf", percent: 64, received: 3400000, total: 5300000, speed: 820000, state: "running" }, { id: 2, name: "Desktalk-v2.3.13.apk", path: "C:\\Users\\an\\Downloads\\Desktalk-v2.3.13.apk", percent: 100, received: 18200000, total: 18200000, speed: 0, state: "done" }],
  };
  return {
    state: st,
    handle(cmd) {
      if (cmd.cmd === "activate") { st.active = cmd.tab; const t = findTab(cmd.tab); if (t) { t.sleeping = false; st.activeUrl = t.url; } }
      if (cmd.cmd === "collapse") { const i = st.space.items.find((x) => x.id === cmd.island); if (i) i.collapsed = cmd.collapsed; }
      if (cmd.cmd === "settings") Object.assign(st.settings, cmd.patch);
      if (cmd.cmd === "import_scan") return __dw.importers([{ id: "arc", name: "Arc", path: "C:\\Users\\an\\AppData\\Local\\Packages\\TheBrowserCompany.Arc_ttt1ap7aakyb4\\LocalCache\\Local\\Arc" }, { id: "opera", name: "Opera One", path: "C:\\Users\\an\\AppData\\Roaming\\Opera Software\\Opera Stable\\Default" }, { id: "zen", name: "Zen", path: "C:\\Users\\an\\AppData\\Roaming\\zen\\Profiles\\x1y2.Default (release)" }]);
      if (cmd.cmd === "passwords_list") return __dw.passwords({ count: 3, sites: [{ host: "example.test", user: "test-a" }, { host: "example.test", user: "test-b" }, { host: "mail.test", user: "demo" }] }, null);
      if (cmd.cmd === "import") return setTimeout(() => __dw.imported({ source: "Opera One", summary: { spaces: 3, tabs: 41, islands: 6, bookmarks: 0, history: 2980 }, notes: [T("Không gian làm việc (Workspaces) của Opera: chưa đọc được, tab của mọi không gian được gom theo cửa sổ.")], report: [{ what: T("Dấu trang"), ok: true, detail: T("214 dấu trang") }, { what: T("Lịch sử"), ok: true, detail: T("2980 trang hay vào") }, { what: T("Tab đang mở"), ok: true, detail: T("41 tab, 6 đảo tab, 3 cửa sổ") }, { what: T("Tiện ích"), ok: true, detail: T("2 tiện ích (cài lại bằng một cú bấm)") }, { what: T("Mật khẩu"), ok: false, detail: T("không đọc thẳng được vì được mã hoá; nhập bằng file CSV ở mục Mật khẩu bên dưới") }, { what: T("Cookie và phiên đăng nhập"), ok: false, detail: T("được mã hoá theo máy, cần đăng nhập lại các trang") }], extensions: [{ name: "uBlock Origin Lite", store_url: "https://chromewebstore.google.com/detail/ddkjiahejlhfcafbddmgiahcphecmpfh" }, { name: "Bitwarden", store_url: "https://chromewebstore.google.com/detail/nngceckbapebfimnlniiiahkandclblb" }] }), 300);
      if (cmd.cmd === "suggest") return __dw.suggestions([{ type: "tab", tab: rs.id, title: rs.title, url: rs.url }, { type: "history", title: "Rust Programming Language", url: "https://www.rust-lang.org/" }]);
      __dw.update(st);
    },
  };
})();

if (native) send({ cmd: "ready" });
else {
  const q = new URLSearchParams(location.search);
  if (q.get("theme")) demo.state.settings.theme = q.get("theme");
  if (q.get("look")) demo.state.settings.look = q.get("look");
  if (q.get("compact")) demo.state.settings.compact = true;
  if (q.get("fav")) {
    const walk = (t) => { if (t && t.url) t.favicon = "https://www.google.com/s2/favicons?sz=64&domain=" + new URL(t.url).hostname; };
    demo.state.space.pinned.forEach(walk);
    demo.state.space.items.forEach((it) => it.kind === "tab" ? walk(it.tab) : it.tabs.forEach(walk));
  }
  if (q.get("noprompt")) demo.state.prompts = [];
  __dw.update(demo.state);
  {
    const live = [];
    demo.state.space.items.forEach((it) => (it.kind === "tab" ? [it.tab] : it.tabs).forEach((t) => { if (!t.sleeping) live.push(t); }));
    demo.state.space.pinned.forEach((t) => { if (!t.sleeping) live.push(t); });
    const mbs = [186, 96, 74, 142, 58, 61, 120, 44];
    const tabs = {};
    live.forEach((t, i) => { tabs[t.id] = { mb: mbs[i % mbs.length], shared: i === 2 }; });
    __dw.mem({ tabs, total: Object.values(tabs).reduce((a, m) => a + m.mb, 0) + 40 });
  }
  if (q.get("mempop")) setTimeout(() => $("#mem").click(), 50);
  if (q.get("thumbs")) { const list = q.get("thumbs").split(","); deskTabs().forEach((t, i) => { if (list[i % list.length]) THUMBS[t.id] = list[i % list.length]; }); }
  if (q.get("desk")) setTimeout(() => openDesk(), 60);
  if (q.get("ov")) setTimeout(() => {
    openOverview();
    const items = S.space.items, loose = items.filter((i) => i.kind === "tab");
    __dw.overview({ active: S.space.id, spaces: [
      { id: S.space.id, name: S.space.name, icon: S.space.icon, color: S.space.color, profile: "", locked: false, pinned: S.space.pinned, items, count: 9, mb: 821 },
      { id: 901, name: T("Công việc"), icon: "work", color: "blue", profile: "work", locked: false, pinned: [], items: loose.slice(0, 2), count: 2, mb: 164, elsewhere: true },
      { id: 902, name: T("Riêng tư"), icon: "private", color: "violet", profile: "private", locked: false, pinned: [], items: loose.slice(1, 2), count: 1, mb: 58 },
      { id: 903, name: T("Tài chính"), icon: "shop", color: "green", profile: "", locked: true, pinned: [], items: [], count: 4, mb: 0 },
    ] });
  }, 80);
  if (q.get("menu")) setTimeout(() => {
    const el = document.querySelector(`[data-tab="${demo.state.active}"]`);
    const r = el.getBoundingClientRect();
    el.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, clientX: r.left + 60, clientY: r.top + 20 }));
  }, 50);
  if (q.get("islandmenu")) setTimeout(() => {
    const el = document.querySelector("[data-island-head]");
    const r = el.getBoundingClientRect();
    el.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, clientX: r.left + 40, clientY: r.top + 12 }));
  }, 50);
  if (q.get("emptymenu")) setTimeout(() => {
    const el = $("#list");
    const r = el.getBoundingClientRect();
    el.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, clientX: r.left + 40, clientY: r.bottom - 160 }));
  }, 50);
  if (q.get("bar")) setTimeout(() => { openBar("go"); $("#bar-input").value = "rust"; $("#bar-input").dispatchEvent(new Event("input")); }, 50);
  if (q.get("settings")) setTimeout(() => doAct("settings"), 50);
  if (q.get("downloads")) setTimeout(() => doAct("downloads"), 50);
  if (q.get("import")) setTimeout(() => { doAct("settings"); send({ cmd: "import_scan" }); send({ cmd: "import", source: "arc" }); setTimeout(() => { $("#panel-body").scrollTop = 99999; }, 400); }, 50);
}

// Rê chuột lên tab đang ngủ khoảng 0,25 giây: Deskway cho nó dậy sẵn ở chế độ ẩn, bấm vào là có trang ngay
// thay vì đợi tải lại cả trang. Rê qua mà không mở thì 20 giây sau nó ngủ lại.
document.addEventListener("mouseover", (e) => {
  const row = e.target.closest && e.target.closest(".tab.sleeping[data-tab], .pin.sleeping[data-tab]");
  const id = row ? +row.dataset.tab : null;
  if (id === prewakeId) return;
  clearTimeout(prewakeT);
  prewakeId = id;
  if (id != null) prewakeT = setTimeout(() => send({ cmd: "prewake", tab: id }), 250);
});

// ---------------- Cửa sổ con: thanh địa chỉ trên trang, gợi ý thả xuống, bảng nổi ----------------

function popOpen(name) {
  let p = POPS[name];
  if (p && p.win && !p.win.closed) return p;
  if (!native) return null;
  // Không mở được (bị chặn) thì thôi, dùng cách cũ: tối đa 2 lần thử cho mỗi tên.
  popOpen.fails = popOpen.fails || {};
  if ((popOpen.fails[name] || 0) >= 2) return null;
  let win = null;
  try { win = window.open("", name); } catch (e) { win = null; }
  if (!win) {
    // Chromium chỉ cho mở cửa sổ con trong lúc người dùng vừa bấm. Ngoài lúc đó, nhờ Deskway chạy lại
    // việc mở như một cú bấm (__dw.popGo), rồi vẽ lại.
    if (!popGo.active) { POP_QUEUE.add(name); clearTimeout(popGo.t); popGo.t = setTimeout(() => send({ cmd: "pop_gesture" }), 0); }
    else popOpen.fails[name] = (popOpen.fails[name] || 0) + 1;
    return null;
  }
  // Chromium trao bàn phím cho cửa sổ con vừa tạo (dù đang ẩn): báo Deskway trả bàn phím về chỗ cũ.
  send({ cmd: "pop_focus_back", sidebar: !!barMode || document.hasFocus() });
  const d = win.document;
  d.open();
  d.write(`<!doctype html><html lang="vi"><head><meta charset="utf-8"><base href="${esc(location.href)}"><link rel="stylesheet" href="fonts.css"><link rel="stylesheet" href="sidebar.css"></head><body class="pop" data-pop="${name}"></body></html>`);
  d.close();
  p = POPS[name] = { name, win, doc: d, ready: false, onready: null, shown: false };
  for (const [t, f, o] of DOC_EVENTS) d.addEventListener(t, f, o);
  popSync(p);
  return p;
}
// Cùng sáng tối, cùng màu nền nhuộm theo không gian với thanh bên.
function popSync(p) {
  if (!p || !p.doc || !p.doc.documentElement) return;
  const de = p.doc.documentElement;
  if (de.dataset.theme !== document.documentElement.dataset.theme) de.dataset.theme = document.documentElement.dataset.theme || "";
  setLook(document.documentElement.dataset.look, null, p.doc);
  const bg = document.body.classList.contains("centerbar") ? "" : document.body.style.backgroundColor;
  if ((p.name === "dw-top" || p.name === "dw-div") && p.doc.body && p.doc.body.style.backgroundColor !== bg) p.doc.body.style.backgroundColor = bg;
  const color = $("#app") && $("#app").dataset.color;
  if (p.doc.body && p.doc.body.dataset.color !== color) p.doc.body.dataset.color = color || "";
}
function popShow(name, rect) {
  const p = POPS[name]; if (!p || !p.ready) return;
  const wasShown = p.shown;
  p.shown = !!rect; p.rect = rect;
  if (rect && window.DwGlass) window.DwGlass.moved();
  p.hideTok = (p.hideTok || 0) + 1;
  // Lớp nổi đang ẩn không vẽ lại, nên lần hiện sau sẽ lóe khung cuối cùng (nội dung và cỡ cũ) ở chỗ mới.
  // Vì vậy khi ẩn: xoá trắng trước, đợi khung trống vẽ xong rồi mới ẩn thật.
  try { p.doc.body.classList.toggle("pop-off", !rect); } catch (e) {}
  if (!rect && wasShown && p.win) {
    const tok = p.hideTok, kb = !!barMode || document.hasFocus();
    let done = false;
    const go = () => { if (done || p.hideTok !== tok) return; done = true; send({ cmd: "pop", name, show: false, kb }); };
    try { p.win.requestAnimationFrame(() => p.win.requestAnimationFrame(go)); } catch (e) {}
    setTimeout(go, 90);
  } else {
    send(Object.assign({ cmd: "pop", name, show: !!rect, kb: !!barMode || document.hasFocus() }, rect || {}));
  }
  // Thẻ xin quyền hiện, đổi cỡ hay tắt thì dời bảng Boost theo.
  const c = POPS["dw-card"];
  if (name === "dw-perm" && c && c.shown) popFit("dw-card", popCard(c));
}
/// Thẻ thật trong cửa sổ con. Liquid Glass đặt thêm lớp kính vào đó: không đo nhầm lớp kính, không coi nó là thẻ còn mở.
const popCard = (p) => [...p.doc.body.children].find((c) => c.id !== "lg" && !c.classList.contains("lg-slab"));
const POP_QUEUE = new Set(), POP_WAIT = [];
function popWait(f) { if (POP_WAIT.length < 20) POP_WAIT.push(f); }
function popGo() {
  popGo.active = true;
  try { for (const n of [...POP_QUEUE]) { POP_QUEUE.delete(n); popOpen(n); } } finally { popGo.active = false; }
  const w = POP_WAIT.splice(0); for (const f of w) { try { f(); } catch (e) {} }
  render();
}
window.__dw.popGo = popGo;
window.__dw.popReady = (name) => {
  const p = POPS[name]; if (!p) return;
  p.ready = true;
  const f = p.onready; p.onready = null;
  if (f) f();
};

// Thanh địa chỉ đặt trên trang (Cài đặt hoặc chuột phải vào ô địa chỉ). Ô địa chỉ, nút lùi tiến tải lại,
// biểu tượng tiện ích và nút cửa sổ dời lên một dải ngang phía trên trang; thanh bên chỉ còn tab.
function park(key, el) { if (!el || HOME[key]) return; HOME[key] = document.createComment(key); el.before(HOME[key]); }
function unpark(key, el) { if (HOME[key] && el) { HOME[key].replaceWith(el); } delete HOME[key]; }
function barTopWanted() { return !!(native && S && S.settings && S.settings.bar_top); }
function applyBarPlace() {
  const want = barTopWanted();
  if (want && !topOn) {
    const p = popOpen("dw-top");
    if (!p) return;
    if (!p.ready) { p.onready = () => render(); return; }
    const d = p.doc;
    d.body.innerHTML = `<div class="topbar" id="topbar"><div class="tb-nav"></div><div class="tb-bar"></div><div class="tb-exts"></div><div class="tb-wc"></div></div>`;
    const nav = d.querySelector(".tb-nav");
    for (const id of ["btn-back", "btn-fwd", "btn-reload"]) { const el = document.getElementById(id); park(id, el); nav.appendChild(el); }
    const wrap = document.querySelector("#app .bar-wrap");
    // Nếu vị trí đổi ngay khi ô lệnh đang mở thì giữ input ở chỗ gõ.
    if (!barMode) parkBar(wrap, d.querySelector(".tb-bar"));
    const ex = document.getElementById("exts"); park("exts", ex); d.querySelector(".tb-exts").appendChild(ex);
    if (!S.settings.sidebar_right) { const wc = document.querySelector("#top .wc"); park("wc", wc); d.querySelector(".tb-wc").appendChild(wc); }
    // Gợi ý không vừa dải 44 px: thả xuống trong một cửa sổ con riêng, ngay dưới ô địa chỉ.
    sugWatch();
    // mở sẵn, để menu chuột phải ở thanh trên hiện ngay lần đầu
    popOpen("dw-menu");
    topOn = true;
    document.body.classList.add("bar-top");
    if (barMode) topFloatOn();
    try { p.win.addEventListener("resize", () => requestAnimationFrame(topDragSync)); } catch (e) {}
    popSync(p);
    popShow("dw-top", {});
  } else if (!want && topOn) {
    if (barMode) closeBar();
    topFloatOff();
    unpark("btn-back", $("#btn-back")); unpark("btn-fwd", $("#btn-fwd")); unpark("btn-reload", $("#btn-reload"));
    unparkBar(); unpark("exts", $("#exts")); unpark("wc", $(".wc"));
    if (HOME.sug) unpark("sug", $("#suggest"));
    for (const n of ["dw-top", "dw-sug"]) { if (POPS[n]) { send({ cmd: "pop_close", name: n }); delete POPS[n]; } }
    topOn = false;
    document.body.classList.remove("bar-top");
  } else if (topOn) {
    const wcIn = !!(POPS["dw-top"] && POPS["dw-top"].doc.querySelector(".tb-wc .wc"));
    // đổi bên thanh bên: nút cửa sổ theo về góc phải
    if (!!S.settings.sidebar_right === wcIn) {
      const wc = $(".wc");
      if (wcIn) unpark("wc", wc); else { park("wc", wc); POPS["dw-top"].doc.querySelector(".tb-wc").appendChild(wc); }
    }
  }
}

// Vách giữa hai trang đang chia: một cửa sổ con mảnh nằm đúng khe giữa (Deskway đặt chỗ). Kéo để đổi tỉ lệ,
// bấm đúp để hai trang bằng nhau.
function splitDivSync() {
  const p0 = POPS["dw-div"];
  if (!native || !S.splitDiv) { if (p0 && p0.shown) popShow("dw-div", null); return; }
  const p = popOpen("dw-div");
  if (!p) return;
  if (!p.ready) { p.onready = () => render(); return; }
  if (!p.doc.querySelector(".vach")) {
    p.doc.body.innerHTML = `<div class="vach" title="${T("Kéo để đổi độ rộng, bấm đúp để hai trang bằng nhau")}"><i></i></div>`;
    const v = p.doc.querySelector(".vach");
    let on = false, raf = 0, at = null;
    const go = (done) => { raf = 0; if (at) send({ cmd: "split_ratio", x: Math.round(at[0]), y: Math.round(at[1]), done: !!done }); };
    v.addEventListener("pointerdown", (e) => { if (e.button) return; on = true; at = null; v.setPointerCapture(e.pointerId); v.classList.add("on"); });
    v.addEventListener("pointermove", (e) => { if (!on) return; at = [e.screenX, e.screenY]; if (!raf) raf = p.win.requestAnimationFrame(() => go()); });
    const end = () => { if (!on) return; on = false; v.classList.remove("on"); if (raf) p.win.cancelAnimationFrame(raf); go(true); at = null; };
    v.addEventListener("pointerup", end);
    v.addEventListener("pointercancel", end);
    v.addEventListener("dblclick", () => { at = null; send({ cmd: "split_even" }); });
  }
  p.doc.querySelector(".vach").classList.toggle("ngang", S.splitMode === 1);
  if (!p.shown) popShow("dw-div", {});
}

// Chỗ trống giữa các phần của thanh trên: kéo cửa sổ ở đó (nút và ô địa chỉ vẫn bấm được).
function topDragSync() {
  const p = POPS["dw-top"];
  if (!topOn || !p || !p.doc) return;
  const bar = p.doc.getElementById("topbar"); if (!bar) return;
  const W = Math.round(bar.getBoundingClientRect().width);
  const parts = [...bar.children].map((c) => c.getBoundingClientRect()).filter((r) => r.width > 0).map((r) => [Math.floor(r.left), Math.ceil(r.right)]).sort((a, b) => a[0] - b[0]);
  const gaps = []; let x = 0;
  for (const [l, r] of parts) { if (l - x > 4) gaps.push([x, l - x]); x = Math.max(x, r); }
  if (W - x > 4) gaps.push([x, W - x]);
  const key = JSON.stringify(gaps);
  if (key !== topDragSync.last) { topDragSync.last = key; send({ cmd: "top_drag", gaps }); }
}
function sugWatch() {
  const box = document.getElementById("suggest") || $("#suggest");
  if (!box || sugObs) return;
  sugObs = new MutationObserver(() => sugSync());
  sugObs.observe(box, { attributes: true, attributeFilter: ["hidden"], childList: true, subtree: true });
}
function sugSync() {
  if (!topOn || topFloatOn.on) return;
  const box = $("#suggest");
  if (!box) return;
  if (box.hidden || !barMode) { if (POPS["dw-sug"] && POPS["dw-sug"].shown) popShow("dw-sug", null); return; }
  const p = popOpen("dw-sug");
  if (!p) { if (POP_QUEUE.has("dw-sug")) popWait(sugSync); return; }
  if (!p.ready) { p.onready = sugSync; return; }
  if (box.ownerDocument !== p.doc) { park("sug", box); p.doc.body.appendChild(box); }
  const top = POPS["dw-top"];
  const bar = top && top.doc.querySelector(".bar");
  if (!bar) return;
  const r = bar.getBoundingClientRect();
  const h = Math.min(460, Math.ceil(box.getBoundingClientRect().height) + 2);
  popShow("dw-sug", { rel: "top", x: Math.round(r.x), y: 42, w: Math.round(r.width), h: Math.max(40, h) });
}

// Bảng Boost, thông tin trang, thẻ xin quyền: nổi ra ngoài thanh bên, rộng 340 px, cạnh ô địa chỉ.
const CARD_W = 340;
function cardPlace(h, name) {
  // Bảng Boost/thông tin trang nằm dưới thẻ xin quyền nếu thẻ đó đang hiện, không đè lên nhau.
  const perm = POPS["dw-perm"];
  const below = name === "dw-card" && perm && perm.shown && perm.rect ? perm.rect.h + 8 : 0;
  if (topOn && POPS["dw-top"]) {
    const tw = POPS["dw-top"].win.innerWidth || 900;
    return { rel: "top", x: Math.max(8, tw - CARD_W - 8), y: 48 + below, w: CARD_W, h };
  }
  const sw = window.innerWidth || 264;
  const right = S && S.settings && S.settings.sidebar_right;
  return { rel: "side", x: right ? -CARD_W - 8 : sw + 8, y: 52 + below, w: CARD_W, h };
}
// Mặt bàn che cả trang: thẻ xin quyền và bảng Boost của trang tạm ẩn, đóng mặt bàn thì hiện lại.
function popsForDesk() {
  if (POPS["dw-perm"]) popFit("dw-perm", $("#cards"));
  const c = POPS["dw-card"]; if (c && c.doc && c.doc.body) popFit("dw-card", popCard(c));
}
function popFit(name, el) {
  const p = POPS[name];
  if (!p || !p.ready) return;
  // Menu nổi đang mở (ví dụ menu tiện ích ở thanh trên): tạm ẩn thẻ xin quyền và Boost để menu không che, cắt chúng;
  // menu đóng thì hiện lại.
  const menuUp = name !== "dw-menu" && POPS["dw-menu"] && POPS["dw-menu"].shown;
  const peekCard = name === "dw-perm" && S && S.prompts && S.prompts.some(p => p.peek);
  if (deskOpen || (S && S.peek && !peekCard) || document.body.classList.contains("centerbar") || menuUp) { if (p.shown) popShow(name, null); return; }
  if (!el || !el.isConnected || el.ownerDocument !== p.doc || (el.id === "cards" && !el.childElementCount)) { if (p.shown) popShow(name, null); return; }
  if (el.id === "siteinfo") {
    const max = Math.max(80, Math.min(480, (window.innerHeight || 700) - 60)) + "px";
    if (el.style.maxHeight !== max) el.style.maxHeight = max;
  }
  const h = Math.ceil(el.getBoundingClientRect().height);
  if (h < 8) { if (p.shown) popShow(name, null); return; }
  popShow(name, cardPlace(Math.min(h, (window.innerHeight || 700) - 60), name));
}
function floatCard(el, name = el.id === "cards" ? "dw-perm" : "dw-card") {
  const p = popOpen(name);
  // chưa mở được: bảng tạm nằm trong thanh bên
  if (!p) { if (POP_QUEUE.has(name)) popWait(() => { if (el.isConnected) floatCard(el, name); }); return; }
  if (!p.ready) { p.onready = () => { if (el.isConnected) floatCard(el, name); }; return; }
  if (el.ownerDocument !== p.doc) {
    if (name === "dw-perm") park("cards", el);
    for (const c of [...p.doc.body.children]) if (c !== el) c.remove();
    p.doc.body.appendChild(el);
  }
  if (!p.obs) {
    p.obs = new MutationObserver(() => requestAnimationFrame(() => popFit(name, name === "dw-perm" ? $("#cards") : popCard(p))));
    p.obs.observe(p.doc.body, { childList: true, subtree: true, attributes: true, characterData: true });
  }
  // Cửa sổ con mới mở thì CSS có thể về sau thẻ, thẻ đo lúc đó cao hơn thật: cỡ thẻ đổi là đo lại.
  if (p.sizeEl !== el && p.win.ResizeObserver) {
    if (p.size) p.size.disconnect();
    p.sizeEl = el;
    p.size = new p.win.ResizeObserver(() => requestAnimationFrame(() => popFit(name, name === "dw-perm" ? $("#cards") : popCard(p))));
    p.size.observe(el);
  }
  popFit(name, el);
}
// Thẻ xin quyền: cả khung #cards nổi ra ngoài; chỉ hiện khi có thẻ.
const permTry = () => {
  if (permFloated || !native) return;
  const c = document.getElementById("cards");
  if (c && c.childElementCount) { permFloated = true; floatCard(c, "dw-perm"); }
};
new MutationObserver(permTry).observe(document.getElementById("cards"), { childList: true });
function menuFloat(e) {
  const p = popOpen("dw-menu");
  if (!p || !p.ready) { if (p) p.onready = () => {}; return false; }
  if (menu.ownerDocument !== p.doc) { park("menu", menu); p.doc.body.appendChild(menu); }
  p.win.onblur = closeSidebarMenu;
  menu.style.left = "0px"; menu.style.top = "0px";
  menu.style.maxHeight = menu.dataset.extMenu ? Math.max(120, Math.min(480, (window.innerHeight || 700) - 60)) + "px" : "";
  const r = menu.getBoundingClientRect();
  const doc = e.target.ownerDocument;
  const pop = Object.values(POPS).find((x) => x.doc === doc);
  const rel = pop && pop.name === "dw-top" ? "top" : "side";
  const x = e.dwRight ? Math.max(0, e.clientX - r.width) : e.clientX;
  popShow("dw-menu", { rel, x: Math.round(x), y: Math.round(e.clientY), w: Math.ceil(r.width), h: Math.ceil(r.height) });
  popsForDesk();
  return true;
}
new MutationObserver(() => { if (menu.hidden && POPS["dw-menu"] && POPS["dw-menu"].shown) { popShow("dw-menu", null); popsForDesk(); } }).observe(menu, { attributes: true, attributeFilter: ["hidden"] });

// ---------------- Quản lý mọi không gian: thu xa hơn mặt bàn ----------------
// Mỗi không gian một khung: ảnh đã lưu của các tab (không đánh thức tab nào), số tab, RAM đang giữ.
// Đổi tên, màu, biểu tượng; kéo để xếp lại; kéo tab hay cả đảo sang không gian khác; cho cả không gian ngủ;
// thêm, xoá (hỏi các tab đi đâu, hoàn tác được). Không gian riêng tư không hiện ảnh, không gian khoá chỉ hiện tên.
function ovSoon() { clearTimeout(ovT); ovT = setTimeout(() => { if (deskOpen && deskMode === "all") renderDesk(); }, 120); }
function openOverview() {
  if (!deskOpen) openDesk();
  deskMode = "all";
  send({ cmd: "overview" });
  renderDesk();
}
function ovSpace(id) { return OV && OV.spaces.find((s) => s.id === id); }
function ovTabs(sp) {
  const out = [...(sp.pinned || [])];
  for (const it of sp.items || []) { if (it.kind === "tab") out.push(it.tab); else out.push(...it.tabs); }
  return out.filter(Boolean);
}
function ovTile(t, sp) {
  const priv = sp.profile === "private";
  if (!priv && !(t.id in THUMBS) && !ovAsked.has(t.id)) { ovAsked.add(t.id); deskWant.add(t.id); send({ cmd: "thumb", tab: t.id }); }
  const pic = !priv && THUMBS[t.id] ? `<img class="shot" alt="" src="${esc(imgSrc(THUMBS[t.id]))}">` : `<span class="ph">${fav(t, 22)}</span>`;
  return `<div class="ovt ${t.sleeping ? "zz" : ""}" draggable="true" data-ov-tab="${t.id}" data-ov-from="${sp.id}" title="${esc(t.title)}\n${esc(t.url)}">
    <div class="th">${pic}${t.sleeping ? `<i class="ice">${sleepIcon()}</i>` : ""}</div><span class="tt">${esc(tabName(t))}</span></div>`;
}
function ovPanel(sp) {
  const cur = OV.active === sp.id;
  let body;
  if (sp.locked) body = `<div class="ovempty">${T("Đã khoá bằng Windows Hello. Mở không gian này để xem các tab.")}</div>`;
  else {
    const loose = [...(sp.pinned || []), ...(sp.items || []).filter((i) => i.kind === "tab").map((i) => i.tab)].filter(Boolean);
    const isl = (sp.items || []).filter((i) => i.kind === "island" && !i.parent);
    const shown = loose.slice(0, 8);
    body = `<div class="ovtiles">${shown.map((t) => ovTile(t, sp)).join("")}${loose.length > shown.length ? `<div class="ovmore">+${loose.length - shown.length}</div>` : ""}</div>
      ${isl.map((i) => `<div class="ovisl" draggable="true" data-ov-island="${i.id}" data-ov-from="${sp.id}" data-color="${esc(i.color)}">
        <div class="ovil"><i></i>${esc(i.name)}<em>${i.tabs.length}</em></div>
        <div class="ovtiles">${i.tabs.slice(0, 4).map((t) => ovTile(t, sp)).join("")}${i.tabs.length > 4 ? `<div class="ovmore">+${i.tabs.length - 4}</div>` : ""}</div></div>`).join("")}
      ${!loose.length && !isl.length ? `<div class="ovempty">${T("Chưa có tab. Kéo tab vào đây.")}</div>` : ""}`;
  }
  return `<section class="ovp ${cur ? "cur" : ""}" data-ov-space="${sp.id}" data-color="${esc(sp.color)}" tabindex="0">
    <header draggable="true" data-ov-head="${sp.id}">
      <span class="ovi">${spaceIcon(sp)}</span>
      <span class="ovn" data-ov-name="${sp.id}" title="${T("Bấm đúp để đổi tên")}">${esc(sp.name)}</span>
      ${sp.profile === "private" ? `<em class="ovtag">${T("riêng tư")}</em>` : sp.profile ? `<em class="ovtag">${T("đăng nhập riêng")}</em>` : ""}
      ${sp.elsewhere ? `<em class="ovtag">${T("cửa sổ khác")}</em>` : ""}
      <span class="ovm num">${T("{n} tab", { n: sp.count })}${sp.mb ? ` · ${sp.mb} MB` : ""}</span>
      <button class="ico small" data-space="${sp.id}" data-ov-menu="${sp.id}" title="${T("Đổi màu, biểu tượng, cho ngủ, xoá")}">${ICON.chev}</button>
    </header>
    <div class="ovbody">${body}</div>
  </section>`;
}
function renderOverview(el) {
  if (!OV) { el.innerHTML = `<div class="dtop"><span class="dn">${T("Mọi không gian")}</span></div>`; return; }
  const total = OV.spaces.reduce((a, s) => a + (s.count || 0), 0);
  const mb = OV.spaces.reduce((a, s) => a + (s.mb || 0), 0);
  const scroll = el.querySelector(".dscroll") ? el.querySelector(".dscroll").scrollTop : 0;
  const focused = document.activeElement && document.activeElement.dataset && document.activeElement.dataset.ovSpace;
  const del = ovDel && ovSpace(ovDel);
  // Esc ở đây về mặt bàn trước (xem phím trong ovKey), nên nhãn Esc nằm ở nút Mặt bàn, không ở nút Về trang.
  el.innerHTML = `<div class="dtop"><button class="dbtn" data-ov-back="1" title="${T("Về mặt bàn của không gian đang mở (Esc)")}"><span class="kbd">Esc</span>${T("‹ Mặt bàn")}</button>
      <span class="dn">${T("Mọi không gian")}</span><span class="dm">${T("{spaces} không gian · {tabs} tab", { spaces: OV.spaces.length, tabs: total })}</span><span class="dsp"></span>
      ${tempsOn() && mb ? `<span class="dm">${T("RAM của tab")} <b class="num">${mb} MB</b></span>` : ""}
      <button class="dbtn" data-ov-add="1">${ICON.plus + T("Không gian mới")}</button>
      <button class="dclose" data-act="desk" title="${T("Về trang")}">${T("Về trang")}</button></div>
    <div class="dscroll"><div class="ovgrid">${OV.spaces.map(ovPanel).join("")}</div></div>
    ${del ? `<div class="ovdlg" role="dialog"><div class="t">${T("Xoá không gian “{name}”?", { name: esc(del.name) })}</div>
      <div class="d">${del.count ? T("Không gian có {count} tab. Dời các tab sang không gian khác (gom thành một đảo), hay đóng hết?", { count: del.count }) : T("Không gian trống.")}</div>
      <div class="row">${del.count ? `<select data-ov-into>${OV.spaces.filter((s) => s.id !== del.id).map((s) => `<option value="${s.id}">${esc(s.name)}</option>`).join("")}</select>
        <button class="btn primary" data-ov-delmove="1">${T("Dời tab rồi xoá")}</button><button class="btn danger" data-ov-delclose="1">${T("Đóng hết tab")}</button>` : `<button class="btn danger" data-ov-delclose="1">${T("Xoá")}</button>`}
        <button class="btn" data-ov-delcancel="1">${T("Huỷ")}</button></div></div>` : ""}
    ${ovUndo ? `<div class="ovundo">${T("Đã xoá “{name}”.", { name: esc(ovUndo) })}<button class="btn" data-ov-undo="1">${T("Hoàn tác")}</button></div>` : ""}`;
  el.querySelector(".dscroll").scrollTop = scroll;
  if (focused) { const f = el.querySelector(`.ovp[data-ov-space="${focused}"]`); if (f) f.focus(); }
}
function ovAskDelete(id) { ovDel = id; ovUndo = null; if (!OV) send({ cmd: "overview" }); ovSoon(); }
function ovDoDelete(into) {
  const sp = ovSpace(ovDel); if (!sp) return;
  send({ cmd: "space_delete", space: sp.id, into: into || 0 });
  ovUndo = sp.name; ovDel = null;
  clearTimeout(ovDoDelete.t); ovDoDelete.t = setTimeout(() => { ovUndo = null; ovSoon(); }, 12000);
}
function ovRename(id) {
  const n = document.querySelector(`[data-ov-name="${id}"]`); const sp = ovSpace(id);
  if (!n || !sp) return;
  n.innerHTML = `<input class="ovren" value="${esc(sp.name)}" maxlength="40">`;
  const i = n.querySelector("input"); i.focus(); i.select();
  const done = (save) => { if (save && i.value.trim() && i.value.trim() !== sp.name) send({ cmd: "space_edit", space: id, name: i.value.trim(), icon: sp.icon, color: sp.color }); ovSoon(); };
  i.addEventListener("keydown", (e) => { e.stopPropagation(); if (e.key === "Enter") done(true); if (e.key === "Escape") done(false); });
  i.addEventListener("blur", () => done(true));
}
function ovSwitch(id) { if (OV && OV.active !== id) send({ cmd: "space_switch", space: id }); deskMode = "space"; setTimeout(renderDesk, 150); }
// Bàn phím: mũi tên chọn khung, Enter mở, F2 đổi tên, Delete xoá, Esc về mặt bàn.
function ovKey(e) {
  if (e.target.classList && e.target.classList.contains("ovren")) return false;
  const all = [...document.querySelectorAll(".ovp")];
  const cur = document.activeElement && document.activeElement.closest ? document.activeElement.closest(".ovp") : null;
  const i = cur ? all.indexOf(cur) : -1;
  const per = Math.max(1, Math.round(((document.querySelector(".ovgrid") || {}).clientWidth || 600) / ((all[0] || {}).offsetWidth || 300)));
  const go = (j) => { if (all[j]) { all[j].focus(); e.preventDefault(); } return true; };
  switch (e.key) {
    case "Escape": e.preventDefault(); if (ovDel) { ovDel = null; ovSoon(); } else { deskMode = "space"; renderDesk(); } return true;
    case "ArrowRight": return go(i < 0 ? 0 : Math.min(all.length - 1, i + 1));
    case "ArrowLeft": return go(i < 0 ? 0 : Math.max(0, i - 1));
    case "ArrowDown": return go(i < 0 ? 0 : Math.min(all.length - 1, i + per));
    case "ArrowUp": return go(i < 0 ? 0 : Math.max(0, i - per));
    case "Enter": if (cur) { e.preventDefault(); ovSwitch(+cur.dataset.ovSpace); return true; } return false;
    case "F2": if (cur) { e.preventDefault(); ovRename(+cur.dataset.ovSpace); return true; } return false;
    case "Delete": if (cur && OV.spaces.length > 1) { e.preventDefault(); ovAskDelete(+cur.dataset.ovSpace); return true; } return false;
  }
  return false;
}
document.addEventListener("click", (e) => {
  if (!deskOpen) return;
  if (e.target.closest("[data-ov-open]")) { e.stopPropagation(); return openOverview(); }
  if (deskMode !== "all") return;
  const t = (sel) => e.target.closest(sel);
  if (t("[data-ov-back]")) { e.stopPropagation(); deskMode = "space"; return renderDesk(); }
  if (t("[data-ov-add]")) { e.stopPropagation(); const n = OV ? OV.spaces.length + 1 : 2; return send({ cmd: "space_add", name: T("Không gian {n}", { n: n }), icon: ICONS[n % ICONS.length], color: COLORS[n % COLORS.length] }); }
  if (t("[data-ov-undo]")) { e.stopPropagation(); ovUndo = null; send({ cmd: "space_restore" }); return; }
  if (t("[data-ov-delcancel]")) { e.stopPropagation(); ovDel = null; return ovSoon(); }
  if (t("[data-ov-delclose]")) { e.stopPropagation(); return ovDoDelete(0); }
  if (t("[data-ov-delmove]")) { e.stopPropagation(); const s = document.querySelector("[data-ov-into]"); return ovDoDelete(s ? +s.value : 0); }
  if (t("[data-ov-into], .ovdlg, .ovren")) { e.stopPropagation(); return; }
  const m = t("[data-ov-menu]");
  if (m) {
    e.stopPropagation();
    const r = m.getBoundingClientRect();
    m.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left, clientY: r.bottom + 2 }));
    return;
  }
  const tile = t("[data-ov-tab]");
  if (tile) {
    e.stopPropagation();
    const id = +tile.dataset.ovTab, sp = +tile.dataset.ovFrom;
    if (OV && OV.active !== sp) send({ cmd: "space_switch", space: sp });
    deskMode = "space";
    return setTimeout(() => closeDesk(id), 60);
  }
  const head = t("[data-ov-head]");
  if (head && !t("button")) { e.stopPropagation(); return ovSwitch(+head.dataset.ovHead); }
}, true);
document.addEventListener("dblclick", (e) => {
  const n = deskOpen && deskMode === "all" && e.target.closest("[data-ov-name]");
  if (n) { e.preventDefault(); e.stopPropagation(); ovRename(+n.dataset.ovName); }
}, true);
document.addEventListener("dragstart", (e) => {
  if (!deskOpen || deskMode !== "all") return;
  const tab = e.target.closest("[data-ov-tab]"), isl = e.target.closest("[data-ov-island]"), head = e.target.closest("[data-ov-head]");
  if (tab) ovDrag = { kind: "tab", id: +tab.dataset.ovTab, from: +tab.dataset.ovFrom };
  else if (isl) ovDrag = { kind: "island", id: +isl.dataset.ovIsland, from: +isl.dataset.ovFrom };
  else if (head) ovDrag = { kind: "space", id: +head.dataset.ovHead };
  else return;
  e.stopPropagation();
  e.dataTransfer.effectAllowed = "move";
  e.dataTransfer.setData("text/plain", "deskway");
}, true);
document.addEventListener("dragover", (e) => {
  if (!ovDrag) return;
  const p = e.target.closest(".ovp");
  document.querySelectorAll(".ovp.drop").forEach((x) => x !== p && x.classList.remove("drop"));
  if (p) { e.preventDefault(); p.classList.add("drop"); }
}, true);
document.addEventListener("drop", (e) => {
  if (!ovDrag) return;
  const p = e.target.closest(".ovp");
  document.querySelectorAll(".ovp.drop").forEach((x) => x.classList.remove("drop"));
  const d = ovDrag; ovDrag = null;
  if (!p) return;
  e.preventDefault(); e.stopPropagation();
  const to = +p.dataset.ovSpace, dst = ovSpace(to), src = ovSpace(d.from);
  if (d.kind === "space") {
    const idx = OV.spaces.findIndex((s) => s.id === to);
    if (d.id !== to && idx >= 0) send({ cmd: "space_move", space: d.id, index: idx });
    return;
  }
  if (d.from === to || !dst) return;
  if (d.kind === "tab") send({ cmd: "move", tab: d.id, space: to, target: { to: "list", index: 100000 } });
  else send({ cmd: "island_move", island: d.id, space: to });
  setTimeout(() => send({ cmd: "overview" }), 200);
  // Không gian có đăng nhập riêng: nói rõ tab sẽ mở lại với tài khoản của không gian đó.
  if (src && (src.profile || "") !== (dst.profile || "")) toast(dst.profile === "private" ? T("Tab sẽ mở lại trong “{space}” (riêng tư, không giữ đăng nhập)", { space: dst.name }) : T("Tab sẽ mở lại với đăng nhập của “{space}”", { space: dst.name }));
}, true);
document.addEventListener("dragend", () => { ovDrag = null; document.querySelectorAll(".ovp.drop").forEach((x) => x.classList.remove("drop")); }, true);

// Bấm biểu tượng Deskway ở góc trên: mở menu chính (có Thoát Deskway).
{
  const bm = document.querySelector(".brand-mark");
  if (bm) {
    bm.style.cursor = "pointer";
    bm.addEventListener("click", (e) => {
      e.stopPropagation();
      const r = bm.getBoundingClientRect();
      const ev = new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: e.detail ? e.clientX : r.left, clientY: e.detail ? e.clientY : r.bottom });
      ev.dwKeyboard = e.detail === 0;
      bm.dispatchEvent(ev);
    });
  }
}
