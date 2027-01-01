//# dw-pat.fn
function dwPat(s) {
  // Mẫu kiểu uBlock: "" là không lọc (null), "/re/" là biểu thức chính quy, "!" ở đầu là đảo.
  if (s === undefined || s === null || s === '') return null;
  s = String(s);
  let neg = false;
  if (s.startsWith('!')) { neg = true; s = s.slice(1); }
  let re = null;
  try {
    const m = /^\/(.+)\/([dgimsuy]*)$/.exec(s);
    // Biểu thức từ danh sách lọc bên ngoài: từ chối mẫu dễ dò ngược rất lâu (nhóm có lượng từ lồng lượng từ,
    // tham chiếu ngược) và mẫu quá dài, để trang không bị treo. Mẫu bị từ chối thì không khớp gì.
    if (m && (m[1].length > 500 || /\\[1-9]/.test(m[1]) || /\((?:[^()\\]|\\.)*[*+}](?:[^()\\]|\\.)*\)(?:[*+{]|\?(?![:=!<]))/.test(m[1]))) {
      return { test: () => false };
    }
    re = m ? new RegExp(m[1], m[2].replace('g', '')) : new RegExp(s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
  } catch (e) { return { test: () => false }; }
  // Chỉ xét tối đa 50.000 ký tự đầu của mã hàm hay script.
  return { test: (t) => re.test(String(t).slice(0, 50000)) !== neg };
}
//# dw-chain.fn
function dwChain(root, chain, apply) {
  // Đi theo chuỗi "a.b.c"; đoạn giữa chưa có thì chờ trang gán rồi đặt bẫy.
  const i = chain.indexOf('.');
  if (i === -1) { apply(root, chain); return; }
  const head = chain.slice(0, i), rest = chain.slice(i + 1);
  let v;
  try { v = root[head]; } catch (e) { return; }
  if (v !== null && (typeof v === 'object' || typeof v === 'function')) { dwChain(v, rest, apply); return; }
  const d = Object.getOwnPropertyDescriptor(root, head);
  if (d && d.configurable === false) return;
  Object.defineProperty(root, head, {
    configurable: true, enumerable: true,
    get() { return v; },
    set(a) { v = a; if (a !== null && (typeof a === 'object' || typeof a === 'function')) dwChain(a, rest, apply); },
  });
}
//# dw-desc.fn
function dwDesc(owner, prop) {
  let o = owner;
  while (o) {
    const d = Object.getOwnPropertyDescriptor(o, prop);
    if (d) return d;
    o = Object.getPrototypeOf(o);
  }
  return undefined;
}
//# set-constant.js set.js
function dwSetConstant(chain = '', raw = '') {
  if (chain === '') return;
  let v;
  if (raw === 'undefined') v = undefined;
  else if (raw === 'false') v = false;
  else if (raw === 'true') v = true;
  else if (raw === 'null') v = null;
  else if (raw === "''" || raw === 'emptyStr') v = '';
  else if (raw === 'noopFunc') v = function () {};
  else if (raw === 'trueFunc') v = function () { return true; };
  else if (raw === 'falseFunc') v = function () { return false; };
  else if (raw === 'emptyArr') v = [];
  else if (raw === 'emptyObj') v = {};
  else if (/^-?\d+$/.test(raw)) { v = parseInt(raw, 10); if (Math.abs(v) > 0x7fff) return; }
  else return;
  dwChain(window, chain, (owner, prop) => {
    const d = Object.getOwnPropertyDescriptor(owner, prop);
    if (d && d.configurable === false) return;
    try {
      Object.defineProperty(owner, prop, { configurable: true, enumerable: true, get() { return v; }, set() {} });
    } catch (e) {}
  });
}
//# abort-on-property-read.js aopr.js
function dwAbortOnRead(chain = '') {
  if (chain === '') return;
  dwChain(window, chain, (owner, prop) => {
    try {
      Object.defineProperty(owner, prop, { configurable: true, get() { throw new ReferenceError('dw'); }, set() {} });
    } catch (e) {}
  });
}
//# abort-on-property-write.js aopw.js
function dwAbortOnWrite(chain = '') {
  if (chain === '') return;
  dwChain(window, chain, (owner, prop) => {
    try { delete owner[prop]; } catch (e) {}
    try {
      Object.defineProperty(owner, prop, { configurable: true, get() { return undefined; }, set() { throw new ReferenceError('dw'); } });
    } catch (e) {}
  });
}
//# abort-current-script.js acs.js abort-current-inline-script.js acis.js
function dwAbortCurrentScript(chain = '', needle = '') {
  if (chain === '') return;
  const pat = dwPat(needle);
  const mine = document.currentScript;
  const text = (s) => {
    let t = s.textContent || '';
    if (t.trim() === '' && s.src && s.src.startsWith('data:')) {
      const c = s.src.indexOf(',');
      try { t = s.src.slice(0, c).includes(';base64') ? atob(s.src.slice(c + 1)) : decodeURIComponent(s.src.slice(c + 1)); } catch (e) {}
    }
    return t;
  };
  const check = () => {
    const s = document.currentScript;
    if (!(s instanceof HTMLScriptElement) || s === mine) return;
    if (pat && !pat.test(text(s))) return;
    throw new ReferenceError('dw');
  };
  dwChain(window, chain, (owner, prop) => {
    const d = dwDesc(owner, prop);
    if (d && d.configurable === false && Object.getOwnPropertyDescriptor(owner, prop)) return;
    let value = d && !d.get && !d.set ? d.value : undefined;
    const get0 = d && d.get, set0 = d && d.set;
    try {
      Object.defineProperty(owner, prop, {
        configurable: true,
        get() { check(); return get0 ? get0.call(this) : value; },
        set(a) { check(); if (set0) set0.call(this, a); else value = a; },
      });
    } catch (e) {}
  });
}
//# addEventListener-defuser.js aeld.js prevent-addEventListener.js
function dwDefuseListener(type = '', needle = '') {
  const t = dwPat(type), n = dwPat(needle);
  const proto = EventTarget.prototype;
  const str = Function.prototype.toString;
  proto.addEventListener = new Proxy(proto.addEventListener, {
    apply(target, self, args) {
      let ty = '', h = '';
      try {
        ty = String(args[0]);
        const f = args[1];
        h = typeof f === 'function' ? str.call(f) : (f && typeof f.handleEvent === 'function' ? str.call(f.handleEvent) : String(f));
      } catch (e) {}
      if ((!t || t.test(ty)) && (!n || n.test(h))) return undefined;
      return Reflect.apply(target, self, args);
    },
  });
}
//# no-setTimeout-if.js nostif.js prevent-setTimeout.js
function dwNoTimeoutIf(needle = '', delay = '') {
  dwNoTimer('setTimeout', needle, delay);
}
//# no-setInterval-if.js nosiif.js prevent-setInterval.js
function dwNoIntervalIf(needle = '', delay = '') {
  dwNoTimer('setInterval', needle, delay);
}
//# dw-timer.fn
function dwNoTimer(name, needle, delay) {
  // Không đối số là chế độ ghi của uBlock: không làm gì.
  if (needle === '' && delay === '') return;
  const n = dwPat(needle);
  let dn = null, dneg = false;
  if (delay !== '') {
    let d = delay;
    if (d.startsWith('!')) { dneg = true; d = d.slice(1); }
    dn = parseInt(d, 10);
    if (isNaN(dn)) dn = null;
  }
  const str = Function.prototype.toString;
  window[name] = new Proxy(window[name], {
    apply(target, self, args) {
      const a = args[0];
      let s = '';
      try { s = typeof a === 'function' ? str.call(a) : String(a); } catch (e) {}
      let hit = !n || n.test(s);
      if (hit && dn !== null) hit = (Number(args[1]) === dn) !== dneg;
      if (hit) args[0] = function () {};
      return Reflect.apply(target, self, args);
    },
  });
}
//# no-window-open-if.js nowoif.js prevent-window-open.js
function dwNoWindowOpenIf(pattern = '') {
  const p = dwPat(pattern);
  window.open = new Proxy(window.open, {
    apply(target, self, args) {
      let u = '';
      try { u = String(args[0] === undefined ? '' : args[0]); } catch (e) {}
      if (p && !p.test(u)) return Reflect.apply(target, self, args);
      return null;
    },
  });
}
