// Ẩn phần tử trên trang (như Zap của Arc). Bấm vào phần tử để ẩn, Esc để xong.
// Script khởi đầu của Deskway gọi hàm này với `send` nằm trong closure (trang không đọc được) và
// giữ hàm bắt đầu trả về; Deskway kích hoạt bằng sự kiện "deskway-zap-start" khi người dùng chọn lệnh.
// Trang tự phát sự kiện đó thì chỉ hiện được khung chọn phần tử: selector chỉ tính từ cú bấm thật
// (isTrusted) và tiến trình chính chỉ nhận khi tab đang ở chế độ ẩn phần tử.
(function (send) {
  let active = false;
  function start() {
  if (active) return;
  active = true;
  const Z = 2147483647;
  const box = document.createElement("div");
  box.style.cssText = `position:fixed;pointer-events:none;z-index:${Z};background:rgba(124,92,255,.22);outline:2px solid #7c5cff;border-radius:3px;transition:all .05s`;
  const tip = document.createElement("div");
  tip.textContent = "Bấm vào phần tử để ẩn · Esc để xong";
  tip.style.cssText = `position:fixed;top:12px;left:50%;transform:translateX(-50%);z-index:${Z};background:#1e1e22;color:#fff;font:13px system-ui,sans-serif;padding:6px 12px;border-radius:8px;pointer-events:none;box-shadow:0 4px 16px rgba(0,0,0,.3)`;
  document.documentElement.append(box, tip);
  let cur = null;
  const okId = (s) => /^[A-Za-z][\w-]*$/.test(s) && !/\d{4,}/.test(s);
  function selector(el) {
    if (el.id && okId(el.id)) return "#" + el.id;
    const parts = [];
    while (el && el.nodeType === 1 && el !== document.body && el !== document.documentElement && parts.length < 5) {
      if (el.id && okId(el.id)) { parts.unshift("#" + el.id); break; }
      let p = el.tagName.toLowerCase();
      const cls = [...el.classList].filter((c) => /^[A-Za-z_][\w-]*$/.test(c) && c.length < 40).slice(0, 2);
      if (cls.length) p += "." + cls.join(".");
      const par = el.parentElement;
      if (par) {
        const same = [...par.children].filter((c) => c.tagName === el.tagName);
        if (same.length > 1) p += `:nth-of-type(${same.indexOf(el) + 1})`;
      }
      parts.unshift(p);
      el = par;
    }
    return parts.join(" > ");
  }
  function move(e) {
    if (!e.isTrusted) return;
    const el = e.target;
    if (el === box || el === tip || el === document.documentElement || el === document.body) return;
    cur = el;
    const r = el.getBoundingClientRect();
    Object.assign(box.style, { left: r.left + "px", top: r.top + "px", width: r.width + "px", height: r.height + "px" });
  }
  function stop(e) { e.preventDefault(); e.stopPropagation(); e.stopImmediatePropagation(); }
  function click(e) {
    if (!e.isTrusted) return;
    stop(e);
    if (!cur) return;
    const s = selector(cur);
    cur.style.setProperty("display", "none", "important");
    cur = null;
    box.style.width = box.style.height = "0";
    if (s) send("zap", JSON.stringify({ sel: s }));
  }
  function key(e) { if (e.isTrusted && e.key === "Escape") { stop(e); done(); } }
  const ev = [["mousemove", move], ["click", click], ["mousedown", stop], ["mouseup", stop], ["pointerdown", stop], ["keydown", key]];
  function done() {
    for (const [n, f] of ev) removeEventListener(n, f, true);
    box.remove(); tip.remove();
    active = false;
    send("zap", '{"done":1}');
  }
  for (const [n, f] of ev) addEventListener(n, f, true);
  }
  return start;
})
