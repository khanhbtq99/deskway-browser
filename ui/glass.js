// Theme "Liquid Glass": kính thật bằng thư viện LiquidGlass (ui/liquidglass.js, WebGL), chỉ được nạp khi chọn theme này.
//
// Kính bẻ cong cái gì: nền là một tấm ảnh phủ kín cửa sổ (ảnh có sẵn, hoặc ảnh của người dùng). Thanh bên, thanh trên, tab mới và
// Cài đặt là những trang riêng, không đọc được hình của nhau hay của trang web đang mở. Nên mỗi trang tự vẽ đúng phần ảnh ở
// chỗ của mình (Deskway báo vị trí qua __dwAt), và thấu kính bẻ cong phần ảnh đó. Ghép lại thì liền một tấm.
//
// Dùng thư viện thế nào: thư viện chụp lại HTML quanh kính và chạy một vòng requestAnimationFrame không nghỉ. Cả hai đều
// không hợp với thanh bên (danh sách tab đổi liên tục, máy để yên thì phải nghỉ), nên ở đây thấu kính là các khung rỗng nằm trong
// một lớp riêng chỉ có ảnh nền, và chỉ vẽ lại khi có gì đổi (draw). Không có vòng lặp nào chạy lúc đứng yên. Chữ nằm
// trên kính, không bao giờ đi qua WebGL.
//
// Không có WebGL, mất ngữ cảnh WebGL hay thư viện lỗi: gỡ thấu kính, kính CSS trong glass*.css thay chỗ ngay.
"use strict";
window.DwGlass = (() => {
  const PAD = 24;            // ảnh vẽ rộng hơn trang từng này mỗi phía, để thấu kính sát mép không khúc xạ ra ngoài
  const IDLE_MS = 15000;     // trang không phải thanh bên: vẽ xong từng này lâu thì trả lại WebGL, hình kính vẫn còn
  const PIC_MS = 6000;       // ảnh đã giải mã (khoảng 9 MB) chỉ giữ thêm từng này, đủ cho lúc đang kéo cỡ cửa sổ
  const calmly = matchMedia("(prefers-reduced-motion: reduce)");
  const panes = new Map();   // document -> Pane
  let broken = false;        // WebGL không dùng được: từ giờ chỉ còn kính CSS

  // ---------------- Ảnh nền ----------------
  // Chữ mờ nhất của theme (--fg-faint trong glass*.css): ảnh phải đủ dịu để chữ này còn đọc rõ.
  const FAINT = { light: [63, 72, 89], dark: [192, 200, 214] };
  const VEIL = { light: [255, 255, 255], dark: [8, 12, 22] };
  const BUSY = 7.5;          // ảnh rối hơn mức này mới bị làm mềm; ba ảnh có sẵn đều dưới mức
  const lin = (v) => ((v /= 255) <= .04045 ? v / 12.92 : Math.pow((v + .055) / 1.055, 2.4));
  const lum = (r, g, b) => .2126 * lin(r) + .7152 * lin(g) + .0722 * lin(b);
  const Wall = (() => {
    const files = new Map(), pics = new Map(), wait = new Map();
    /// Một file ui/pics/<tên>.js gọi lại DwGlass.pic(tên, dữ liệu). Chờ theo cả tên lẫn bản: ảnh cũ về trễ không lẫn vào ảnh mới.
    function file(name, stamp) {
      const id = name + (stamp || "");
      if (!files.has(id)) files.set(id, new Promise((ok, no) => {
        const s = document.createElement("script");
        const end = (f, v) => { s.remove(); clearTimeout(t); if (wait.get(id) === got) wait.delete(id); f(v); };
        const got = (b64) => { try { end(ok, new Blob([Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))])); } catch (e) { end(no, e); } };
        const t = setTimeout(() => end(no, new Error("quá lâu")), 10000);
        wait.set(id, got);
        s.onerror = () => end(no, new Error("không có file ảnh " + name));
        // File chạy xong mà không đưa ảnh (file hỏng): coi như không có.
        s.onload = () => { if (wait.get(id) === got) end(no, new Error("file ảnh hỏng")); };
        s.src = `pics/${name}.js` + (stamp ? "?" + stamp : "");
        document.head.appendChild(s);
      }));
      return files.get(id);
    }
    /// Đo ảnh một lần trên bản thu nhỏ: cần phủ bao nhiêu, làm mềm bao nhiêu, màu khung quanh trang. Mọi trang đo cùng một
    /// cách trên cả tấm ảnh nên ra cùng số, không lệch màu ở chỗ giáp.
    function measure(bmp, mode) {
      const w = 280, h = 172, cv = document.createElement("canvas"); cv.width = w; cv.height = h;
      const g = cv.getContext("2d", { willReadFrequently: true });
      g.imageSmoothingQuality = "high"; g.drawImage(bmp, 0, 0, w, h);
      const d = g.getImageData(0, 0, w, h).data, Y = new Float32Array(w * h);
      for (let i = 0; i < Y.length; i++) Y[i] = .3 * d[i * 4] + .59 * d[i * 4 + 1] + .11 * d[i * 4 + 2];
      let busy = 0;
      for (let y = 1; y < h - 1; y++) for (let x = 1; x < w - 1; x++) { const i = y * w + x; busy += Math.abs(4 * Y[i] - Y[i - 1] - Y[i + 1] - Y[i - w] - Y[i + w]); }
      busy /= (w - 2) * (h - 2);
      // Lớp phủ mỏng nhất để gần 99% điểm ảnh đạt tương phản 4,5 với chữ mờ nhất.
      const to = VEIL[mode], f = FAINT[mode], yf = lum(f[0], f[1], f[2]), light = mode === "light";
      let a = light ? .15 : 0;
      for (; a < .9; a += .02) {
        let bad = 0, n = 0;
        for (let i = 0; i < d.length; i += 12) {
          const y = lum(d[i] + (to[0] - d[i]) * a, d[i + 1] + (to[1] - d[i + 1]) * a, d[i + 2] + (to[2] - d[i + 2]) * a);
          n++; if ((light ? (y + .05) / (yf + .05) : (yf + .05) / (y + .05)) < 4.5) bad++;
        }
        if (bad / n < .012) break;
      }
      const rim = [0, 0, 0]; let n = 0;
      for (let y = 0; y < h; y++) for (let x = Math.round(w * .2); x < w; x++) if (y < 4 || y >= h - 4 || x >= w - 4) { const i = (y * w + x) * 4; for (let k = 0; k < 3; k++) rim[k] += d[i + k]; n++; }
      return { veil: a, soft: Math.max(0, Math.min(8, (busy - BUSY) * .5)), busy, frame: `rgb(${rim.map((v, k) => Math.round(v / n + (to[k] - v / n) * a)).join(", ")})` };
    }
    const nameOf = (sel, mode) => (sel.startsWith("own:") ? ["own", sel.slice(4)] : [sel + "-" + mode, ""]);
    async function open(p, sel, mode) {
      const go = async ([name, stamp]) => {
        const bmp = await createImageBitmap(await file(name, stamp));
        if (!p.info) p.info = measure(bmp, mode);
        return bmp;
      };
      // Ảnh của người dùng bị xoá hay hỏng: dùng ảnh có sẵn.
      if (!p.lost) try { return await go(nameOf(sel, mode)); } catch (e) { console.warn("Liquid Glass: dùng ảnh có sẵn.", e); p.lost = true; }
      return go(nameOf("water", mode));
    }
    return {
      got(name, b64) { const s = document.currentScript, f = wait.get(name + ((s && s.src.split("?")[1]) || "")); if (f) f(b64); },
      /// Đổi hay bỏ ảnh: chỉ giữ ảnh đang chọn. Ảnh cũ (file, bản đã giải mã, việc đang dở) bỏ hết, không dồn lại trong trang.
      keep(sel) {
        let lost = false;
        for (const [k, p] of pics) {
          if (k.slice(0, k.lastIndexOf("|")) === sel) { lost = lost || p.lost; continue; }
          p.gone = true; clearTimeout(p.t); p.then.clear(); if (p.bmp) p.bmp.close(); p.bmp = null; pics.delete(k);
        }
        const own = sel.startsWith("own:");
        for (const id of [...files.keys()]) if (!(own ? id === "own" + sel.slice(4) || (lost && id.startsWith("water-")) : id.startsWith(sel + "-"))) files.delete(id);
      },
      get files() { return files.size; },
      info: (sel, mode) => (pics.get(sel + "|" + mode) || {}).info,
      get state() { return [...pics].map(([k, p]) => ({ k, open: !!p.bmp, lost: !!p.lost, ...p.info })); },
      /// Ảnh đã giải mã, hoặc null và gọi then() khi xong.
      get(sel, mode, then) {
        const key = sel + "|" + mode;
        let p = pics.get(key); if (!p) pics.set(key, p = { then: new Set() });
        const keep = () => { clearTimeout(p.t); p.t = setTimeout(() => { if (p.bmp) p.bmp.close(); p.bmp = null; }, PIC_MS); };
        if (p.bmp) { keep(); return p; }
        if (p.dead) return null;
        p.then.add(then);
        if (!p.opening) {
          p.opening = true;
          open(p, sel, mode).then((bmp) => { if (p.gone) return bmp.close(); p.bmp = bmp; keep(); }, (e) => { p.dead = true; console.warn("Liquid Glass: không có ảnh nền.", e); })
            .finally(() => { p.opening = false; const fs = [...p.then]; p.then.clear(); if (!p.dead) for (const f of fs) f(); });
        }
        return null;
      },
    };
  })();

  /// Vẽ phần ảnh nằm dưới trang này. at: góc trang trong cửa sổ và cỡ cửa sổ, theo điểm ảnh CSS của trang.
  function paint(pane, p, W, H, scale, at, mode) {
    const cv = pane.wall, w = W + PAD * 2, h = H + PAD * 2, { veil, soft } = p.info;
    cv.width = Math.round(w * scale); cv.height = Math.round(h * scale);
    cv.style.width = w + "px"; cv.style.height = h + "px";
    const g = cv.getContext("2d", { alpha: false });
    g.imageSmoothingQuality = "high";
    const k = Math.max(at.W / p.bmp.width, at.H / p.bmp.height), iw = p.bmp.width * k, ih = p.bmp.height * k, ox = (at.W - iw) / 2, oy = (at.H - ih) / 2;
    g.setTransform(scale, 0, 0, scale, (PAD - at.x) * scale, (PAD - at.y) * scale);
    // Phần thò ra ngoài cửa sổ: soi gương mép ảnh. Ảnh thật vẽ sau cùng.
    for (const ix of [-1, 1, 0]) for (const iy of [-1, 1, 0]) {
      g.save();
      if (ix) { g.translate(2 * (ix < 0 ? ox : ox + iw), 0); g.scale(-1, 1); }
      if (iy) { g.translate(0, 2 * (iy < 0 ? oy : oy + ih)); g.scale(1, -1); }
      g.drawImage(p.bmp, ox, oy, iw, ih);
      g.restore();
    }
    g.setTransform(1, 0, 0, 1, 0, 0);
    if (soft) { g.filter = `blur(${soft * scale}px)`; g.drawImage(cv, 0, 0); g.filter = "none"; }
    g.fillStyle = `rgba(${VEIL[mode].join()}, ${veil})`; g.fillRect(0, 0, cv.width, cv.height);
  }

  // ---------------- Thấu kính ở đâu, hình dạng thế nào ----------------
  // Viền chỉ là một nét mảnh (CSS), phần còn lại là ảnh nền bị bẻ cong thật. "list" nằm trong danh sách tab; "under" là
  // tấm kính nổi nằm ngay dưới menu, gợi ý, thẻ (các khung đó cuộn được nên kính không nằm bên trong).
  const LENS = { blurAmount: .10, refraction: 1.35, chromAberration: .11, edgeHighlight: .10, specular: 0, fresnel: .35, zRadius: 19, shadowOpacity: 0, shadowSpread: 6, shadowOffsetY: 2, saturation: .12 };
  const GLOW = { light: -.03, dark: .17 };
  const FLOAT = { zRadius: 26, refraction: 1.1, blurAmount: .45, glow: { light: -.02, dark: .05 } };
  const PLAN = {
    side: [["#bar", {}, 1], [".tab.active", { zRadius: 16 }, 1, "list"], [".foot", {}, 1], ["#menu:not([hidden])", FLOAT, 1, "under"]],
    top: [["#bar", {}, 1]],
    pop: [[".menu:not([hidden]), .suggest:not([hidden])", FLOAT, 1, "under"], [".card", { ...FLOAT, zRadius: 20 }, 6, "under"]],
    newtab: [["form", { zRadius: 29, refraction: 1.5 }, 1]],
    page: [[".nav", { zRadius: 26, refraction: 1.2, blurAmount: .35, glow: { light: -.02, dark: .06 } }, 1], ["#nav a.on", {}, 1]],
  };

  // Góc bo của thấu kính theo góc của phần tử; menu vuông trong cửa sổ con thì kính cũng vuông (không lộ ảnh nền ở bốn góc).
  const cornerOf = (style) => { const v = parseFloat(style.borderTopLeftRadius); return Number.isFinite(v) ? Math.max(1, v) : 10; };

  class Pane {
    constructor(doc) {
      this.doc = doc; this.win = doc.defaultView;
      this.kind = doc.body.dataset.pop ? (doc.body.dataset.pop === "dw-top" ? "top" : "pop") : doc.getElementById("app") ? "side" : doc.getElementById("tiles") ? "newtab" : "page";
      this.root = doc.createElement("div");
      this.root.id = "lg"; this.root.setAttribute("aria-hidden", "true");
      this.wall = doc.createElement("canvas");
      this.root.appendChild(this.wall);
      doc.body.prepend(this.root);
      this.lenses = new Map(); this.raf = 0; this.idle = 0; this.glass = null; this.key = "";
      const soon = () => this.soon();
      this.off = [];
      const on = (t, e, f, o) => { t.addEventListener(e, f, o); this.off.push(() => t.removeEventListener(e, f, o)); };
      on(this.win, "resize", soon);
      on(doc, "scroll", soon, { capture: true, passive: true });
      on(doc, "transitionend", soon, true);
      on(doc, "visibilitychange", soon);
      // Thanh bên vẽ lại danh sách bằng innerHTML: bắt ngay sau đó, trước khi màn hình kịp vẽ, nên kính không nháy.
      this.mut = new this.win.MutationObserver(() => this.sync());
      this.size = new this.win.ResizeObserver(soon);
      this.watch();
      this.sync();
    }
    watch() {
      const d = this.doc, attr = { attributes: true, attributeFilter: ["class", "style", "data-theme", "data-color", "data-look", "hidden"] };
      this.mut.observe(d.documentElement, attr); this.mut.observe(d.body, { ...attr, childList: true });
      for (const s of ["#app", "#menu", "#list", "#tiles", "#nav", ".tb-bar"]) {
        const el = d.querySelector(s);
        if (el) { this.mut.observe(el, { ...attr, childList: true }); this.size.observe(el); }
      }
      for (const s of [".foot", "#bar", ".nav", "form"]) { const el = d.querySelector(s); if (el) this.size.observe(el); }
    }
    soon() { if (!this.raf) this.raf = this.win.requestAnimationFrame(() => { this.raf = 0; this.sync(); }); }

    sync() {
      if (this.dead) return;
      const { doc, win } = this, b = doc.body, W = win.innerWidth, H = win.innerHeight;
      if (!b || !W || !H || doc.visibilityState === "hidden" || b.classList.contains("compact")) return;
      if (this.root.parentNode !== b) b.prepend(this.root);
      if (this.kind === "top") { const bar = doc.getElementById("bar"); if (bar) this.size.observe(bar); }
      const mode = doc.documentElement.dataset.theme === "light" ? "light" : "dark", at = this.at(W, H), dpr = win.devicePixelRatio || 1;
      const key = [W, H, dpr, at.x, at.y, at.W, at.H, glassPic, mode].join("|");
      let all = false;
      if (key !== this.key) {
        const p = Wall.get(glassPic, mode, () => this.soon());
        if (p) {
          // Nét hơn tấm ảnh gốc thì chỉ tốn bộ nhớ.
          paint(this, p, W, H, Math.min(dpr, Math.max(1, 1.25 * p.bmp.width / at.W)), at, mode);
          this.key = key; all = true;
          if (this.kind === "side" && typeof chromeSync === "function" && typeof S !== "undefined" && S) setTimeout(() => chromeSync(true), 0); // màu khung quanh trang theo ảnh; không vẽ lại danh sách tab, kẻo mất cú bấm đang dở
        }
      }
      if (!broken && this.key) this.place(mode, all);
      this.mut.takeRecords();
    }
    /// Trang này nằm ở đâu trong cửa sổ. Deskway chưa báo thì đoán; cửa sổ con thì tính từ chỗ thanh bên xin đặt.
    at(W, H) {
      const a = glassAt, name = this.doc.body.dataset.pop, z = (a && a.z) || 1;
      if (name) {
        const [X, Y, AW, AH] = a ? [a.x, a.y, a.W, a.H] : [0, 0, screen.availWidth, innerHeight];
        const top = (a && a.pops && a.pops["dw-top"]) || [document.body.classList.contains("right") ? 0 : innerWidth, 0];
        const r = typeof POPS !== "undefined" && POPS[name] && POPS[name].rect;
        if (this.kind === "top" || !r || !r.w) return { x: top[0], y: top[1], W: Math.max(AW, W), H: Math.max(AH, H) };
        const o = r.rel === "top" ? top : [X, Y];
        return { x: Math.max(0, Math.min(o[0] + r.x, AW - r.w)), y: Math.max(0, Math.min(o[1] + r.y, AH - r.h)), W: AW, H: AH };
      }
      if (a) return { x: a.x / z, y: a.y / z, W: a.W / z, H: a.H / z };
      return this.kind === "side" ? { x: 0, y: 0, W: W < 500 ? screen.availWidth : W, H } : { x: 264, y: 0, W: W + 264, H };
    }

    /// Mỗi thấu kính: một khung rỗng trong #lg (thư viện đo và vẽ theo nó) và một canvas đặt ngay dưới chữ của phần tử thật.
    place(mode, all) {
      const { doc } = this, seen = new Set(), dirty = [];
      for (const [sel, cfg, max, host] of PLAN[this.kind]) {
        let n = 0;
        for (const el of doc.querySelectorAll(sel)) {
          if (n >= max) break;
          const r = el.getBoundingClientRect();
          if (r.width < 8 || r.height < 8) continue;
          const key = sel + n++; seen.add(key);
          const style = doc.defaultView.getComputedStyle(el);
          const { glow, ...more } = cfg;
          const conf = JSON.stringify({ ...LENS, ...more, brightness: (glow || GLOW)[mode], cornerRadius: cornerOf(style) });
          let l = this.lenses.get(key);
          if (!l) {
            l = { box: doc.createElement("div"), cv: doc.createElement("canvas") };
            l.cv.className = "lg-lens";
            this.root.appendChild(l.box); this.lenses.set(key, l); l.fresh = true;
          }
          if (host === "under") this.under(l, el, r, style); else if (host) this.inList(l, el, r); else if (l.cv.parentNode !== el) {
            // Ô địa chỉ vừa dời từ thanh trên trang về (hay ngược lại) còn mang theo kính cỡ cũ của cửa sổ kia.
            for (const c of el.querySelectorAll(":scope > .lg-lens")) c.remove();
            el.prepend(l.cv);
          }
          if (!el.classList.contains("lg-on")) el.classList.add("lg-on");
          l.el = el;
          const pos = [r.left, r.top, r.width, r.height].map((x) => Math.round(x * 4) / 4).join();
          if (all || l.fresh || l.pos !== pos || l.conf !== conf) {
            l.fresh = false; l.pos = pos; l.conf = conf;
            l.box.style.cssText = `position:absolute;left:${r.left + PAD}px;top:${r.top + PAD}px;width:${r.width}px;height:${r.height}px`;
            l.box.dataset.config = conf;
            dirty.push(l);
          }
        }
      }
      for (const [k, l] of this.lenses) if (!seen.has(k)) this.drop(k, l);
      if (dirty.length) this.draw(dirty);
    }
    /// Kính của tab đang mở nằm trong danh sách, dưới chữ của mọi tab: cuộn theo danh sách mà không trễ nhịp nào, và trượt tới
    /// tab vừa chọn như một giọt nước.
    inList(l, el, r) {
      const list = el.closest("#list") || el.parentNode;
      if (!l.slab) { l.slab = this.doc.createElement("div"); l.slab.className = "lg-slab"; l.slab.appendChild(l.cv); }
      if (l.slab.parentNode !== list) list.appendChild(l.slab);
      const o = list.getBoundingClientRect(), x = r.left - o.left + list.scrollLeft, y = r.top - o.top + list.scrollTop;
      const at = `left:${x}px;top:${y}px;width:${r.width}px;height:${r.height}px`;
      if (l.at === at) return;
      const from = l.y, id = el.dataset.tab;
      l.at = at; l.slab.style.cssText = at;
      if (from != null && l.id !== id && from !== y && !calmly.matches) {
        const d = from - y, far = Math.min(.16, Math.abs(d) / 900);
        l.slab.animate([{ transform: `translateY(${d}px)` }, { transform: `translateY(${d * .35}px) scale(${1 - far * .35}, ${1 + far})`, offset: .45 }, { transform: "none" }],
          { duration: 260, easing: "cubic-bezier(.3, .9, .3, 1)" });
      }
      l.y = y; l.id = id;
    }
    /// Kính của menu, gợi ý, thẻ: một tấm đứng yên ngay dưới khung nội dung, cùng lớp với nó.
    under(l, el, r, style) {
      if (!l.slab) { l.slab = this.doc.createElement("div"); l.slab.className = "lg-slab lg-under"; l.slab.appendChild(l.cv); }
      if (l.slab.nextSibling !== el) el.before(l.slab);
      const at = `left:${r.left}px;top:${r.top}px;width:${r.width}px;height:${r.height}px;border-radius:${style.borderTopLeftRadius};z-index:${style.zIndex === "auto" ? 0 : style.zIndex}`;
      if (l.at !== at) { l.at = at; l.slab.style.cssText = at; }
    }
    drop(key, l) {
      // Ô địa chỉ dời sang thanh trên trang thì kính ở cửa sổ kia lo, không gỡ nhầm.
      if (l.el && (l.el.ownerDocument === this.doc || !panes.has(l.el.ownerDocument))) l.el.classList.remove("lg-on");
      if (this.glass) { this.glass.glassSet.delete(l.box); this.glass.glassCanvases.delete(l.box); this.glass._glassCache.delete(l.box); this.glass._glassLastSize.delete(l.box); }
      l.box.remove(); l.cv.remove(); if (l.slab) l.slab.remove();
      this.lenses.delete(key);
    }

    /// Mở WebGL khi cần vẽ. Không gọi LiquidGlass.init(): init chụp HTML và bật vòng lặp, hai thứ theme này không dùng.
    open() {
      if (this.glass) return this.glass;
      const probe = document.createElement("canvas").getContext("webgl");
      if (!probe) throw new Error("không có WebGL");
      const lose = probe.getExtension("WEBGL_lose_context"); if (lose) lose.loseContext();
      const g = this.glass = new window.LiquidGlassLib.LiquidGlass({ root: this.root });
      g._globalDirty = false;
      g.renderer.canvas.addEventListener("webglcontextlost", () => { if (this.glass === g) this.toCss(); });
      return g;
    }
    draw(dirty) {
      try {
        const g = this.open();
        for (const l of dirty) {
          g.glassSet.add(l.box); g.glassCanvases.set(l.box, l.cv);
          const w = l.box.offsetWidth, h = l.box.offsetHeight, s = l.size;
          if (!s || s.w !== w || s.h !== h || s.dpr !== this.win.devicePixelRatio) { g._updateGlassCanvasSize(l.box); l.size = { w, h, dpr: this.win.devicePixelRatio }; }
          g._glassDirty.add(l.box);
        }
        // Kính chỉ bẻ cong những gì đứng trước nó trong danh sách: menu đứng đầu nên thấy ảnh nền, không thấy kính khác.
        // Kính nào không đổi thì giữ hình cũ: báo cho thư viện là đã vẽ ở đúng chỗ đó.
        g._sortedChildren = [this.wall, ...[...this.lenses].sort((a, b) => b[0].startsWith("#menu") - a[0].startsWith("#menu")).map(([, l]) => l.box)];
        const o = this.root.getBoundingClientRect();
        for (const l of this.lenses.values()) if (!dirty.includes(l)) {
          const r = l.box.getBoundingClientRect();
          g._glassCache.set(l.box, { centerX: r.left - o.left + r.width / 2, centerY: r.top - o.top + r.height / 2 });
        }
        g._renderFrame();
        // Thư viện giữ ba khung hình cho mỗi cỡ kính từng vẽ, kéo cỡ cửa sổ là dồn mãi. Hình đã nằm ở canvas của kính: trả lại ngay.
        const R = g.renderer;
        for (const f of R.fboCache.values()) R._freeFBOSet(f);
        R.fboCache.clear(); R.activeFBOs = null;
        clearTimeout(this.idle);
        if (this.kind !== "side" && this.kind !== "top") this.idle = setTimeout(() => this.close(), IDLE_MS);
      } catch (e) { console.warn("Liquid Glass: dùng kính CSS.", e); this.toCss(); }
    }
    /// Trả lại WebGL. Hình kính đã vẽ nằm ở các canvas thường nên không mất.
    close() {
      clearTimeout(this.idle);
      const g = this.glass; if (!g) return;
      this.glass = null;
      const gl = g.renderer.gl;
      try { g.glassCanvases.clear(); g.destroy(); } catch (e) {}
      const lose = gl.getExtension("WEBGL_lose_context"); if (lose) lose.loseContext();
    }
    /// Hỏng WebGL: mọi trang về kính CSS, không thử lại cho tới lần mở sau.
    toCss() {
      broken = true;
      for (const p of new Set([this, ...panes.values()])) { p.close(); for (const [k, l] of p.lenses) p.drop(k, l); } // this: có thể hỏng ngay khi đang dựng
    }
    stop() {
      this.dead = true;
      this.mut.disconnect(); this.size.disconnect();
      for (const f of this.off) f();
      if (this.raf) this.win.cancelAnimationFrame(this.raf);
      for (const [k, l] of this.lenses) this.drop(k, l);
      this.close(); this.root.remove();
    }
  }

  const wants = (doc) => doc.body && (doc === document || /^dw-(top|menu|sug|card|perm)$/.test(doc.body.dataset.pop || ""));
  // Cửa sổ con đã đóng (thanh trên trang, gợi ý): trả lại kính của nó.
  const tidy = () => { for (const [d, p] of panes) if (!d.defaultView || p.win.closed) { p.stop(); panes.delete(d); } };
  const api = {
    start(doc) {
      tidy();
      if (!wants(doc)) return;
      if (!panes.has(doc)) panes.set(doc, new Pane(doc));
    },
    stop(doc) {
      for (const [d, p] of panes) if (doc === document || d === doc) { p.stop(); panes.delete(d); }
    },
    /// File ui/pics/<tên>.js gọi hàm này.
    pic: (name, b64) => Wall.got(name, b64),
    /// Đổi ảnh, đổi vị trí, mở cửa sổ con.
    moved() { tidy(); Wall.keep(glassPic); for (const p of panes.values()) p.soon(); },
    /// Màu khung quanh trang web: trung bình của ảnh ở gần mép cửa sổ. Chưa đo xong thì rỗng.
    frame() { const i = Wall.info(glassPic, document.documentElement.dataset.theme === "light" ? "light" : "dark"); return i ? i.frame : ""; },
    get state() { return { broken, panes: [...panes.values()].map((p) => ({ kind: p.kind, lenses: p.lenses.size, webgl: !!p.glass, at: p.key, held: p.glass ? p.glass.renderer.fboCache.size : 0 })), files: Wall.files, pics: Wall.state }; },
  };
  const go = () => {
    if (window.DwGlass !== api) return;
    api.start(document);
    // Cửa sổ con đã mở trước khi file này nạp xong (POPS nằm trong sidebar.js).
    if (typeof POPS !== "undefined") for (const k in POPS) { const d = POPS[k].doc; if (d && d.documentElement && d.documentElement.dataset.look === "glass") api.start(d); }
  };
  if (document.body && document.readyState !== "loading") queueMicrotask(go); else addEventListener("DOMContentLoaded", go, { once: true });
  return api;
})();
