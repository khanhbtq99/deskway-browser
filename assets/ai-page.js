// Cầu nối AI: mã chạy trong "thế giới riêng" (isolated world) của trang, trang không đọc hay sửa được.
// Chỉ có mã này của Deskway, không bao giờ có mã do AI viết. Kết quả trả về cho Rust kiểm tra rồi mới tới AI.
// Cách làm "ảnh chụp chữ có mã phần tử, rồi thao tác theo mã" học từ vercel-labs/agent-browser (Apache-2.0); mã viết mới.
(() => {
  if (globalThis.__dwai) return;
  const doc = Math.random().toString(36).slice(2, 10) + Date.now().toString(36);
  const refs = new Map();      // mã -> {el, fp}
  const ids = new WeakMap();   // phần tử -> mã
  let n = 0, touched = false, own = false, guard = null, frameEl = null;

  const clean = s => String(s || '').replace(/[\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff\u00ad]/g, '').replace(/\s+/g, ' ').trim();
  const cut = (s, m) => { s = clean(s); return s.length > m ? s.slice(0, m) + '…' : s; };

  // Người dùng tự bấm hay gõ trên trang trong lúc AI chạy: báo để AI dừng lại hỏi.
  for (const t of ['pointerdown', 'keydown']) {
    addEventListener(t, e => { if (e.isTrusted && !own) touched = true; }, true);
  }

  // ---------------- Thấy được hay không ----------------
  const rgba = c => { const m = /rgba?\(([^)]+)\)/.exec(c); if (!m) return null; const p = m[1].split(/[ ,/]+/).map(Number); return [p[0], p[1], p[2], p.length > 3 ? p[3] : 1]; };
  function sameAsBack(el, st) {
    const c = rgba(st.color);
    if (!c) return false;
    if (c[3] < 0.12) return true;
    for (let p = el; p; p = p.parentElement) {
      const s = getComputedStyle(p);
      if (s.backgroundImage !== 'none') return false;
      const b = rgba(s.backgroundColor);
      if (b && b[3] > 0.5) return Math.abs(b[0] - c[0]) + Math.abs(b[1] - c[1]) + Math.abs(b[2] - c[2]) < 24;
    }
    return c[0] + c[1] + c[2] > 741; // chữ gần trắng trên nền trắng mặc định
  }
  function shown(el) {
    if (el.checkVisibility && !el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true, opacityProperty: true, visibilityProperty: true })) return false;
    const st = el.ownerDocument.defaultView.getComputedStyle(el);
    if (st.display === 'contents') return true;
    if (st.visibility !== 'visible' || +st.opacity < 0.05) return st.visibility !== 'visible' ? null : false;
    const r = el.getBoundingClientRect();
    const w = el.ownerDocument.defaultView;
    if (r.width <= 2 || r.height <= 2) { if (st.overflow !== 'visible') return false; }
    else {
      if (r.right + w.scrollX <= 0 || r.bottom + w.scrollY <= 0) return false;
      if (/inset\((5\d|[6-9]\d|100)%|circle\(0|polygon\(0(px|%)? 0(px|%)?, 0/.test(st.clipPath) || st.clip === 'rect(0px, 0px, 0px, 0px)' || st.clip === 'rect(1px, 1px, 1px, 1px)') return false;
    }
    return true;
  }
  function readable(el, st) {
    return parseFloat(st.fontSize) >= 5 && !sameAsBack(el, st) && !/scale\(0/.test(st.transform);
  }

  // ---------------- Phần tử ----------------
  const ROLES = new Set(['button', 'link', 'tab', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'checkbox', 'radio', 'switch', 'option', 'combobox', 'textbox', 'searchbox', 'treeitem', 'slider', 'spinbutton']);
  const SECRET = /pass(word|wd|code)?|pwd|mat.?khau|\botp\b|one.?time|cvv|cvc|card.?(number|no)|cc-|\bpin\b|secret|token|api.?key|so.?the/i;
  const isInput = el => el.localName === 'input' || el.localName === 'textarea';
  const editable = el => el.isContentEditable || (isInput(el) && !['button', 'submit', 'reset', 'image', 'checkbox', 'radio', 'file', 'hidden', 'range', 'color'].includes(el.type));
  function secret(el) {
    if (!isInput(el)) return false;
    if (el.type === 'password') return true;
    const ac = (el.getAttribute('autocomplete') || '').toLowerCase();
    if (/password|cc-|one-time-code/.test(ac)) return true;
    const st = getComputedStyle(el);
    if (st.webkitTextSecurity && st.webkitTextSecurity !== 'none') return true;
    const plain = s => (s || '').normalize('NFD').replace(/[\u0300-\u036f]/g, '');
    return SECRET.test([el.name, el.id, plain(el.placeholder), plain(el.getAttribute('aria-label')), plain(labelOf(el))].join(' '));
  }
  function labelOf(el) {
    try { if (el.labels && el.labels.length) return clean([...el.labels].map(l => l.innerText).join(' ')); } catch (e) { /* bỏ qua */ }
    return '';
  }
  const root = el => el.getRootNode();
  const parentOf = el => el.parentElement || (root(el) && root(el).host) || null;
  function interactive(el) {
    const t = el.localName;
    if (t === 'a') return el.hasAttribute('href') || el.hasAttribute('onclick') || ROLES.has(el.getAttribute('role'));
    if (t === 'input') return el.type !== 'hidden';
    if (t === 'button' || t === 'select' || t === 'textarea' || t === 'summary') return true;
    if (ROLES.has(el.getAttribute('role'))) return true;
    if (el.isContentEditable) { const p = parentOf(el); return !(p && p.isContentEditable); }
    if (el.hasAttribute('onclick')) return true;
    if (t === 'label' || t === 'option' || t === 'body' || t === 'html') return false;
    const st = getComputedStyle(el);
    if (st.cursor !== 'pointer') return false;
    const p = parentOf(el);
    return !(p && getComputedStyle(p).cursor === 'pointer');
  }
  // Chữ người dùng thật sự nhìn thấy trong phần tử.
  function seen(el, max) {
    let out = '';
    const walk = x => {
      if (out.length > max) return;
      for (const c of (x.shadowRoot || x).childNodes) {
        if (c.nodeType === 3) {
          const p = c.parentElement || x;
          if (c.data.trim() && readable(p, getComputedStyle(p))) out += ' ' + c.data;
        } else if (c.nodeType === 1 && !SKIP.has(c.localName) && shown(c)) {
          if (c.localName === 'img' && c.alt) out += ' ' + c.alt; else walk(c);
          out += ' ';
        }
      }
    };
    walk(el);
    return cut(out, max);
  }
  const SKIP = new Set(['script', 'style', 'noscript', 'template', 'svg', 'head', 'meta', 'link', 'canvas', 'object', 'embed', 'audio']);

  const kindOf = el => {
    const r = el.getAttribute('role'), t = el.localName;
    if (isInput(el) && secret(el)) return 'ô bí mật';
    if (t === 'input') return { checkbox: 'ô đánh dấu', radio: 'ô chọn', submit: 'nút', button: 'nút', image: 'nút', reset: 'nút', file: 'ô chọn file', range: 'thanh trượt', search: 'ô tìm kiếm' }[el.type] || 'ô nhập';
    if (t === 'textarea' || el.isContentEditable || r === 'textbox') return 'ô nhập';
    if (r === 'searchbox') return 'ô tìm kiếm';
    if (t === 'select' || r === 'combobox') return 'danh sách chọn';
    if (t === 'a' && el.hasAttribute('href') && !(r && r !== 'link')) return 'liên kết';
    if (r === 'link') return 'liên kết';
    return { tab: 'thẻ', checkbox: 'ô đánh dấu', switch: 'công tắc', radio: 'ô chọn', option: 'lựa chọn', menuitem: 'mục menu' }[r] || (t === 'button' || t === 'summary' || r === 'button' ? 'nút' : 'bấm được');
  };
  function nameOf(el) {
    if (isInput(el) || el.localName === 'select') {
      if (['submit', 'button', 'reset'].includes(el.type)) return clean(el.value) || (el.type === 'submit' ? 'Gửi' : '');
      return cut(labelOf(el) || el.getAttribute('aria-label') || el.placeholder || el.title || el.alt || el.name, 120);
    }
    if (el.isContentEditable) return cut(el.getAttribute('aria-label') || el.getAttribute('placeholder') || el.dataset.placeholder || '', 120);
    return seen(el, 160);
  }
  const attrName = el => { const by = el.getAttribute('aria-labelledby'); let s = el.getAttribute('aria-label') || ''; if (!s && by) s = by.split(/\s+/).map(i => { const e = root(el).getElementById && root(el).getElementById(i); return e ? e.textContent : ''; }).join(' '); return cut(s || el.title || '', 120); };
  const fpOf = el => [el.localName, el.type || '', el.getAttribute('role') || '', nameOf(el), attrName(el), el.localName === 'a' ? el.href : '', el.formAction && el.form ? el.form.action : ''].join('\u0001');

  function refOf(el) {
    let id = ids.get(el);
    if (!id) { id = 'e' + (++n); ids.set(el, id); }
    refs.set(id, { el, fp: fpOf(el) });
    return id;
  }

  // ---------------- Đọc trang ----------------
  function snap(max, from) {
    const lines = [];
    let nodes = 0;
    const t0 = performance.now();
    let buf = '';
    const flush = () => { const s = clean(buf); buf = ''; if (s && s !== lines[lines.length - 1]) lines.push(s); };
    const BLOCK = /^(block|flex|grid|list-item|table|table-row|flow-root)$/;
    const walk = (el, inVis) => {
      if (++nodes > 30000 || performance.now() - t0 > 1500) return;
      if (el === frameEl || SKIP.has(el.localName)) return;
      const v = shown(el);
      if (v === false) return;
      const st = el.ownerDocument.defaultView.getComputedStyle(el);
      const block = BLOCK.test(st.display);
      if (block) flush();
      if (el.localName === 'iframe' || el.localName === 'frame') {
        let d = null;
        try { d = el.contentDocument; } catch (e) { d = null; }
        if (d && d.body) { flush(); walk(d.body, true); flush(); }
        else { let h = ''; try { h = new URL(el.src).host; } catch (e) { h = ''; } const r = el.getBoundingClientRect(); if (r.width > 40 && r.height > 40 && h) { flush(); lines.push(`(khung của trang khác: ${h}, AI không đọc được)`); } }
        return;
      }
      let descend = true;
      if (v && interactive(el)) {
        flush();
        const k = kindOf(el);
        const r = refOf(el);
        const name = nameOf(el), alt = attrName(el);
        let s = `[${r}] ${k} "${name || alt}"`;
        if (name && alt && alt.toLowerCase() !== name.toLowerCase() && !name.includes(alt)) s += ` (nhãn ẩn: "${alt}")`;
        if (k === 'ô bí mật') s += ' (AI không đọc và không gõ được)';
        else if (isInput(el) && ['checkbox', 'radio'].includes(el.type)) s += el.checked ? ' (đang chọn)' : '';
        else if (editable(el)) { const val = isInput(el) ? el.value : el.innerText; if (clean(val)) s += ` = "${cut(val, 300)}"`; }
        else if (el.localName === 'select') { s += ` = "${cut(el.selectedOptions[0] && el.selectedOptions[0].text, 80)}"; có: ${[...el.options].slice(0, 25).map(o => cut(o.text, 40)).join(' | ')}`; }
        const ck = el.getAttribute('aria-checked') || el.getAttribute('aria-selected') || el.getAttribute('aria-pressed');
        if (ck === 'true') s += ' (đang chọn)';
        const ex = el.getAttribute('aria-expanded'); if (ex) s += ex === 'true' ? ' (đang mở)' : ' (đang đóng)';
        if (el.disabled || el.getAttribute('aria-disabled') === 'true') s += ' (bị khoá)';
        if (k === 'liên kết' && el.href) { try { const u = new URL(el.href); s += u.host === location.host ? ` → ${cut(u.pathname + (u.search ? '?…' : ''), 60)}` : ` → ${u.protocol === 'http:' || u.protocol === 'https:' ? u.host : u.protocol}`; } catch (e) { /* bỏ qua */ } }
        lines.push(s);
        const inner = !isInput(el) && el.localName !== 'select' && !el.isContentEditable;
        const nested = inner && el.querySelector('a[href],button,input,select,textarea,[role=button],[onclick]');
        descend = !!nested || (inner && clean(el.textContent).length > 170);
      }
      if (descend) {
        if (el.localName === 'slot') { for (const c of el.assignedNodes({ flatten: true })) step(c, el); }
        else for (const c of (el.shadowRoot || el).childNodes) step(c, el);
      }
      if (el.localName === 'img' && el.alt && el.getBoundingClientRect().width > 60 && !el.closest('a,button')) { flush(); lines.push(`(ảnh: ${cut(el.alt, 100)})`); }
      if (block) flush(); else buf += ' ';
    };
    const step = (c, el) => {
      if (c.nodeType === 1) walk(c);
      else if (c.nodeType === 3 && c.data.trim()) {
        const p = c.parentElement || el;
        const st = p.ownerDocument.defaultView.getComputedStyle(p);
        if (st.visibility === 'visible' && readable(p, st)) buf += c.data;
      }
    };
    if (document.body) walk(document.body);
    // Lớp trên cùng (hộp thoại) nằm cuối trang vẫn được đọc vì đi hết cây; báo thêm nếu có hộp thoại đang mở.
    flush();
    const all = lines.join('\n');
    const part = all.slice(from, from + max);
    const de = document.scrollingElement || document.documentElement;
    return { doc, url: location.href, title: cut(document.title, 160), lang: document.documentElement.lang || '', text: part, total: all.length, from, top: Math.round(de.scrollTop), height: de.scrollHeight, view: innerHeight, touched };
  }

  // ---------------- Thông tin một phần tử cho Rust xét ----------------
  function get(d, id) {
    if (d !== doc) return { err: 'stale' };
    const r = refs.get(id);
    if (!r) return { err: 'noref' };
    if (!r.el.isConnected) return { err: 'gone' };
    if (fpOf(r.el) !== r.fp) return { err: 'changed' };
    return r;
  }
  function submits(el) {
    const f = el.form || el.closest('form');
    if (!f) return false;
    if (el.localName === 'button') return !el.type || el.type === 'submit';
    return el.localName === 'input' && (el.type === 'submit' || el.type === 'image');
  }
  function formInfo(el) {
    const f = el.form || el.closest('form');
    if (!f) return null;
    const fields = [...f.elements].filter(e => isInput(e) && !['hidden', 'submit', 'button', 'image', 'reset', 'checkbox', 'radio'].includes(e.type));
    const search = !!(f.getAttribute('role') === 'search' || f.closest('[role=search],search') || fields.some(e => e.type === 'search'))
      || (f.method === 'get' && fields.length === 1 && /^(q|s|query|search|keyword|kw|key|k|tu-?khoa|text)$/i.test(fields[0].name || ''));
    let ah = ''; try { ah = new URL(f.action, location.href).host; } catch (e) { ah = '?'; }
    return { method: f.method, action_host: ah, password: fields.some(e => e.type === 'password'), search: search && f.method === 'get' || (search && fields.length === 1), fields: fields.length };
  }
  function facts(el) {
    let href = '';
    const a = el.localName === 'a' ? el : el.closest('a[href]');
    if (a && a.hasAttribute('href')) href = a.href;
    const role = el.getAttribute('role') || '';
    return {
      tag: el.localName, type: (el.type || '') + '', role, kind: kindOf(el), text: nameOf(el), alt: attrName(el),
      href, download: !!(a && a.hasAttribute('download')), submits: submits(el), form: formInfo(el), secret: secret(el), editable: editable(el),
      search: el.type === 'search' || role === 'searchbox', dialog: !!el.closest('dialog,[role=dialog],[role=alertdialog],[aria-modal=true]'),
      expands: el.hasAttribute('aria-expanded') || el.hasAttribute('aria-haspopup') || el.localName === 'summary' || role === 'tab',
      disabled: !!el.disabled || el.getAttribute('aria-disabled') === 'true', lang: document.documentElement.lang || '',
      ph: cut(isInput(el) ? el.placeholder : '', 80), url: location.href,
    };
  }
  function deepHit(x, y, win) {
    let e = win.document.elementFromPoint(x, y);
    while (e && e.shadowRoot) { const i = e.shadowRoot.elementFromPoint(x, y); if (!i || i === e) break; e = i; }
    return e;
  }
  const within = (x, el) => { for (let p = x; p; p = parentOf(p)) if (p === el) return true; return false; };
  function point(el) {
    el.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' });
    const win = el.ownerDocument.defaultView;
    const rs = [...el.getClientRects()].filter(r => r.width > 1 && r.height > 1);
    if (!rs.length) return null;
    // Thử giữa phần tử rồi vài điểm khác: có thứ che ở giữa thì bấm chỗ còn hở.
    for (const r of rs.slice(0, 3)) for (const [fx, fy] of [[.5, .5], [.2, .5], [.8, .5], [.5, .2], [.5, .8]]) {
      let x = r.left + r.width * fx, y = r.top + r.height * fy;
      if (x < 0 || y < 0 || x >= win.innerWidth || y >= win.innerHeight) continue;
      const h = deepHit(x, y, win);
      if (!h || !within(h, el) || h.localName === 'iframe') continue;
      // Khung con cùng trang: đổi về toạ độ cửa sổ ngoài, và kiểm tra khung không bị che.
      let w = win, ok = true;
      while (w !== window) {
        const f = w.frameElement, fr = f.getBoundingClientRect(), up = w.parent;
        x += fr.left + f.clientLeft; y += fr.top + f.clientTop;
        const t = deepHit(x, y, up); if (t !== f) { ok = false; break; }
        w = up;
      }
      if (!ok) continue;
      const vv = visualViewport;
      return { x: (x - vv.offsetLeft) * vv.scale, y: (y - vv.offsetTop) * vv.scale };
    }
    return null;
  }

  // ---------------- Chốt lúc bấm: sự kiện rơi vào chỗ khác thì chặn ----------------
  // Sự kiện rơi vào khung con thì chốt ở trang này không thấy được. Nên trong lúc bấm, mọi khung con không chứa phần tử
  // đều cho chuột xuyên qua: trang có xê dịch thì cú bấm rơi vào trang ngoài và bị chốt chặn.
  function shield(el) {
    const undo = [], roots = [], chain = [];
    let doc = el.ownerDocument;
    for (;;) { roots.push(doc); const f = doc.defaultView.frameElement; if (doc === document || !f) break; chain.push(f); doc = f.ownerDocument; }
    const dig = r => { for (const x of r.querySelectorAll('*')) if (x.shadowRoot) { roots.push(x.shadowRoot); dig(x.shadowRoot); } };
    for (const d of roots.slice()) dig(d);
    for (const x of roots) {
      try {
        const w = (x.ownerDocument || x).defaultView, sh = new w.CSSStyleSheet();
        sh.replaceSync('iframe,frame,object,embed{pointer-events:none!important}');
        x.adoptedStyleSheets = [...x.adoptedStyleSheets, sh];
        undo.push(() => { x.adoptedStyleSheets = [...x.adoptedStyleSheets].filter(y => y !== sh); });
      } catch (e) { /* trang vừa đổi */ }
    }
    for (const f of chain) {
      const v = f.style.getPropertyValue('pointer-events'), p = f.style.getPropertyPriority('pointer-events');
      f.style.setProperty('pointer-events', 'auto', 'important');
      undo.push(() => { if (v) f.style.setProperty('pointer-events', v, p); else f.style.removeProperty('pointer-events'); });
    }
    return () => { for (const u of undo) { try { u(); } catch (e) { /* khung đã mất */ } } };
  }
  function arm(el, fp) {
    disarm();
    const win = el.ownerDocument.defaultView;
    const g = { el, seen: 0, bad: '', win, click: false, unshield: shield(el) };
    const f = e => {
      if (!e.isTrusted) return;
      const t = e.composedPath()[0];
      // Enter trong một biểu mẫu: trình duyệt tự bấm nút gửi của chính biểu mẫu đó (click không có chuột, detail = 0).
      const byEnter = e.type === 'click' && e.detail === 0 && g.key && t.form && t.form === el.form;
      const okEl = t && t.nodeType && (within(t.nodeType === 1 ? t : t.parentElement, el) || byEnter || (e.type === 'click' && el.localName === 'label' && el.control === t));
      const first = e.type === 'mousedown' || e.type === 'pointerdown' || e.type === 'beforeinput' || e.type === 'keydown';
      const same = !first || fp === null || fpOf(el) === fp;
      if (!okEl || !same) {
        if (!(e.type === 'click' && g.seen && !el.isConnected)) { g.bad = okEl ? 'changed' : 'moved'; e.preventDefault(); e.stopImmediatePropagation(); }
      } else { g.seen++; if (e.type === 'click') g.click = true; if (e.type === 'keydown' && e.key === 'Enter') g.key = true; }
    };
    g.types = ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click', 'auxclick', 'keydown', 'beforeinput'];
    for (const t of g.types) win.addEventListener(t, f, true);
    if (win !== window) for (const t of g.types) window.addEventListener(t, f, true);
    g.f = f; guard = g; own = true;
  }
  function disarm() {
    if (!guard) { own = false; return { seen: 0, bad: '' }; }
    const g = guard; guard = null; own = false; g.unshield();
    for (const t of g.types) { try { g.win.removeEventListener(t, g.f, true); } catch (e) { /* cửa sổ đã đóng */ } window.removeEventListener(t, g.f, true); }
    return { seen: g.seen, bad: g.bad, click: g.click, gone: !g.el.isConnected };
  }

  globalThis.__dwai = {
    doc: () => doc,
    snap: (max, from) => snap(max, from),
    info: (d, id) => { const r = get(d, id); return r.err ? r : facts(r.el); },
    // Chuẩn bị bấm: cuộn tới, tìm điểm bấm, cài chốt. Trả về cả thông tin phần tử để Rust so với lúc hỏi người dùng.
    aim: (d, id) => { const r = get(d, id); if (r.err) return r; const f = facts(r.el); if (f.disabled) return { err: 'disabled' }; const p = point(r.el); if (!p) return { err: 'covered' }; const r2 = get(d, id); if (r2.err) return r2; arm(r.el, r.fp); return { facts: f, x: p.x, y: p.y }; },
    // Ngay trước khi nhấn: phần tử còn đứng đúng chỗ vừa ngắm không.
    still: (x, y) => { if (!guard || !guard.el.isConnected) return { ok: false }; const p = point(guard.el); return { ok: !!p && Math.abs(p.x - x) < 1.5 && Math.abs(p.y - y) < 1.5 }; },
    done: () => ({ doc, ...disarm() }),
    // Chuẩn bị gõ: đưa con trỏ vào ô, chọn chữ cũ (để chữ mới thay vào).
    focus: (d, id, replace) => {
      const r = get(d, id); if (r.err) return r;
      const el = r.el, f = facts(el);
      if (f.secret || !f.editable) return { err: f.secret ? 'secret' : 'noedit' };
      if (f.disabled || el.readOnly) return { err: 'disabled' };
      el.scrollIntoView({ block: 'center', behavior: 'instant' });
      own = true; el.focus({ preventScroll: true });
      const act = root(el).activeElement;
      if (act !== el && !within(act, el)) { own = false; return { err: 'nofocus' }; }
      if (secret(el)) { own = false; return { err: 'secret' }; }
      if (['date', 'time', 'month', 'week', 'datetime-local'].includes(el.type)) { own = false; return { facts: f, set: true }; }
      if (isInput(el)) { try { if (replace) el.select(); else { const l = el.value.length; el.setSelectionRange(l, l); } } catch (e) { if (replace) el.value = ''; } }
      else { const s = el.ownerDocument.getSelection(), g = el.ownerDocument.createRange(); g.selectNodeContents(el); if (!replace) g.collapse(false); s.removeAllRanges(); s.addRange(g); }
      arm(el, null);
      return { facts: f };
    },
    set: (d, id, v) => {
      const r = get(d, id); if (r.err) return r;
      const el = r.el;
      if (!isInput(el) || secret(el)) return { err: 'noedit' };
      const p = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value'); p.set.call(el, v);
      if (v && !el.value) return { err: 'badvalue' };
      el.dispatchEvent(new Event('input', { bubbles: true })); el.dispatchEvent(new Event('change', { bubbles: true }));
      return { ok: 1 };
    },
    value: (d, id) => { const r = refs.get(id); if (d !== doc || !r) return { err: 'stale' }; const el = r.el; if (secret(el)) return { err: 'secret' }; return { value: cut(isInput(el) ? el.value : el.innerText, 300) }; },
    select: (d, id, v) => {
      const r = get(d, id); if (r.err) return r;
      const el = r.el; if (el.localName !== 'select') return { err: 'noselect' };
      const w = clean(v).toLowerCase();
      const o = [...el.options].find(o => clean(o.text).toLowerCase() === w || o.value === v) || [...el.options].find(o => clean(o.text).toLowerCase().includes(w));
      if (!o || o.disabled) return { err: 'nooption' };
      el.value = o.value; el.dispatchEvent(new Event('input', { bubbles: true })); el.dispatchEvent(new Event('change', { bubbles: true }));
      return { value: cut(o.text, 80) };
    },
    scroll: (d, dir, id) => {
      let t = document.scrollingElement || document.documentElement;
      if (id) { const r = get(d, id); if (r.err) return r; for (let p = r.el; p; p = parentOf(p)) { const s = getComputedStyle(p); if (/(auto|scroll)/.test(s.overflowY) && p.scrollHeight > p.clientHeight + 8) { t = p; break; } } }
      const b = t.scrollTop, h = t === document.scrollingElement ? innerHeight : t.clientHeight;
      t.scrollTo({ top: dir === 'top' ? 0 : dir === 'bottom' ? t.scrollHeight : b + (dir === 'up' ? -1 : 1) * h * 0.85, behavior: 'instant' });
      return { moved: Math.round(t.scrollTop - b), top: Math.round(t.scrollTop), height: t.scrollHeight };
    },
    touched: reset => { const t = touched; if (reset) touched = false; return { touched: t, url: location.href, title: cut(document.title, 160), ready: document.readyState }; },
    // Viền quanh trang và nhãn "AI đang điều khiển": bấm xuyên qua được, nằm trong shadow root đóng.
    frame: (on, x, y) => {
      if (!on) { if (frameEl) frameEl.remove(); frameEl = null; return 1; }
      if (!frameEl || !frameEl.isConnected) {
        frameEl = document.createElement('div');
        frameEl.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647;pointer-events:none';
        const s = frameEl.attachShadow({ mode: 'closed' });
        s.innerHTML = '<style>.b{position:fixed;inset:0;border:3px solid #3a63c9;border-radius:8px;box-sizing:border-box}.t{position:fixed;left:50%;bottom:12px;transform:translateX(-50%);background:#16181d;color:#fff;font:500 13px/20px "Segoe UI",system-ui,sans-serif;padding:4px 12px;border-radius:8px;white-space:nowrap}.d{position:fixed;width:20px;height:20px;margin:-10px 0 0 -10px;border-radius:50%;border:2px solid #3a63c9;background:rgba(58,99,201,.25);box-sizing:border-box;opacity:0;transition:opacity .4s}</style><div class="b"></div><div class="t">AI đang điều khiển trang này</div><div class="d"></div>';
        frameEl.__d = s.querySelector('.d');
        document.documentElement.appendChild(frameEl);
      }
      if (x != null) { const d = frameEl.__d; d.style.left = x + 'px'; d.style.top = y + 'px'; d.style.opacity = 1; setTimeout(() => { d.style.opacity = 0; }, 500); }
      return 1;
    },
  };
})();
