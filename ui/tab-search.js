// Tìm tab trong thanh bên. Chỉ giữ danh sách tên/địa chỉ khi ô tìm đang mở.
"use strict";
(() => {
  let view = null, serial = 0;
  const normalize = (s) => String(s || "").toLowerCase().normalize("NFD")
    .replace(/\p{M}/gu, "").replace(/\u0111/g, "d");

  function el(tag, cls, text) {
    const node = document.createElement(tag);
    if (cls) node.className = cls;
    if (text != null) node.textContent = text;
    return node;
  }

  function close(restore = true, tab = null) {
    if (!view) return;
    const old = view;
    view = null;
    old.root.remove();
    old.app.inert = old.wasInert;
    document.body.classList.remove("tab-search-open");
    if (old.expanded) send({ cmd: "peek", on: false });
    if (restore && native) send({ cmd: "tab_search_pick", tab });
    else if (restore && tab != null) send({ cmd: "activate", tab });
  }

  function pick() {
    const t = view?.matches[view.selected];
    if (t) close(true, t.id);
  }

  // Mọi dòng đều giữ một id tab, không dùng địa chỉ để mở trang mới.
  function select(index) {
    if (!view || !view.matches.length) return;
    const v = view;
    v.selected = Math.max(0, Math.min(index, v.matches.length - 1));
    const old = v.list.querySelector('[aria-selected="true"]');
    if (old) old.setAttribute("aria-selected", "false");
    const row = v.list.children[v.selected];
    row.setAttribute("aria-selected", "true");
    v.input.setAttribute("aria-activedescendant", row.id);
    row.scrollIntoView({ block: "nearest" });
  }

  function filter() {
    if (!view) return;
    const v = view;
    const words = normalize(v.input.value).trim().split(/\s+/).filter(Boolean);
    v.matches = v.tabs.filter((t) => words.every((word) => t.search.includes(word)));
    v.list.replaceChildren();
    v.selected = -1;
    v.input.removeAttribute("aria-activedescendant");
    const frag = document.createDocumentFragment();
    v.matches.forEach((t, i) => {
      const row = el("div", "ts-row");
      row.id = "ts-option-" + i;
      row.setAttribute("role", "option");
      row.setAttribute("aria-selected", "false");
      row.dataset.searchIndex = i;
      const label = el("span", "ts-name", t.name);
      label.title = t.name;
      const url = el("span", "ts-url", t.displayUrl);
      url.title = t.displayUrl;
      const meta = el("span", "ts-meta", t.space == null ? T("Tab dùng chung") : t.space);
      if (t.sleeping) {
        const sleep = el("span", "ts-sleep", T("Đang ngủ"));
        meta.append(" · ", sleep);
      }
      row.append(label, url, meta);
      frag.append(row);
    });
    v.list.append(frag);
    v.status.textContent = v.loading ? T("Đang lấy danh sách tab…") :
      v.matches.length ? T("{n} tab phù hợp", { n: v.matches.length }) : T("Không tìm thấy tab phù hợp");
    v.list.scrollTop = 0;
    select(0);
  }

  function receive(request, data) {
    if (!view || view.request !== request) return;
    view.loading = false;
    view.locked.hidden = !data.locked;
    view.tabs = data.tabs.map((t) => ({
      ...t,
      name: tabName(t),
      displayUrl: isBlank(t) ? "" : t.url,
      search: normalize([t.label, t.title, tabName(t), t.url].join(" ")),
    })).sort((a, b) => (b.lastActive || 0) - (a.lastActive || 0));
    filter();
  }

  function open() {
    if (!S) return;
    if (view) { view.input.focus(); view.input.select(); return; }
    closeBar();
    if (deskOpen) closeDesk();
    closeMemPop();
    $("#menu").hidden = true;
    clearTimeout(leaveT);
    clearTimeout(flashT);
    flashT = 0;
    hover = false;

    const root = el("section", "tab-search");
    root.setAttribute("role", "dialog");
    root.setAttribute("aria-modal", "true");
    root.setAttribute("aria-label", T("Tìm tab đang mở"));
    const head = el("div", "ts-head");
    const title = el("strong", "", T("Tìm tab đang mở"));
    const cancel = el("button", "ts-close", "×");
    cancel.type = "button";
    cancel.setAttribute("aria-label", T("Đóng"));
    head.append(title, cancel);
    const input = el("input", "ts-input");
    input.type = "search";
    input.placeholder = T("Tên hoặc địa chỉ tab");
    input.setAttribute("aria-label", T("Tên hoặc địa chỉ tab"));
    input.setAttribute("role", "combobox");
    input.setAttribute("aria-autocomplete", "list");
    input.setAttribute("aria-expanded", "true");
    input.setAttribute("aria-controls", "ts-results");
    const status = el("div", "ts-status");
    status.setAttribute("role", "status");
    const list = el("div", "ts-list");
    list.id = "ts-results";
    list.setAttribute("role", "listbox");
    list.setAttribute("aria-label", T("Tìm tab đang mở"));
    const locked = el("div", "ts-status", T("Không gian khoá không hiện kết quả"));
    locked.hidden = true;
    const hint = el("div", "ts-hint", T("↑ ↓ chọn · Enter mở · Esc đóng"));
    root.append(head, input, status, list, locked, hint);

    const app = document.getElementById("app");
    view = { root, input, list, status, locked, app, wasInert: app.inert, tabs: [], matches: [], selected: -1,
      expanded: folded(), loading: true, request: ++serial };
    document.body.classList.add("tab-search-open");
    document.body.append(root);
    app.inert = true;
    if (view.expanded) send({ cmd: "peek", on: true, center: false });
    input.focus();
    filter();

    cancel.addEventListener("click", () => close());
    input.addEventListener("input", filter);
    list.addEventListener("mousedown", (e) => e.preventDefault());
    list.addEventListener("click", (e) => {
      const row = e.target.closest("[data-search-index]");
      if (!row) return;
      select(+row.dataset.searchIndex);
      pick();
    });
    root.addEventListener("keydown", (e) => {
      if (e.isComposing || e.keyCode === 229) return;
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); }
      else if (e.key === "Tab") {
        e.preventDefault(); e.stopPropagation();
        (e.target === input ? cancel : input).focus();
      }
      else if (e.target === input && ["ArrowDown", "ArrowUp", "Enter"].includes(e.key)) {
        e.preventDefault(); e.stopPropagation();
        if (e.key === "Enter") pick();
        else select(view.selected + (e.key === "ArrowDown" ? 1 : -1));
      }
    });

    if (native) send({ cmd: "tab_search", request: view.request });
    else {
      // Bản xem thử HTML không có phiên Rust, dùng các tab mẫu hiện có.
      const tabs = [...S.space.pinned, ...deskTabs()].map((t) => ({ ...t, space: t.shared ? null : S.space.name }));
      receive(view.request, { tabs, locked: false });
    }
  }

  __dw.openTabSearch = open;
  __dw.closeTabSearch = close;
  __dw.tabSearchResults = receive;
  // Bản xem thử HTML không có bộ đăng ký phím của CEF.
  if (!native) document.addEventListener("keydown", (e) => {
    if (e.ctrlKey && e.shiftKey && !e.altKey && e.key.toLowerCase() === "f") {
      e.preventDefault();
      open();
    }
  });
})();
