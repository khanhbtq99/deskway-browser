// Khi mở file xem thử bên ngoài Deskway, dùng ngôn ngữ trình duyệt.
// Nạp đồng bộ trước các script dựng trang, chỉ từ tài nguyên nội bộ.
if ((window.deskwayLanguage ?? navigator.language).startsWith("en")) {
  document.documentElement.lang = "en";
  document.write('<script src="en.js"><\/script>');
}

function T(key, values) {
  const text = window.deskwayEnglish?.[key] ?? key;
  return values ? text.replace(/\{(\w+)\}/g, (slot, name) => values[name] ?? slot) : text;
}
