// Theme của Deskway: danh sách theme và việc áp theme, dùng chung cho mọi trang giao diện.
// Tên hiện cho người dùng chỉ nằm ở đây. Theme (look) và sáng tối (theme) là hai lựa chọn riêng.
//
// Frost là giao diện gốc trong sidebar.css, settings.css, newtab.html. Theme khác là một file CSS chồng lên,
// chỉ được nạp khi đang chọn theme đó: dùng Frost thì không tốn thêm bộ nhớ và không thể bị theme kia làm lệch.
"use strict";

const LOOKS = [
  ["frost", "Frost", "Tab nguội dần rồi phủ băng khi ngủ, dải RAM có màu"],
  ["calm", "Calm Workspace", "Yên và gọn: đảo tab là khối nền mờ, tab ngủ có mặt trăng, RAM là một dòng chữ"],
];
const lookOf = (look) => (LOOKS.some(([id]) => id === look) ? look : LOOKS[0][0]);
const LOOK_CSS = (document.currentScript && document.currentScript.dataset.calm) || "calm.css";

/// Áp theme cho một trang (hay cửa sổ con của thanh bên). Thuộc tính data-look chỉ đổi khi CSS của theme đã nạp xong,
/// nên khung HTML và CSS luôn đổi cùng lúc; done() chạy sau khi đổi. Trả về true nếu theme đang đúng.
function setLook(look, done, doc = document) {
  look = lookOf(look);
  const de = doc.documentElement;
  if (doc === document) { try { if (localStorage.getItem("dw.look") !== look) localStorage.setItem("dw.look", look); } catch (e) {} }
  let link = doc.getElementById("look-css");
  if (look === LOOKS[0][0]) {
    if (link) link.remove();
    const other = !!de.dataset.look && de.dataset.look !== look;
    de.dataset.look = look;
    if (other && done) done();
    return true;
  }
  if (de.dataset.look === look) return true;
  if (link) { link.dwDone = done; return false; } // đang nạp
  link = doc.createElement("link");
  link.id = "look-css"; link.rel = "stylesheet"; link.href = LOOK_CSS;
  link.setAttribute("blocking", "render");
  // Nạp xong mà người dùng đã chọn lại theme cũ thì link này không còn trong trang: bỏ qua.
  link.dwDone = done;
  link.onload = () => { if (link.isConnected) { de.dataset.look = look; if (link.dwDone) link.dwDone(); } };
  // CSS riêng của người dùng luôn đứng sau CSS của theme.
  doc.head.insertBefore(link, doc.getElementById("user-css"));
  return false;
}
const calm = () => document.documentElement.dataset.look === "calm";
// Áp ngay theme lần trước, trước khi Deskway gửi cài đặt, để lúc mở không chớp sang theme kia.
try { if (localStorage.getItem("dw.look")) setLook(localStorage.getItem("dw.look")); } catch (e) {}
