// Deskway: chặn quảng cáo YouTube và SponsorBlock.
// Chạy trong trang YouTube ngay khi tạo ngữ cảnh JavaScript, trước mọi mã của YouTube.
// Biến __DW_CFG được vỏ Rust chèn vào trước đoạn mã này.
(function () {
  "use strict";
  if (window.__dwYT) return;
  const CFG = (typeof __DW_CFG === "object" && __DW_CFG) || { adblock: true, sponsorblock: true, categories: ["sponsor", "selfpromo", "interaction"] };
  const stats = (window.__dwYT = { pruned: 0, skipped: 0, hidden: 0, sbSkipped: 0, sbSegments: 0 });
  const log = (...a) => { try { console.log("[deskway-yt]", ...a); } catch (e) {} };

  // ---------------- 1. Bỏ quảng cáo khỏi dữ liệu trình phát ----------------
  // YouTube gửi danh sách quảng cáo trong playerResponse (adPlacements, playerAds, adSlots).
  // Xoá chúng trước khi trình phát đọc thì video phát thẳng, không có quảng cáo trước/giữa.
  const AD_KEYS = ["adPlacements", "playerAds", "adSlots", "adBreakHeartbeatParams", "adBreakParams"];
  function prune(obj, depth) {
    if (!obj || typeof obj !== "object" || depth > 6) return obj;
    let hit = false;
    for (const k of AD_KEYS) {
      if (k in obj) { try { delete obj[k]; hit = true; } catch (e) {} }
    }
    if (obj.playerResponse) prune(obj.playerResponse, depth + 1);
    if (obj.response) prune(obj.response, depth + 1);
    if (Array.isArray(obj)) for (const x of obj) prune(x, depth + 1);
    if (hit) { stats.pruned++; log("pruned ad data", stats.pruned); }
    return obj;
  }

  if (CFG.adblock) {
    // ytInitialPlayerResponse được gán thẳng trong HTML của trang xem video.
    for (const name of ["ytInitialPlayerResponse", "ytInitialData"]) {
      let value;
      try {
        Object.defineProperty(window, name, {
          configurable: true,
          get() { return value; },
          set(v) { value = prune(v, 0); },
        });
      } catch (e) {}
    }
    // Phản hồi JSON từ API nội bộ (chuyển video không tải lại trang).
    const origParse = JSON.parse;
    JSON.parse = function (text, reviver) {
      const v = origParse.call(this, text, reviver);
      if (v && typeof v === "object" && (v.adPlacements || v.playerAds || v.adSlots || (v.playerResponse && v.playerResponse.adPlacements))) prune(v, 0);
      return v;
    };
    const origJson = Response.prototype.json;
    Response.prototype.json = function () {
      return origJson.call(this).then((v) => {
        try { if (/\/youtubei\/v1\/(player|next|browse|search)/.test(this.url)) prune(v, 0); } catch (e) {}
        return v;
      });
    };
    const origFetch = window.fetch;
    window.fetch = function (input, init) {
      const url = typeof input === "string" ? input : (input && input.url) || "";
      // Chặn yêu cầu riêng cho quảng cáo.
      if (/\/(api\/stats\/ads|pagead\/|youtubei\/v1\/player\/ad_break|ptracking)/.test(url)) {
        return Promise.resolve(new Response("{}", { status: 200, headers: { "content-type": "application/json" } }));
      }
      return origFetch.apply(this, arguments).then((res) => {
        if (!/\/youtubei\/v1\/player(\?|$)/.test(url)) return res;
        return res.clone().text().then((t) => {
          try {
            const v = origParse(t);
            prune(v, 0);
            return new Response(JSON.stringify(v), { status: res.status, statusText: res.statusText, headers: res.headers });
          } catch (e) { return res; }
        });
      });
    };
  }

  // ---------------- 2. Ẩn khung quảng cáo trên trang ----------------
  const CSS = `
    #masthead-ad, ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer, ytd-banner-promo-renderer,
    ytd-statement-banner-renderer, ytd-promoted-sparkles-web-renderer, ytd-promoted-video-renderer,
    ytd-display-ad-renderer, ytd-compact-promoted-video-renderer, ytd-player-legacy-desktop-watch-ads-renderer,
    #player-ads, .ytd-merch-shelf-renderer, ytd-merch-shelf-renderer, ytd-action-companion-ad-renderer,
    ytd-engagement-panel-section-list-renderer[target-id="engagement-panel-ads"],
    ytd-rich-item-renderer:has(ytd-ad-slot-renderer), ytd-rich-section-renderer:has(ytd-statement-banner-renderer),
    .ytp-ad-overlay-container, .ytp-ad-text-overlay, .ytp-featured-product, ytm-promoted-sparkles-web-renderer,
    ad-slot-renderer, ytm-companion-ad-renderer, .ytd-mealbar-promo-renderer,
    tp-yt-paper-dialog:has(ytd-enforcement-message-view-model), ytd-enforcement-message-view-model
    { display: none !important; }
    .dw-sb-bar { position: absolute; top: 0; height: 100%; pointer-events: none; z-index: 40; border-radius: 1px; }
    .dw-sb-toast { position: absolute; right: 16px; bottom: 64px; z-index: 70; padding: 8px 12px; border-radius: 10px;
      background: rgba(20,20,28,.88); color: #fff; font: 500 13px/1.3 "Segoe UI", Roboto, sans-serif; display: flex; gap: 10px; align-items: center;
      box-shadow: 0 6px 20px rgba(0,0,0,.35); transition: opacity .2s; }
    .dw-sb-toast button { all: unset; cursor: pointer; color: #b4a7ff; font-weight: 600; }
  `;
  function addStyle() {
    try {
      const s = new CSSStyleSheet();
      s.replaceSync(CSS);
      document.adoptedStyleSheets = [...document.adoptedStyleSheets, s];
    } catch (e) {
      const st = document.createElement("style");
      st.textContent = CSS;
      (document.head || document.documentElement).appendChild(st);
    }
  }
  if (CFG.adblock || CFG.sponsorblock) {
    if (document.documentElement) addStyle();
    else document.addEventListener("readystatechange", addStyle, { once: true });
  }

  // ---------------- 3. Lưới an toàn: nếu quảng cáo video vẫn lọt thì tắt tiếng và tua hết ----------------
  function player() { return document.querySelector("#movie_player, .html5-video-player"); }
  function video() { return document.querySelector("#movie_player video, .html5-video-player video"); }
  function adGuard() {
    const p = player(), v = video();
    if (!p || !v) return;
    if (p.classList.contains("ad-showing") || p.classList.contains("ad-interrupting")) {
      const skip = document.querySelector(".ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button-slot button");
      if (skip) skip.click();
      // Bấm bỏ qua xong thì không tua nữa, kẻo tua nhầm video chính.
      const still = !skip && (p.classList.contains("ad-showing") || p.classList.contains("ad-interrupting"));
      if (still && v.duration && isFinite(v.duration)) {
        v.muted = true;
        v.playbackRate = 16;
        v.currentTime = Math.max(0, v.duration - 0.1);
      }
      if (!adGuard.inAd) { stats.skipped++; log("ad skipped", stats); }
      adGuard.inAd = true;
    } else if (adGuard.inAd) {
      adGuard.inAd = false;
      v.muted = false;
      v.playbackRate = 1;
    }
  }

  // ---------------- 4. SponsorBlock ----------------
  // Dữ liệu cộng đồng từ sponsor.ajay.app. Gửi 4 ký tự đầu của mã băm SHA-256 mã video,
  // không gửi mã video thật, như tiện ích SponsorBlock.
  const SB_COLORS = { sponsor: "#00d400", selfpromo: "#ffff00", interaction: "#cc00ff", intro: "#00ffff", outro: "#0202ed", preview: "#008fd6", music_offtopic: "#ff9900", filler: "#7300ff" };
  const SB_NAMES = { sponsor: "tài trợ", selfpromo: "tự quảng cáo", interaction: "kêu gọi đăng ký", intro: "mở đầu", outro: "kết thúc", preview: "xem trước", music_offtopic: "đoạn không phải nhạc", filler: "lan man" };
  let sb = { id: null, segments: [], done: new Set(), loading: false };

  function videoId() {
    const u = new URL(location.href);
    if (u.pathname === "/watch") return u.searchParams.get("v");
    const m = u.pathname.match(/^\/(shorts|live|embed)\/([\w-]{11})/);
    return m ? m[2] : null;
  }

  async function sha256Prefix(text) {
    const buf = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
    return Array.from(new Uint8Array(buf)).map((b) => b.toString(16).padStart(2, "0")).join("").slice(0, 4);
  }

  async function loadSegments(id) {
    sb = { id, segments: [], done: new Set(), loading: true };
    try {
      const cats = encodeURIComponent(JSON.stringify(CFG.categories || ["sponsor"]));
      const prefix = await sha256Prefix(id);
      const res = await fetch(`https://sponsor.ajay.app/api/skipSegments/${prefix}?categories=${cats}&actionTypes=${encodeURIComponent('["skip","mute"]')}`, { credentials: "omit" });
      if (sb.id !== id) return;
      if (res.status === 404) { sb.loading = false; log("sponsorblock: no segments", id); return; }
      const all = await res.json();
      const mine = (all.find((x) => x.videoID === id) || { segments: [] }).segments;
      sb.segments = mine.map((s) => ({ start: s.segment[0], end: s.segment[1], cat: s.category, uuid: s.UUID, action: s.actionType }))
        .filter((s) => s.end - s.start > 0.5)
        .sort((a, b) => a.start - b.start);
      stats.sbSegments = sb.segments.length;
      log("sponsorblock: segments", id, JSON.stringify(sb.segments.map((s) => [s.cat, Math.round(s.start), Math.round(s.end)])));
      drawBars();
      // Tự kiểm tra: tua tới ngay trước đoạn đầu tiên để xem có bỏ qua được không.
      if (CFG.selftest && sb.segments.length) { const v = video(); if (v) { v.currentTime = Math.max(0, sb.segments[0].start - 3); v.play && v.play(); } }
    } catch (e) {
      log("sponsorblock: error", String(e));
    }
    sb.loading = false;
  }

  function drawBars() {
    const bar = document.querySelector(".ytp-progress-bar");
    const v = video();
    if (!bar || !v || !v.duration) return;
    bar.querySelectorAll(".dw-sb-bar").forEach((e) => e.remove());
    for (const s of sb.segments) {
      const d = document.createElement("div");
      d.className = "dw-sb-bar";
      d.style.left = (s.start / v.duration) * 100 + "%";
      d.style.width = Math.max(0.3, ((s.end - s.start) / v.duration) * 100) + "%";
      d.style.background = SB_COLORS[s.cat] || "#00d400";
      bar.appendChild(d);
    }
  }

  let toastTimer = 0;
  function toast(seg) {
    const p = player();
    if (!p) return;
    let t = p.querySelector(".dw-sb-toast");
    if (!t) {
      t = document.createElement("div");
      t.className = "dw-sb-toast";
      const label = document.createElement("span");
      const undo = document.createElement("button");
      undo.textContent = "Xem lại";
      undo.addEventListener("click", (e) => {
        e.stopPropagation();
        const v = video();
        if (v && t.dataset.start) { sb.done.add(t.dataset.uuid + ":undo"); v.currentTime = +t.dataset.start; }
        t.style.opacity = "0";
      });
      t.append(label, undo);
      p.appendChild(t);
    }
    t.firstChild.textContent = `Đã bỏ qua đoạn ${SB_NAMES[seg.cat] || seg.cat} (${Math.round(seg.end - seg.start)} giây)`;
    t.dataset.start = seg.start;
    t.dataset.uuid = seg.uuid;
    t.style.opacity = "1";
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { t.style.opacity = "0"; }, 4000);
  }

  function sbTick() {
    const v = video();
    if (!v || !sb.segments.length) return;
    const p = player();
    if (p && p.classList.contains("ad-showing")) return;
    const t = v.currentTime;
    for (const s of sb.segments) {
      if (t >= s.start && t < s.end - 0.3 && !sb.done.has(s.uuid) && !sb.done.has(s.uuid + ":undo")) {
        sb.done.add(s.uuid);
        if (s.action === "mute") { v.muted = true; setTimeout(() => (v.muted = false), (s.end - t) * 1000); }
        else v.currentTime = s.end;
        stats.sbSkipped++;
        log("sponsorblock: skipped", s.cat, Math.round(s.start), "→", Math.round(s.end));
        toast(s);
        // Báo cho SponsorBlock biết đoạn đã được bỏ qua (giúp xếp hạng đoạn), như tiện ích gốc.
        try { fetch(`https://sponsor.ajay.app/api/viewedVideoSponsorTime?UUID=${encodeURIComponent(s.uuid)}`, { method: "POST", credentials: "omit" }); } catch (e) {}
      }
    }
  }

  function tick() {
    if (CFG.adblock) adGuard();
    if (CFG.sponsorblock) {
      const id = videoId();
      if (id && id !== sb.id && !sb.loading) loadSegments(id);
      if (!id) sb = { id: null, segments: [], done: new Set(), loading: false };
      if (sb.segments.length && !document.querySelector(".dw-sb-bar")) drawBars();
      sbTick();
    }
  }
  // Kiểm tra 4 lần mỗi giây: đủ nhanh để bỏ qua đúng chỗ, gần như không tốn CPU.
  setInterval(tick, 250);
  if (CFG.selftest) setInterval(() => {
    const v = video(), p = player();
    log("state", JSON.stringify({ t: v ? Math.round(v.currentTime) : null, paused: v ? v.paused : null, ad: p ? p.classList.contains("ad-showing") : null, stats }));
  }, 5000);
  document.addEventListener("yt-navigate-finish", () => { sb.id = null; tick(); });
  log("loaded", JSON.stringify(CFG));
})();
