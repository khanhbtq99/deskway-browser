// Khung dùng chung cho các ý D, E, F (bản vẽ thử theo nét hướng A).
const T = {
  vn: { t: "Báo VnExpress, báo tiếng Việt nhiều người xem nhất", d: "vnexpress.net", img: "pages/vnexpress.png", temp: "hot", mb: 186, used: "đang xem" },
  gh: { t: "GitHub: khanhbtq99/deskway-browser", d: "github.com", img: "pages/github.png", temp: "warm", mb: 142, used: "6 phút trước" },
  wk: { t: "Hà Nội – Wikipedia tiếng Việt", d: "vi.wikipedia.org", img: "pages/wiki.png", temp: "cool", mb: 96, used: "22 phút trước" },
  yt: { t: "YouTube", d: "youtube.com", img: "pages/youtube.png", temp: "frozen", mb: 0, used: "ngủ 35 phút" },
  hl: { t: "Vịnh Hạ Long – Wikipedia", d: "vi.wikipedia.org", img: "pages/halong.png", temp: "frozen", mb: 0, used: "ngủ 1 giờ" },
  wx: { t: "Thời tiết Hà Nội 10 ngày tới", d: "timeanddate.com", img: "pages/weather.png", temp: "frozen", mb: 0, used: "ngủ 2 giờ" },
};
const ISL = { name: "Tìm hiểu Hà Nội", color: "#3f7d6a", child: { name: "Du lịch", color: "#b5654a" } };
function baseRow(k, active) {
  const x = T[k];
  return `<div class="row ${k == active ? 'on' : ''} ${x.temp == 'frozen' ? 'sleep' : ''}">${fav(x.d)}<span>${x.t}</span></div>`;
}
function side(o = {}) {
  const active = o.active || "vn";
  const row = o.row || ((k) => baseRow(k, active));
  const e = D.essentials.map((x, i) => `<div class="${i == 0 ? 'on' : ''}">${fav(x.d, 20)}</div>`).join("");
  const url = T[active];
  return `<div class="side">
    <div class="top"><div class="b">${I("arrow-left")}</div><div class="b">${I("arrow-right")}</div><div class="b">${I("rotate-cw")}</div><div class="sp"></div><div class="b">${I("minus")}</div><div class="b">${I("square")}</div><div class="b">${I("x")}</div></div>
    <div class="url">${I("lock")}<span>${o.urlText || url.d}</span><span class="end">${I("shield")}21</span></div>
    <div class="ess">${e}</div>
    <div class="sh">${I("briefcase")}Công việc${o.shExtra || ""}</div>
    <div class="list">
      <div class="row new">${I("plus")}<span>Tab mới</span></div>
      ${row("vn")}${row("gh")}
      <div class="isl"><span class="dot" style="background:${ISL.color}"></span>${ISL.name}<span class="n">3</span></div>
      <div class="grp" style="--c:${ISL.color}">${row("wk")}${row("yt")}
        <div class="isl"><span class="dot" style="background:${ISL.child.color}"></span>${ISL.child.name}<span class="n">1</span></div>
        <div class="grp" style="--c:${ISL.child.color}">${row("hl")}</div>
      </div>
      ${row("wx")}${o.ghosts || ""}
    </div>
    <div class="grow"></div>${o.foot || ""}
    <div class="foot">${D.spaces.map(s => `<div class="ws ${s.active ? 'on' : ''}">${I(s.icon)}</div>`).join("")}<div class="ws">${I("plus")}</div><div class="sp"></div>${o.footBtn || ""}<div class="ws">${I("download")}</div><div class="ws">${I("settings")}</div></div>
  </div>`;
}
const pageImg = (k) => `<img class="shot" src="${T[k].img}">`;
const frame = (cap, theme, inner) => `<div class="cap">${cap}</div><div class="frame ${theme}"><div class="win">${inner}</div></div>`;
// Dải chuyển động: 4 khung nhỏ 2×2, mỗi khung là cửa sổ 1200×750 thu nhỏ còn 49%.
const mini = (n, cap, theme, inner) => `<div class="mini"><div class="mcap"><b>${n}</b>${cap}</div><div class="mbox"><div class="frame ${theme} mf"><div class="win">${inner}</div></div></div></div>`;
const strip = (title, items) => `<div class="cap">${title}</div><div class="strip">${items.join("")}</div>`;
// Ý E: nhiệt độ của tab. Nóng = đang dùng, nguội dần khi để yên, đóng băng = đã cho ngủ (không giữ RAM).
function erow(k, active = "vn", st = {}) {
  const x = Object.assign({}, T[k], st);
  const on = k == active;
  let right;
  if (x.temp == "frozen") right = `<em class="ice">${I("snowflake")}${x.note || "ngủ"}</em>`;
  else right = `<em class="mb"><i class="tdot ${x.temp}"></i>${x.note || x.mb + " MB"}</em>`;
  return `<div class="row erow ${on ? 'on' : ''} e-${x.temp}">${fav(x.d)}<span>${x.t}</span>${right}</div>`;
}
function memFoot() {
  const seg = ["vn", "gh", "wk"].map(k => `<i class="seg-${T[k].temp}" style="flex:${T[k].mb}"></i>`).join("");
  return `<div class="mem"><div class="ml"><span>Đang giữ <b>424 MB</b></span><span class="mi">${I("snowflake")}3 tab ngủ</span></div><div class="mbar">${seg}</div></div>`;
}
