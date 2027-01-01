// Theme của Deskway: danh sách theme và việc áp theme, dùng chung cho mọi trang giao diện.
// Tên hiện cho người dùng chỉ nằm ở đây. Theme (look) và sáng tối (theme) là hai lựa chọn riêng.
//
// Frost là giao diện gốc trong sidebar.css, settings.css, newtab.html. Theme khác là một file CSS chồng lên,
// chỉ được nạp khi đang chọn theme đó: dùng Frost thì không tốn thêm bộ nhớ và không thể bị theme kia làm lệch.
// Liquid Glass nạp thêm hai file JS (thư viện LiquidGlass và ui/glass.js); đổi sang theme khác thì gỡ hết.
"use strict";

const LOOKS = [
  ["frost", "Frost", "Tab nguội dần rồi phủ băng khi ngủ, dải RAM có màu"],
  ["calm", "Calm Workspace", "Yên và gọn: đảo tab là khối nền mờ, tab ngủ có mặt trăng, RAM là một dòng chữ"],
  ["glass", "Liquid Glass", "Kính lỏng trong suốt bẻ cong ảnh nền. Tốn RAM hơn Frost một chút"],
];
// Ảnh nền của Liquid Glass: [mã, tên]. Ảnh của người dùng có mã "own", file nằm trong hồ sơ (src/shell/glass.rs).
const GLASS_PICS = [["water", "Mặt nước"], ["sand", "Cồn cát"], ["bamboo", "Rừng tre"]];
const lookOf = (look) => (LOOKS.some(([id]) => id === look) ? look : LOOKS[0][0]);
const LOOK_CSS = { calm: "calm.css", glass: "glass.css", ...(document.currentScript && document.currentScript.dataset) };
const LOOK_JS = { glass: ["liquidglass.js", "glass.js"] };

/// Áp theme cho một trang (hay cửa sổ con của thanh bên). Thuộc tính data-look chỉ đổi khi CSS của theme đã nạp xong,
/// nên khung HTML và CSS luôn đổi cùng lúc; done() chạy sau khi đổi. Trả về true nếu theme đang đúng.
function setLook(look, done, doc = document) {
  look = lookOf(look);
  const de = doc.documentElement;
  if (doc === document) { try { if (localStorage.getItem("dw.look") !== look) localStorage.setItem("dw.look", look); } catch (e) {} }
  let link = doc.getElementById("look-css");
  if (look === LOOKS[0][0]) {
    for (const l of doc.querySelectorAll("link[data-look-css]")) l.remove();
    const other = !!de.dataset.look && de.dataset.look !== look;
    de.dataset.look = look;
    lookJs(look, doc);
    if (other && done) done();
    return true;
  }
  if (de.dataset.look === look && link && link.dataset.lookCss === look) return true;
  if (link && link.dataset.lookCss === look) { link.dwDone = done; return false; } // đang nạp
  // Đang ở một theme có file riêng khác: giữ file đó tới khi file mới nạp xong, để không chớp qua Frost.
  const old = link;
  if (old) old.removeAttribute("id");
  link = doc.createElement("link");
  link.id = "look-css"; link.rel = "stylesheet"; link.href = LOOK_CSS[look]; link.dataset.lookCss = look;
  if (old) link.media = "not all"; else link.setAttribute("blocking", "render");
  // Nạp xong mà người dùng đã chọn lại theme cũ thì link này không còn trong trang: bỏ qua.
  link.dwDone = done;
  link.onload = () => {
    if (!link.isConnected || link.id !== "look-css") return;
    for (const l of doc.querySelectorAll("link[data-look-css]")) if (l !== link) l.remove();
    link.removeAttribute("media");
    de.dataset.look = look;
    lookJs(look, doc);
    if (link.dwDone) link.dwDone();
  };
  // CSS riêng của người dùng luôn đứng sau CSS của theme.
  doc.head.insertBefore(link, doc.getElementById("user-css"));
  return false;
}
/// Phần JS của một theme (chỉ Liquid Glass có). Nạp khi chọn theme, gỡ sạch khi rời: kính, hình nền, WebGL, cả hai thẻ script.
function lookJs(look, doc) {
  if (look !== "glass") {
    if (window.DwGlass) window.DwGlass.stop(doc);
    if (doc === document) { for (const s of document.querySelectorAll("script[data-look-js]")) s.remove(); delete window.DwGlass; delete window.LiquidGlassLib; }
    return;
  }
  if (window.DwGlass) { window.DwGlass.start(doc); return; }
  if (doc !== document || document.querySelector("script[data-look-js]")) return; // glass.js tự nhận các cửa sổ con đang mở
  for (const src of LOOK_JS.glass) {
    const s = document.createElement("script");
    s.src = src; s.async = false; s.dataset.lookJs = look;
    document.head.appendChild(s);
  }
}
// Chỉ Liquid Glass dùng: ảnh đang chọn và chỗ của trang này trong cửa sổ (Deskway báo). Nhớ lại để lúc mở vẽ đúng ngay.
const glassKey = "dw.at." + location.pathname.split("/").pop();
let glassPic = "water", glassAt = null;
try { glassPic = localStorage.getItem("dw.pic") || glassPic; glassAt = JSON.parse(localStorage.getItem(glassKey)); } catch (e) {}
function setGlassPic(pic, own) {
  pic = pic === "own" && own ? "own:" + own : GLASS_PICS.some(([id]) => id === pic) ? pic : GLASS_PICS[0][0];
  if (pic === glassPic) return;
  glassPic = pic;
  try { localStorage.setItem("dw.pic", pic); } catch (e) {}
  if (window.DwGlass) window.DwGlass.moved();
}
window.__dwAt = (x, y, W, H, w, pops) => {
  glassAt = { x, y, W, H, z: w / innerWidth || 1, pops };
  try { localStorage.setItem(glassKey, JSON.stringify({ ...glassAt, pops: null })); } catch (e) {}
  if (window.DwGlass) window.DwGlass.moved();
};
const calm = () => document.documentElement.dataset.look === "calm";
// Áp ngay theme lần trước, trước khi Deskway gửi cài đặt, để lúc mở không chớp sang theme kia.
try { if (localStorage.getItem("dw.look")) setLook(localStorage.getItem("dw.look")); } catch (e) {}
