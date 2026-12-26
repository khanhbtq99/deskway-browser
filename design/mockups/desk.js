// Mặt bàn: mỗi tab là một tờ (ảnh lưu sẵn, không phải trang đang chạy), đảo là một khoảng có nhãn, đảo con là một chồng.
const SW = 232, SH = 140;
function sheet(k, x, y, o = {}) {
  const t = Object.assign({}, T[k], o.data || {});
  const cls = ["sheet", o.on ? "on" : "", o.lift ? "lift" : "", o.dim ? "dim" : "", o.temp ? "t-" + t.temp : "", o.frost != null ? "fr" : ""].join(" ");
  const frost = o.frost != null ? `<div class="frost" style="opacity:${o.frost}"></div>` : "";
  const badge = o.temp ? tempBadge(t) : "";
  return `<div class="${cls}" style="left:${x}px;top:${y}px;${o.style || ""}"><div class="th"><img src="${t.img}" style="${o.frost ? `filter:saturate(${1 - o.frost * .9}) blur(${o.frost * 1.6}px)` : ""}">${frost}${badge}</div><div class="tt">${fav(t.d)}<span>${t.t}</span></div></div>`;
}
function tempBadge(t) {
  if (t.temp == "frozen") return `<span class="tb ice">${I("snowflake")}ngủ · 0 MB</span>`;
  if (t.temp == "hot") return `<span class="tb hot">${t.mb} MB</span>`;
  return `<span class="tb">${t.mb} MB</span>`;
}
function pile(k, x, y, n, o = {}) {
  return `<div class="pile" style="left:${x}px;top:${y}px">
    <div class="pl" style="transform:translate(10px,-10px)"></div><div class="pl" style="transform:translate(5px,-5px)"></div>
    ${sheet(k, 0, 0, o).replace('class="sheet', 'class="sheet inpile')}
    <span class="pn">${n}</span></div>`;
}
function desk(o = {}) {
  const s = (k, x, y, extra = {}) => k == o.hide ? "" : sheet(k, x, y, Object.assign({ on: k == (o.on || "vn"), dim: o.dim && k != o.focus, lift: k == o.lift, temp: o.temp, frost: o.temp && T[k].temp == "frozen" ? .75 : null }, extra, (o.over || {})[k] || {}));
  return `<div class="desk">
    <div class="dtop"><span class="dn">${I("briefcase")}Công việc</span><span class="dm">6 tab · 1 đảo · 1 đảo con</span><span class="sp"></span>${o.temp ? `<span class="dm">Đang giữ <b>424 MB</b> · 3 tab ngủ</span>` : ""}<span class="zoom">${I("minus")}<i>Mặt bàn</i>${I("plus")}</span></div>
    ${s("vn", 40, 64)}${s("gh", 300, 64)}${s("wx", 560, 64)}
    <div class="zone" style="left:28px;top:300px;width:812px;height:252px;--c:${ISL.color}"><span class="zl"><i style="background:${ISL.color}"></i>${ISL.name}<em>3 tab</em></span></div>
    ${s("wk", 52, 346)}${s("yt", 312, 346)}
    ${pile("hl", 580, 356, 1, { temp: o.temp, frost: o.temp ? .75 : null, dim: o.dim })}
    <span class="pcap" style="left:580px;top:534px"><i style="background:${ISL.child.color}"></i>${ISL.child.name}</span>
    ${o.drag ? o.drag : ""}
    <div class="hint">${I("mouse-pointer-2")}Bấm một tờ để mở · Kéo để xếp lại · Esc để về trang</div>
    ${o.cursor ? `<div class="cur" style="left:${o.cursor[0]}px;top:${o.cursor[1]}px"><svg width="22" height="22" viewBox="0 0 24 24"><path d="M4 3l16 7-7 2-2 7z" fill="#111" stroke="#fff" stroke-width="1.5" stroke-linejoin="round"/></svg></div>` : ""}
  </div>`;
}
