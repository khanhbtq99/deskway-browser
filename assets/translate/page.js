// Không gắn native send, controller hay chữ gốc lên window. Rust giữ hàm trả về trong V8 context.
(function(send, initial) {
  "use strict";
  const cfg = JSON.parse(initial);
  const token = cfg.token, selectionMode = cfg.mode === "selection";
  const labels = cfg.labels;
  const tell = (op, data = {}) => send("translate", JSON.stringify({ op, token, ...data }));
  let original = new WeakMap();
  let enabled = false, stopped = false, idle = false, dirty = true, walker = null;
  let timer = 0, observer = null, pending = null, currentNode = null, batchId = 0;
  // Một lô nhỏ, không bơm toàn bộ nội dung trang vào IPC hay WASM cùng lúc.
  const BATCH = 8, PART = 700, MAX_NODE = 64 * 1024;
  const skip = "script,style,noscript,template,textarea,input,select,option,pre,code,svg,math,[contenteditable],[translate=no],[hidden],[aria-hidden=true]";
  const allowed = n => n?.isConnected && n.parentElement && !n.parentElement.closest(skip);

  const host = document.createElement("div");
  host.setAttribute("translate", "no");
  // Không chiếm chỗ trong trang; CSS trang không ghi đè được nút và nội dung trong shadow.
  host.style.cssText = "all:initial;position:fixed!important;z-index:2147483647!important;right:16px!important;top:16px!important;max-width:calc(100vw - 32px)!important";
  const root = host.attachShadow({ mode: "closed" });
  const style = document.createElement("style");
  style.textContent = ":host{color-scheme:light dark}.card{font:14px/1.45 system-ui,sans-serif;color:CanvasText;background:Canvas;border:1px solid GrayText;border-radius:12px;box-shadow:0 5px 18px #0003;padding:12px;max-width:340px;box-sizing:border-box;overflow-wrap:anywhere;max-height:42vh;overflow:auto}.line{display:flex;gap:10px;align-items:center;justify-content:space-between}.status{margin:6px 0 0;white-space:pre-wrap}button{font:inherit;flex:none;border:1px solid GrayText;border-radius:6px;background:ButtonFace;color:ButtonText;padding:5px 8px;cursor:pointer}button:focus-visible{outline:2px solid Highlight}";
  const card = document.createElement("section"); card.className = "card";
  card.setAttribute("role", "region"); card.setAttribute("aria-label", labels.title);
  const line = document.createElement("div"); line.className = "line";
  const title = document.createElement("strong"); title.textContent = labels.title;
  const close = document.createElement("button"); close.type = "button";
  close.textContent = selectionMode ? labels.close : labels.original;
  line.append(title, close);
  const status = document.createElement("div"); status.className = "status"; status.setAttribute("role", "status");
  status.textContent = labels.preparing;
  card.append(line, status); root.append(style, card);
  (document.body || document.documentElement).append(host);
  if (selectionMode) {
    const range = getSelection()?.rangeCount ? getSelection().getRangeAt(0) : null;
    const r = range?.getBoundingClientRect();
    const x = r?.width ? r.left : cfg.x, y = r?.height ? r.bottom : cfg.y;
    host.style.setProperty("right", "auto", "important");
    host.style.setProperty("left", Math.max(8, Math.min(x || 8, innerWidth - Math.min(360, innerWidth - 16))) + "px", "important");
    host.style.setProperty("top", Math.max(8, Math.min((y || 8) + 10, innerHeight - 100)) + "px", "important");
  }
  function stop() {
    enabled = false; stopped = true;
    observer?.disconnect(); observer = null; clearTimeout(timer); timer = 0;
    pending = null; currentNode = null; walker = null;
    document.removeEventListener("visibilitychange", visibility);
  }
  function restore(notify = true) {
    stop();
    if (!selectionMode) {
      const x = scrollX, y = scrollY;
      const w = document.createTreeWalker(document.documentElement, NodeFilter.SHOW_TEXT);
      for (let n = w.nextNode(); n; n = w.nextNode()) {
        const entry = original.get(n);
        if (entry && n.data === entry.translated) n.data = entry.source;
      }
      scrollTo({ left:x, top:y, behavior:"instant" });
    }
    original = new WeakMap();
    host.remove();
    if (notify) tell("cancel");
  }
  close.addEventListener("click", () => restore());
  function visibility() {
    if (!enabled || pending) return;
    if (document.visibilityState === "hidden") {
      clearTimeout(timer); timer = 0;
      if (!idle) { idle = true; tell("idle"); }
    } else schedule(0);
  }
  function schedule(ms = 60) {
    if (!enabled || pending || timer) return;
    if (document.visibilityState === "hidden") { visibility(); return; }
    timer = setTimeout(() => { timer = 0; pump(); }, ms);
  }
  function splitText(text) {
    const out = [];
    for (let i = 0; i < text.length;) {
      let end = Math.min(i + PART, text.length);
      if (end < text.length) {
        const cut = text.lastIndexOf(" ", end);
        if (cut > i + PART / 2) end = cut + 1;
        if (/^[\uDC00-\uDFFF]$/.test(text[end])) end--;
      }
      out.push(text.slice(i, end)); i = end;
    }
    return out;
  }
  function entry(node, source) {
    return { node, source, parts: splitText(source), translated: [], next: 0, finished: 0 };
  }
  function nextNode() {
    if (selectionMode) return null;
    if (!walker) {
      if (!dirty) return null;
      walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT);
      dirty = false;
    }
    return walker.nextNode();
  }
  function finishEntry(e) {
    if (e.finished !== e.parts.length) return;
    const translated = e.translated.join("");
    if (!e.node) status.textContent = translated;
    else if (allowed(e.node) && e.node.data === e.source) {
      original.set(e.node, { source:e.source, translated });
      e.node.data = translated;
    }
  }
  function pump() {
    if (!enabled || pending) return;
    if (document.visibilityState === "hidden") { visibility(); return; }
    const items = [];
    let examined = 0;
    while (items.length < BATCH && examined < 800) {
      if (!currentNode) {
        const n = nextNode(); examined++;
        if (!n) { walker = null; break; }
        if (!allowed(n) || !n.data.trim() || n.data.length > MAX_NODE || original.get(n)?.translated === n.data) continue;
        currentNode = entry(n, n.data);
      }
      const e = currentNode, i = e.next++, part = e.parts[i];
      const m = part.match(/^(\s*)([\s\S]*?)(\s*)$/);
      if (!m[2]) { e.translated[i] = part; e.finished++; finishEntry(e); }
      else items.push({ entry:e, index:i, left:m[1], text:m[2], right:m[3] });
      if (e.next === e.parts.length) currentNode = null;
    }
    if (items.length) {
      pending = { id: ++batchId, items };
      idle = false; status.textContent = labels.translating;
      tell("batch", { batch: pending.id, texts: items.map(x => x.text) });
    } else if (currentNode || walker || (!selectionMode && dirty)) schedule(0);
    else {
      if (!selectionMode) status.textContent = labels.done;
      if (!idle) { idle = true; tell("idle"); }
    }
  }
  function result(m) {
    if (stopped || !pending || m.batch !== pending.id || m.texts.length !== pending.items.length) return;
    const x = scrollX, y = scrollY;
    pending.items.forEach((item, i) => {
      const e = item.entry;
      e.translated[item.index] = item.left + m.texts[i] + item.right;
      e.finished++;
      finishEntry(e);
    });
    pending = null;
    if (!selectionMode) scrollTo({left:x,top:y,behavior:"instant"});
    schedule(0);
  }
  function begin() {
    if (stopped || enabled) return;
    enabled = true;
    document.addEventListener("visibilitychange", visibility);
    if (selectionMode) {
      if (!cfg.text.trim()) { stop(); status.textContent = labels.failed; tell("cancel"); return; }
      currentNode = entry(null, cfg.text);
    } else {
      observer = new MutationObserver(records => {
        if (!enabled) return;
        const changed = records.some(r => {
          const el = r.target.nodeType === 1 ? r.target : r.target.parentElement;
          if (!el || el === host || el.closest(skip)) return false;
          return r.type === "childList" || original.get(r.target)?.translated !== r.target.data;
        });
        if (changed) { dirty = true; schedule(120); }
      });
      observer.observe(document.body || document.documentElement, { subtree:true, childList:true, characterData:true });
    }
    schedule(0);
  }
  let lang = document.documentElement.lang || "";
  if (selectionMode) {
    const anchor = getSelection()?.anchorNode;
    const el = anchor?.nodeType === 1 ? anchor : anchor?.parentElement;
    if (el?.closest("[contenteditable],input,textarea,select")) {
      restore(false); tell("cancel"); return () => {};
    }
    lang = el?.closest("[lang]")?.lang || lang;
  }
  // Với đoạn chọn không có dấu hiệu tiếng Việt ở trang tiếng Việt, mặc định
  // tiếng Anh (đoạn trích thường không có lang riêng). Trang đầy đủ giữ lang khai báo.
  if (selectionMode && /^vi(?:-|$)/i.test(lang) && /^[\x00-\x7f]+$/.test(cfg.text) && /[a-zA-Z]{2,}/.test(cfg.text)) lang = "en";
  tell("ready", { lang: String(lang || "en").slice(0, 40) });
  return raw => {
    const m = JSON.parse(raw);
    if (m.op === "restore") { restore(false); return; }
    if (m.token !== token) return;
    if (m.op === "begin") begin();
    else if (m.op === "result") result(m);
    else if (m.op === "status") status.textContent = m.text;
    else if (m.op === "stop") { stop(); status.textContent = m.text || labels.failed; }
  };
})
