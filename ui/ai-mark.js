// Nút AI ở chân thanh bên và dấu trên tab AI đang điều khiển. File riêng để sidebar.js không phải biết tới AI.
// Chưa cài gói AI thì không có gì hiện ra.
"use strict";
(() => {
  const tell = (op, data) => window.deskway && deskway.send(JSON.stringify({ cmd: "ai", op, data }));
  const css = document.createElement("style");
  document.head.append(css);
  let btn = null, driven = null, open = false;
  const paint = () => {
    if (btn) { btn.style.color = open ? "var(--accent)" : ""; btn.title = driven ? T("AI đang làm. Bấm để đóng bảng AI và dừng") : T("Bảng AI (Ctrl+Shift+A)"); }
    // Tab AI đang điều khiển: vạch và nhãn màu nhấn. Dùng quy tắc CSS theo mã tab nên thanh bên vẽ lại vẫn còn.
    css.textContent = driven == null ? "" : `.tab[data-tab="${+driven}"]{box-shadow:inset 0 0 0 1.5px var(--accent)!important}.tab[data-tab="${+driven}"] .title::before{content:"AI";display:inline-block;margin-right:6px;padding:0 5px;border-radius:4px;background:var(--accent);color:var(--on-accent);font-size:11px;line-height:16px;font-weight:600}`;
  };
  window.__dwAi = {
    button(installed, on) {
      open = on;
      if (installed && !btn) {
        btn = document.createElement("button");
        btn.className = "ico"; btn.id = "ai-btn";
        btn.innerHTML = '<svg viewBox="0 0 24 24"><path d="M5 5h14v10h-8l-4 4v-4H5z"/><path d="M9 10h.01M12 10h.01M15 10h.01"/></svg>';
        btn.onclick = () => tell("toggle");
        const foot = document.querySelector(".foot");
        foot.insertBefore(btn, foot.querySelector('[data-act="desk"]'));
      } else if (!installed && btn) { btn.remove(); btn = null; }
      paint();
    },
    open(on) { open = on; paint(); },
    mark(tab) { driven = tab; paint(); },
  };
  tell("button");
})();
