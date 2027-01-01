// Trang quản lý riêng, chỉ giữ metadata trong danh sách. Bí mật chỉ nằm trong ô đang mở.
"use strict";
const PasswordManager = (() => {
  const root = document.getElementById("pw-manager");
  const $p = (s) => root.querySelector(s);
  const escape = (s) => String(s ?? "").replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
  const icon = (path) => '<svg viewBox="0 0 24 24" aria-hidden="true">' + path + '</svg>';
  const arrow = icon('<path d="m9 18 6-6-6-6"/>');
  const back = icon('<path d="m15 18-6-6 6-6M9 12h11"/>');
  const mask = "••••••••••••";
  let sites = [], open = false, mode = "list", host = "", account = "", search = "", pending = null;
  let notice = "", noticeBad = false;
  const label = user => user || T("Không có tên đăng nhập");
  const siteIcon = name => '<span class="pw-icon" aria-hidden="true">' + escape(Array.from(name)[0]?.toUpperCase() || "•") + '</span>';
  const fold = s => s.toLocaleLowerCase().normalize("NFD").replace(/\p{M}/gu, "").replace(/\u0111/g, "d");
  const makeRequest = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), b => b.toString(16).padStart(2, "0")).join("");
  function update(sum) {
    // Không chép thêm trường bất kỳ từ IPC, nhất là password.
    sites = (Array.isArray(sum?.sites) ? sum.sites : []).map(x => ({host: String(x.host ?? ""), user: String(x.user ?? "")}));
    if (open && mode === "list") listItems();
    else if (open && mode === "site") draw();
  }
  function clearSecret() {
    const out = $p("[data-pw-secret]");
    if (out) {
      out.textContent = mask;
      out.dataset.revealed = "false";
      const btn = $p('[data-pwm="reveal"]');
      if (btn) { btn.textContent = T("Xem mật khẩu"); btn.setAttribute("aria-pressed", "false"); }
    }
    const input = $p('input[type="password"]');
    if (input) input.value = "";
  }
  function cancelPending() {
    if (!pending) return;
    const id = pending.id;
    const wasImport = pending.op === "import";
    pending = null;
    window.__dwPasswordRequest = "";
    if (wasImport && typeof window.__dw?.passwords === "function") window.__dw.passwords({count:sites.length, sites}, {ok:false,text:T("Đã huỷ yêu cầu nhập mật khẩu.")});
    if (window.deskway) window.deskway.send(JSON.stringify({cmd: "password_manager", request: id, action: {op:"cancel"}}));
  }
  function setNotice(text = "", bad = false) {
    notice = text; noticeBad = bad;
    const el = $p(".pw-notice");
    if (el) { el.textContent = notice; el.classList.toggle("bad", noticeBad); }
  }
  function busy() {
    const locked = !!pending;
    for (const el of root.querySelectorAll('[data-pwm="save"], [data-pwm="reveal"], [data-pwm="copy"], [data-pwm="edit"], [data-pwm="remove"], [data-pwm="delete-confirm"], [data-pwm="add"]')) {
      el.disabled = locked;
    }
    const progress = $p(".pw-progress");
    if (progress) progress.hidden = !locked;
  }
  function request(action) {
    if (pending) return;
    const id = makeRequest();
    pending = {id, op:action.op, hash:location.hash};
    window.__dwPasswordRequest = id;
    busy();
    if (window.deskway) {
      try { window.deskway.send(JSON.stringify({cmd: "password_manager", request:id, action})); }
      catch (_) { receive(id, {ok:false, text:T("Không gửi được yêu cầu. Hãy thử lại.")}); }
    } else if (action.op === "list") {
      receive(id, {ok:true, summary:{count:sites.length, sites}});
    } else {
      // Xem thử trong trình duyệt thường không giả lập một lần Hello thành công.
      receive(id, {ok:false, text:T("Mở Deskway trên Windows để quản lý mật khẩu.")});
    }
  }
  function verified(id) {
    if (!pending || pending.id !== id || pending.hash !== location.hash || document.hidden ||
        !["reveal", "copy", "edit", "import"].includes(pending.op) ||
        (!open && pending.op !== "import") || !window.deskway) return;
    window.deskway.send(JSON.stringify({cmd:"password_manager",request:id,action:{op:"finish"}}));
  }
  function receive(id, result) {
    // Lượt đã huỷ hoặc kết quả từ tài liệu cũ không được đưa bí mật lên giao diện.
    const current = pending;
    try {
      if (!current || current.id !== id || current.hash !== location.hash || document.hidden) return;
      pending = null;
      window.__dwPasswordRequest = "";
      if (result.summary) {
        update(result.summary);
        if (typeof window.__dw?.passwords === "function") window.__dw.passwords(result.summary, current.op === "import" ? {ok:result.ok,text:result.text,imported:result.imported} : null);
      } else if (current.op === "import") {
        if (typeof window.__dw?.passwords === "function") window.__dw.passwords({count:sites.length, sites}, {ok:result.ok,text:result.text,imported:result.imported});
      }
      if (current.op === "import") return;
      if (!open) return;
      if (!result.ok) {
        setNotice(result.text || T("Không thực hiện được yêu cầu."), true);
      } else if (current.op === "reveal" && mode === "detail" && typeof result.password === "string") {
        const out = $p("[data-pw-secret]");
        if (out) {
          out.textContent = result.password;
          out.dataset.revealed = "true";
          const btn = $p('[data-pwm="reveal"]');
          if (btn) { btn.textContent = T("Ẩn mật khẩu"); btn.setAttribute("aria-pressed", "true"); }
        }
        setNotice();
      } else if (current.op === "add") {
        go("list", result.text);
      } else if (current.op === "remove") {
        go(sites.some(x => x.host === host) ? "site" : "list", result.text);
      } else if (current.op === "edit") {
        go("detail", result.text);
      } else if (result.text) setNotice(result.text);
    } finally {
      // Không giữ result.password trong state, cache, thuộc tính HTML hoặc storage.
      if (result && typeof result.password === "string") delete result.password;
      busy();
    }
  }
  function go(next, message = "") {
    clearSecret(); cancelPending();
    mode = next;
    setNotice(message);
    draw();
    $p(next === "list" ? "#pw-search" : ".pw-heading")?.focus({preventScroll:true});
  }
  function grouped() {
    const groups = new Map();
    for (const x of sites) {
      if (!groups.has(x.host)) groups.set(x.host, []);
      groups.get(x.host).push(x);
    }
    const q = fold(search.trim());
    return [...groups.entries()].filter(([name, list]) => !q || fold(name).includes(q) || list.some(x => fold(x.user).includes(q)))
      .sort(([a],[b]) => a.localeCompare(b));
  }
  function listItems() {
    const groups = grouped();
    const box = $p(".pw-list");
    if (!box) return;
    box.innerHTML = groups.map(([name, list], i) => '<button type="button" class="pw-item" data-pw-site="' + i + '">' +
      siteIcon(name) + '<span class="pw-item-text"><b>' + escape(name) + '</b><small>' +
      escape(list.length === 1 ? T("1 tài khoản") : T("{n} tài khoản", {n:list.length})) + '</small></span>' + arrow + '</button>').join("") ||
      '<div class="pw-empty">' + escape(search ? T("Không tìm thấy tài khoản nào.") : T("Chưa có mật khẩu đã lưu. Bấm Thêm để lưu tài khoản đầu tiên.")) + '</div>';
  }
  function form(mode) {
    const add = mode === "add";
    return '<form id="pw-form" class="pw-card pw-form" autocomplete="off">' +
      (add ? '<label>' + escape(T("Địa chỉ trang web")) + '<input class="input" id="pw-website" placeholder="example.test" maxlength="8192" required></label>' +
        '<label>' + escape(T("Tên đăng nhập")) + '<input class="input" id="pw-user" maxlength="8192" autocomplete="off"></label>' :
        '<p class="pw-help">' + escape(T("Windows Hello sẽ hỏi xác nhận trước khi lưu thay đổi.")) + '</p>') +
      '<label>' + escape(add ? T("Mật khẩu") : T("Mật khẩu mới")) + '<input class="input" id="pw-entry" type="password" autocomplete="new-password" required maxlength="65536"></label>' +
      '<div class="pw-actions"><button type="button" class="btn" data-pwm="cancel">' + T("Huỷ") + '</button>' +
      '<button class="btn primary" type="submit" data-pwm="save">' + T("Lưu") + '</button></div></form>';
  }
  function draw() {
    if (!open) return;
    const heading = mode === "list" ? T("Trình quản lý mật khẩu") : mode === "add" ? T("Thêm mật khẩu") :
      mode === "edit" ? T("Sửa mật khẩu") : host;
    const lead = mode === "list" ? T("Tìm và quản lý tài khoản đã lưu. Mật khẩu được mã hoá trong kho của Deskway.") :
      mode === "site" ? T("Chọn tài khoản để xem chi tiết.") : "";
    let content = "";
    if (mode === "list") {
      content = '<div class="pw-tools"><label class="search pw-search">' + icon('<circle cx="11" cy="11" r="7"/><path d="m20 20-4-4"/>') +
        '<input id="pw-search" type="search" autocomplete="off" aria-label="' + escape(T("Tìm mật khẩu")) + '" placeholder="' + escape(T("Tìm theo trang hoặc tên đăng nhập")) + '" value="' + escape(search) + '"></label>' +
        '<button type="button" class="btn primary" data-pwm="add">' + icon('<path d="M12 5v14M5 12h14"/>') + T("Thêm") + '</button></div><div class="pw-card pw-list"></div>';
    } else if (mode === "site") {
      const list = sites.filter(x => x.host === host);
      content = '<div class="pw-card pw-list">' + list.map((x, i) => '<button class="pw-item" data-pw-account="' + i + '">' +
        icon('<circle cx="12" cy="8" r="3"/><path d="M5 20v-2a7 7 0 0 1 14 0v2"/>') + '<span class="pw-item-text"><b>' +
        escape(label(x.user)) + '</b></span>' + arrow + '</button>').join("") +
        (list.length ? "" : '<div class="pw-empty">' + T("Không tìm thấy tài khoản nào.") + '</div>') + '</div>';
    } else if (mode === "detail" || mode === "delete") {
      content = '<div class="pw-card pw-detail"><div class="pw-field"><span>' + T("Địa chỉ trang web") + '</span><b>' + escape(host) +
        '</b></div><div class="pw-field"><span>' + T("Tên đăng nhập") + '</span><b>' + escape(label(account)) + '</b></div>' +
        '<div class="pw-field"><span>' + T("Mật khẩu") + '</span><output class="pw-secret" data-pw-secret data-revealed="false">' + mask +
        '</output><div class="pw-actions"><button class="btn" data-pwm="reveal" aria-pressed="false">' + T("Xem mật khẩu") +
        '</button><button class="btn" data-pwm="copy">' + T("Chép mật khẩu") + '</button></div></div></div>' +
        '<p class="pw-help">' + T("Xem, chép hoặc sửa mật khẩu luôn cần xác nhận Windows Hello.") + '</p>' +
        '<div class="pw-actions"><button class="btn" data-pwm="edit">' + T("Sửa mật khẩu") +
        '</button><button class="btn danger" data-pwm="remove">' + T("Xoá mật khẩu") + '</button></div>';
      if (mode === "delete") content = '<div class="pw-card pw-confirm" role="alertdialog" aria-labelledby="pw-delete-title"><h3 id="pw-delete-title">' +
        T("Xoá mật khẩu này?") + '</h3><p>' + escape(T("Tài khoản {user} trên {host} sẽ bị xoá khỏi kho.", {user:label(account),host})) +
        '</p><div class="pw-actions"><button class="btn" data-pwm="cancel">' + T("Huỷ") +
        '</button><button class="btn danger" data-pwm="delete-confirm">' + T("Xoá") + '</button></div></div>';
    } else content = form(mode);
    root.innerHTML = '<div class="pw-shell"><header class="pw-header"><button class="btn quiet" data-pwm="back">' + back +
      (mode === "list" ? T("Về cài đặt mật khẩu") : T("Quay lại")) + '</button></header><div class="pw-title">' +
      (mode === "list" ? '<span class="pw-logo" aria-hidden="true">' + icon('<circle cx="8" cy="9" r="4"/><path d="m11 12 8 8 3-3-3-3-2 2-2-2"/>') + '</span>' : mode === "site" || mode === "detail" || mode === "delete" ? siteIcon(host) : "") +
      '<div><h1 class="pw-heading" tabindex="-1">' + escape(heading) + '</h1>' + (lead ? '<p>' + escape(lead) + '</p>' : '') +
      '</div></div>' + content + '<div class="pw-progress" hidden><p role="status">' + T("Đang xử lý yêu cầu. Có thể cần xác nhận Windows Hello.") +
      '</p><button class="btn quiet" data-pwm="stop">' + T("Huỷ yêu cầu") + '</button></div><p class="pw-notice" role="status"></p></div>';
    if (mode === "list") listItems();
    setNotice(notice, noticeBad);
    busy();
  }
  function show() {
    if (open) return;
    cancelPending();
    open = true; root.hidden = false; document.body.classList.add("pw-open");
    mode = "list"; host = account = search = ""; setNotice(); draw();
    request({op:"list"});
    $p("#pw-search")?.focus({preventScroll:true});
  }
  function hide() {
    clearSecret(); cancelPending();
    open = false; root.hidden = true; document.body.classList.remove("pw-open");
    root.replaceChildren(); mode = "list"; host = account = search = ""; setNotice();
  }
  function route() {
    if (location.hash === "#password-manager") show();
    else if (open) { hide(); document.getElementById("passwords")?.scrollIntoView(); }
    else if (pending?.hash !== location.hash) cancelPending();
  }
  window.addEventListener("hashchange", route);
  window.addEventListener("pagehide", hide);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) return;
    clearSecret(); cancelPending(); busy();
  });
  // Khi Hello mở sẽ blur cửa sổ: ẩn bí mật đã hiện, nhưng không huỷ chính lượt xác nhận.
  window.addEventListener("blur", () => {
    const out = $p("[data-pw-secret]");
    if (out?.dataset.revealed === "true") clearSecret();
  });
  root.addEventListener("input", e => {
    if (e.target.id === "pw-search") { search = e.target.value; listItems(); }
  });
  root.addEventListener("submit", e => {
    if (e.target.id !== "pw-form") return;
    e.preventDefault();
    if (pending) return;
    const field = $p("#pw-entry");
    if (!field || !field.value) return;
    const action = mode === "add" ? {op:"add", website:$p("#pw-website").value, user:$p("#pw-user").value, password:field.value} :
      {op:"edit", host, user:account, password:field.value};
    field.value = "";
    setNotice();
    request(action);
    action.password = ""; // Không giữ bản nháp sau khi gửi.
  });
  root.addEventListener("click", e => {
    const site = e.target.closest("[data-pw-site]");
    if (site) { const item = grouped()[+site.dataset.pwSite]; if (item) { host = item[0]; go("site"); } return; }
    const user = e.target.closest("[data-pw-account]");
    if (user) { const x = sites.filter(x => x.host === host)[+user.dataset.pwAccount]; if (x) { account = x.user; go("detail"); } return; }
    const btn = e.target.closest("[data-pwm]");
    if (!btn || btn.disabled) return;
    switch (btn.dataset.pwm) {
      case "back":
        if (mode === "list") location.hash = "passwords";
        else if (mode === "site" || mode === "add") go("list");
        else if (mode === "detail") go("site");
        else go("detail");
        break;
      case "cancel": go(mode === "add" ? "list" : "detail"); break;
      case "stop": cancelPending(); clearSecret(); setNotice(T("Đã huỷ yêu cầu.")); busy(); break;
      case "add": go("add"); break;
      case "reveal":
        if ($p("[data-pw-secret]")?.dataset.revealed === "true") clearSecret();
        else { setNotice(); request({op:"reveal", host, user:account}); }
        break;
      case "copy": clearSecret(); setNotice(); request({op:"copy", host, user:account}); break;
      case "edit": go("edit"); break;
      case "remove": go("delete"); break;
      case "delete-confirm": setNotice(); request({op:"remove", host, user:account}); break;
    }
  });
  document.addEventListener("keydown", e => {
    if (!open) return;
    if ((e.ctrlKey && e.key.toLowerCase() === "f") ||
        (e.key === "/" && !document.activeElement?.matches("input,textarea,[contenteditable]"))) {
      e.preventDefault(); e.stopImmediatePropagation();
      if (mode !== "list") go("list");
      $p("#pw-search")?.focus({preventScroll:true});
    }
  }, true);
  root.addEventListener("keydown", e => {
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); $p('[data-pwm="back"]')?.click(); }
  });
  function protectCopy(e) {
    if (open && ($p("[data-pw-secret]")?.dataset.revealed === "true" || document.activeElement?.id === "pw-entry")) e.preventDefault();
  }
  document.addEventListener("copy", protectCopy);
  document.addEventListener("cut", protectCopy);
  root.addEventListener("dragstart", protectCopy);
  return {update, receive, verified, route,
    importFile(csv) {
      if (pending) return;
      if (typeof window.__dw?.passwords === "function") window.__dw.passwords({count:sites.length, sites}, {ok:true,pending:true});
      request({op:"import", csv});
    },
    cancelImport() { if (pending?.op === "import") cancelPending(); },
  };
})();
