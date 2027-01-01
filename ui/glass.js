// Theme "Liquid Glass": kính thật bằng thư viện LiquidGlass (ui/liquidglass.js, WebGL), chỉ được nạp khi chọn theme này.
//
// Kính bẻ cong cái gì: thanh bên, trang tab mới và Cài đặt là những trang riêng, không đọc được hình của trang web đang mở.
// Nên mỗi trang tự vẽ một hình nền theo màu không gian (paint), và các thấu kính bẻ cong hình nền đó.
//
// Dùng thư viện thế nào: thư viện chụp lại HTML quanh kính và chạy một vòng requestAnimationFrame không nghỉ. Cả hai đều
// không hợp với thanh bên (danh sách tab đổi liên tục, máy để yên thì phải nghỉ), nên ở đây thấu kính là các khung rỗng nằm trong
// một lớp riêng chỉ có hình nền, và chỉ vẽ lại khi có gì đổi (draw). Không có vòng lặp nào chạy lúc đứng yên. Chữ nằm
// trên kính, không bao giờ đi qua WebGL.
//
// Không có WebGL, mất ngữ cảnh WebGL hay thư viện lỗi: gỡ thấu kính, kính CSS trong glass*.css thay chỗ ngay.
"use strict";
window.DwGlass = (() => {
  const PAD = 24;            // hình nền rộng hơn trang từng này mỗi phía, để thấu kính sát mép không khúc xạ ra ngoài
  const HALO = 20;           // phần viền thư viện vẽ thêm quanh kính (SHADOW_PAD trong thư viện)
  const IDLE_MS = 15000;     // trang không phải thanh bên: vẽ xong từng này lâu thì trả lại WebGL, hình kính vẫn còn
  const calmly = matchMedia("(prefers-reduced-motion: reduce)");
  const panes = new Map();   // document -> Pane
  let broken = false;        // WebGL không dùng được: từ giờ chỉ còn kính CSS

  const css = (el, name) => el.ownerDocument.defaultView.getComputedStyle(el).getPropertyValue(name).trim();
  const rgb = (s) => {
    const h = /^#([0-9a-f]{6})$/i.exec(s);
    if (h) return [0, 2, 4].map((i) => parseInt(h[1].slice(i, i + 2), 16));
    const m = /rgba?\(([^)]+)\)/.exec(s);
    return m ? m[1].split(/[ ,/]+/).slice(0, 3).map(Number) : null;
  };
  const mix = (a, b, k) => a.map((x, i) => Math.round(x + (b[i] - x) * k));
  const col = (c, a = 1) => `rgba(${c[0]}, ${c[1]}, ${c[2]}, ${a})`;
  // Cài đặt, Thư viện không biết màu không gian: lấy màu thanh bên vừa gửi cho trang tab mới.
  const spaceColor = () => { try { return rgb(JSON.parse(localStorage.getItem("dw.nt") || "{}").tint || ""); } catch (e) { return null; } };

  // ---------------- Hình nền: những nếp lụa chéo, mép trên rõ, dưới mép tan dần ----------------
  // Mỗi nếp: [cao độ ở mép trái, độ dốc, biên độ, nhịp, pha, độ sâu, đậm, tông]. Đơn vị là chiều cao trang, nên đổi độ rộng
  // thanh bên thì hình không chạy. Nếp tập trung ở trên và dưới, nơi có thấu kính; giữa trang để lặng cho dễ đọc.
  const SIDE = [
    [.02, -.10, .030, .9, .10, .20, .9, 0], [.145, .30, .028, 1.1, .55, .26, 1, 1], [.40, .42, .040, .8, .20, .42, .55, 0],
    [.80, .36, .034, 1.0, .75, .30, .8, 1], [1.02, .30, .024, 1.3, .35, .22, 1, 0]];
  const WIDE = [
    [.10, .16, .060, .42, .05, .34, .8, 0], [.46, .22, .075, .36, .42, .46, 1, 1], [.84, .20, .060, .40, .78, .42, .9, 0], [1.14, .22, .050, .5, .2, .36, 1, 1]];
  const strip = document.createElement("canvas");
  function paint(pane, W, H, scale, base, c, light) {
    const cv = pane.wall, w = W + PAD * 2, h = H + PAD * 2;
    cv.width = Math.round(w * scale); cv.height = Math.round(h * scale);
    const g = cv.getContext("2d");
    g.setTransform(scale, 0, 0, scale, PAD * scale, PAD * scale);
    g.fillStyle = col(base); g.fillRect(-PAD, -PAD, w, h);
    // Hai tông: màu không gian, và chính nó ngả xám xanh (màu lạnh) hay ngả cát (màu ấm; pha xám xanh vào cam, đỏ thì thành
    // xám đục). Không pha sang sắc khác để nền không thành cầu vồng.
    const warm = c[0] > c[2] + 30 && c[0] > c[1];
    const slate = warm ? (light ? [222, 168, 120] : [190, 150, 124]) : light ? [120, 140, 176] : [132, 152, 190];
    const tones = [mix(c, slate, .15), mix(c, slate, .6)];
    // Bảng tối: xanh ngọc, vàng sáng hơn tím nhiều. Hạ về cùng độ sáng để chữ trắng trên kính rõ như nhau ở mọi không gian.
    if (!light) for (let i = 0; i < 2; i++) { const Y = .3 * tones[i][0] + .59 * tones[i][1] + .11 * tones[i][2]; if (Y > 138) tones[i] = mix([0, 0, 0], tones[i], 138 / Y); }
    const U = Math.max(H, 480);
    for (const [y0, dy, amp, f, ph, deep, k, t] of pane.kind === "side" ? SIDE : WIDE) {
      const y = (x) => U * (y0 - dy * (x / U) + amp * Math.sin(6.283 * (f * x / U + ph)));
      const tone = light ? mix([255, 255, 255], tones[t], .60) : tones[t], top = k * (light ? .60 : pane.kind === "side" ? .30 : .42) * (pane.kind === "page" ? .6 : 1); // Cài đặt nhiều chữ nên nền nhạt hơn
      // Mỗi cột một điểm ảnh, đặt trên lưới điểm ảnh thật: không hở cũng không chồng, nên không thành sọc.
      strip.width = 1; strip.height = 128;
      const sg = strip.getContext("2d"), grad = sg.createLinearGradient(0, 0, 0, 128);
      for (const [o, a] of [[0, 1], [.18, .62], [.45, .25], [1, 0]]) grad.addColorStop(o, col(tone, top * a));
      sg.fillStyle = grad; sg.fillRect(0, 0, 1, 128);
      g.setTransform(1, 0, 0, 1, 0, 0);
      for (let i = 0; i < cv.width; i++) g.drawImage(strip, 0, 0, 1, 128, i, (y(i / scale - PAD) + PAD) * scale, 1, deep * U * scale);
      g.setTransform(scale, 0, 0, scale, PAD * scale, PAD * scale);
      g.beginPath();
      for (let x = -PAD; x <= W + PAD; x += 6) g.lineTo(x, y(x));
      g.strokeStyle = light ? `rgba(255, 255, 255, ${.9 * k})` : `rgba(255, 255, 255, ${.15 * k})`;
      g.lineWidth = 1.5; g.stroke();
    }
    // Mép sát trang web tan hẳn vào màu khung, để thanh bên và khung quanh trang vẫn liền một mặt.
    if (pane.kind === "side" && !pane.full) {
      const right = pane.doc.body.classList.contains("right");
      const f = right ? g.createLinearGradient(0, 0, 44, 0) : g.createLinearGradient(W, 0, W - 44, 0);
      f.addColorStop(0, col(base, 1)); f.addColorStop(.18, col(base, 1)); f.addColorStop(1, col(base, 0));
      g.fillStyle = f; g.fillRect(right ? -PAD : W - 44, -PAD, 44 + PAD, h);
    }
  }

  // ---------------- Thấu kính ở đâu, hình dạng thế nào ----------------
  const LENS = { blurAmount: .35, refraction: .9, chromAberration: .05, edgeHighlight: .25, specular: 0, fresnel: 1, zRadius: 14, shadowOpacity: .16, shadowSpread: 5, shadowOffsetY: 1, saturation: .05 };
  const tabLens = { zRadius: 11, shadowSpread: 4, shadowOpacity: .2, brightness: .10 };
  const PLAN = {
    side: [
      ["#bar", { zRadius: 15, brightness: .05 }, 1],
      [".pin, .pn", { zRadius: 12, shadowSpread: 3, shadowOpacity: .12 }, 16],
      [".tab.active", tabLens, 1, "list"],
      [".foot", { zRadius: 15, brightness: .05 }, 1],
    ],
    top: [["#bar", { zRadius: 13, brightness: .05 }, 1]],
    newtab: [["form", { zRadius: 20, refraction: 1.1, brightness: .05 }, 1], [".tile i", { zRadius: 16 }, 12]],
    page: [[".nav", { zRadius: 16, refraction: 1, blurAmount: .5, shadowSpread: 9, edgeHighlight: .15 }, 1], ["#nav a.on", { zRadius: 11, brightness: .12 }, 1]],
  };

  class Pane {
    constructor(doc) {
      this.doc = doc; this.win = doc.defaultView;
      this.kind = doc.body.dataset.pop === "dw-top" ? "top" : doc.getElementById("app") ? "side" : doc.getElementById("tiles") ? "newtab" : "page";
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
      const d = this.doc, attr = { attributes: true, attributeFilter: ["class", "style", "data-theme", "data-color", "data-look"] };
      this.mut.observe(d.documentElement, attr); this.mut.observe(d.body, { ...attr, childList: true });
      for (const s of ["#app", "#pinned", "#list", "#tiles", "#nav", ".tb-bar"]) {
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
      const light = doc.documentElement.dataset.theme === "light";
      this.full = b.classList.contains("desk") || b.classList.contains("centerbar");
      const base = rgb(win.getComputedStyle(b).backgroundColor + "") || [0, 0, 0];
      const solid = this.full && b.classList.contains("centerbar") ? rgb(css(doc.documentElement, "--bg")) || base : base;
      const tint = rgb(css(doc.getElementById("app") || (b.dataset.color ? b : doc.documentElement), "--c")) || rgb(css(doc.documentElement, "--wall")) || spaceColor() || [110, 130, 180];
      const dpr = win.devicePixelRatio || 1;
      // Hình nền mềm nên trang rộng không cần đủ nét: 1 điểm ảnh CSS là đủ, đỡ bộ nhớ.
      const scale = this.kind === "side" && !this.full ? Math.min(dpr, 1.5) : 1;
      const key = [W, H, dpr, solid, tint, light, this.full, b.classList.contains("right")].join("|");
      let all = false;
      if (key !== this.key) { this.key = key; paint(this, W, H, scale, solid, tint, light); all = true; }
      if (!broken) this.place(light, all);
      this.mut.takeRecords();
    }

    /// Mỗi thấu kính: một khung rỗng trong #lg (thư viện đo và vẽ theo nó) và một canvas đặt ngay dưới chữ của phần tử thật.
    place(light, all) {
      const { doc } = this, seen = new Set(), dirty = [];
      for (const [sel, cfg, max, host] of PLAN[this.kind]) {
        let n = 0;
        for (const el of doc.querySelectorAll(sel)) {
          if (n >= max) break;
          const r = el.getBoundingClientRect();
          if (r.width < 8 || r.height < 8) continue;
          const key = sel + n++; seen.add(key);
          const style = doc.defaultView.getComputedStyle(el);
          const conf = JSON.stringify({ ...LENS, ...cfg, ...(light ? {} : { edgeHighlight: cfg.edgeHighlight ? cfg.edgeHighlight * 1.2 : .5, shadowOpacity: .32, brightness: (cfg.brightness || 0) + .18 }),
            cornerRadius: parseFloat(style.borderTopLeftRadius) || 10 });
          let l = this.lenses.get(key);
          if (!l) {
            l = { box: doc.createElement("div"), cv: doc.createElement("canvas") };
            l.cv.className = "lg-lens";
            this.root.appendChild(l.box); this.lenses.set(key, l); l.fresh = true;
          }
          if (host) this.inList(l, el, r); else if (l.cv.parentNode !== el) el.prepend(l.cv);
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
        // Kính nào không đổi thì giữ hình cũ: báo cho thư viện là đã vẽ ở đúng chỗ đó.
        g._sortedChildren = [this.wall, ...[...this.lenses.values()].map((l) => l.box)];
        const o = this.root.getBoundingClientRect();
        for (const l of this.lenses.values()) if (!dirty.includes(l)) {
          const r = l.box.getBoundingClientRect();
          g._glassCache.set(l.box, { centerX: r.left - o.left + r.width / 2, centerY: r.top - o.top + r.height / 2 });
        }
        g._renderFrame();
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

  const wants = (doc) => doc.body && (doc === document || doc.body.dataset.pop === "dw-top");
  const api = {
    start(doc) {
      for (const [d, p] of panes) if (!d.defaultView) { p.stop(); panes.delete(d); } // cửa sổ con đã đóng
      if (!wants(doc)) return;
      if (!panes.has(doc)) panes.set(doc, new Pane(doc));
    },
    stop(doc) {
      for (const [d, p] of panes) if (doc === document || d === doc) { p.stop(); panes.delete(d); }
    },
    get state() { return { broken, panes: [...panes.values()].map((p) => ({ kind: p.kind, lenses: p.lenses.size, webgl: !!p.glass })) }; },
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
