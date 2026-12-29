// Chế độ đọc của Deskway: tìm khối bài viết chính, hiện chữ sạch trong một lớp phủ (Shadow DOM, không đụng CSS trang).
// Bấm lại "Chế độ đọc" hoặc Esc để thoát. Không gửi gì ra ngoài.
(() => {
  const old = document.getElementById("__dwReader");
  if (old) { old.remove(); document.documentElement.style.overflow = old.dataset.ov || ""; return; }
  const bad = /comment|footer|header|nav|menu|sidebar|related|share|social|promo|advert|banner|cookie|subscribe|popup|modal|infobox|hatnote|metadata|noprint|ambox/i;
  const score = (el) => {
    let s = 0;
    // Wikipedia (Parsoid) bọc mỗi mục trong <section> lồng nhau: đoạn văn nằm ở
    // section > section > p. Chỉ đếm một cấp thì một mục dài ở giữa bài thắng cả
    // khối bài và phần giới thiệu trước mục đầu tiên bị bỏ mất.
    for (const p of el.querySelectorAll(":scope > p, :scope > div > p, :scope > section > p, :scope > section > section > p, :scope > section > section > section > p")) {
      const n = p.innerText.trim().length;
      if (n > 40) s += n + 30;
    }
    if (bad.test((el.className || "") + " " + (el.id || ""))) s *= 0.3;
    if (el.tagName === "ARTICLE" || el.getAttribute("role") === "main" || el.tagName === "MAIN") s *= 1.4;
    return s;
  };
  let best = null, top = 0;
  for (const el of document.querySelectorAll("article, main, [role=main], section, div")) {
    const s = score(el);
    if (s > top) { top = s; best = el; }
  }
  if (!best || top < 300) { alert("Trang này không có bài viết để đọc."); return; }
  const clone = best.cloneNode(true);
  // Khối thắng vẫn có thể là một mục ở giữa bài: giữ các đoạn văn nằm ngay trước
  // nó trong cùng khối cha (phần giới thiệu trước tiêu đề đầu tiên). Đi ngược từ
  // khối thắng, dừng khi gặp khối có tiêu đề; bỏ qua khối phụ nhỏ như hộp thông tin.
  const lead = [];
  for (let s = best.previousElementSibling; s && lead.length < 6; s = s.previousElementSibling) {
    if (bad.test((s.className || "") + " " + (s.id || ""))) continue;
    if (s.querySelector("h1, h2, h3, h4, h5, h6")) break;
    const ps = [...s.querySelectorAll("p")].filter((p) => p.innerText.trim().length > 40);
    if (s.tagName === "P" && s.innerText.trim().length > 40) ps.unshift(s);
    if (ps.length) lead.unshift(...ps.slice(0, 6 - lead.length).map((p) => p.cloneNode(true)));
  }
  if (lead.length) clone.prepend(...lead);
  clone.querySelectorAll("script, style, noscript, iframe, form, button, input, select, textarea, svg, aside, nav, footer, [aria-hidden=true]").forEach((e) => e.remove());
  clone.querySelectorAll("*").forEach((e) => {
    if (bad.test((e.className || "") + " " + (e.id || "")) && e.innerText.length < 400) { e.remove(); return; }
    for (const a of [...e.attributes]) if (!["href", "src", "alt", "srcset"].includes(a.name)) e.removeAttribute(a.name);
  });
  clone.querySelectorAll("img").forEach((i) => { if (i.dataset && !i.getAttribute("src")) i.remove(); });
  const title = (document.querySelector("h1")?.innerText || document.title || "").trim();
  const host = document.createElement("div");
  host.id = "__dwReader";
  host.dataset.ov = document.documentElement.style.overflow;
  Object.assign(host.style, { position: "fixed", inset: "0", zIndex: "2147483647", overflow: "auto" });
  const root = host.attachShadow({ mode: "open" });
  const dark = matchMedia("(prefers-color-scheme: dark)").matches;
  root.innerHTML = `<style>
    :host { all: initial; }
    .w { min-height: 100%; background: ${dark ? "#151517" : "#f6f4ef"}; color: ${dark ? "#e8e8ea" : "#1d1d1f"}; }
    .a { max-width: 680px; margin: 0 auto; padding: 56px 24px 96px; font: 19px/1.7 Cambria, "Times New Roman", serif; }
    h1.t { font: 600 32px/1.25 "Segoe UI", system-ui, sans-serif; margin: 0 0 8px; }
    .s { font: 13px "Segoe UI", system-ui, sans-serif; opacity: .6; margin-bottom: 32px; }
    img, video { max-width: 100%; height: auto; border-radius: 6px; }
    a { color: inherit; }
    h1, h2, h3 { font-family: "Segoe UI", system-ui, sans-serif; line-height: 1.3; }
    figure { margin: 24px 0; } figcaption { font-size: 14px; opacity: .7; }
    .x { position: fixed; top: 14px; right: 18px; font: 14px "Segoe UI", sans-serif; padding: 6px 12px; border-radius: 8px; border: 1px solid ${dark ? "#333" : "#d8d4cc"}; background: transparent; color: inherit; cursor: pointer; }
  </style><div class="w"><button class="x">Thoát chế độ đọc (Esc)</button><div class="a"><h1 class="t"></h1><div class="s"></div></div></div>`;
  root.querySelector(".t").textContent = title;
  root.querySelector(".s").textContent = location.hostname.replace(/^www\./, "");
  if (clone.querySelector("h1")) clone.querySelector("h1").remove();
  root.querySelector(".a").appendChild(clone);
  const close = () => { host.remove(); document.documentElement.style.overflow = host.dataset.ov || ""; removeEventListener("keydown", esc, true); };
  const esc = (e) => { if (e.key === "Escape") { e.stopPropagation(); close(); } };
  root.querySelector(".x").addEventListener("click", close);
  addEventListener("keydown", esc, true);
  document.documentElement.style.overflow = "hidden";
  document.documentElement.appendChild(host);
})();
