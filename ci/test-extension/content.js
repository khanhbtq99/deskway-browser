// Đánh dấu tiêu đề trang: nếu thấy "[dw-ext]" trong tiêu đề tab nghĩa là tiện ích đã chạy trong tab.
document.title = "[dw-ext] " + document.title;
console.log("[dw-ext-test] content script chạy ở " + location.host);
