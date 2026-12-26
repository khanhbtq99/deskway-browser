// Dữ liệu chung cho ba hướng thiết kế (bản vẽ thử, không phải ứng dụng đang chạy).
const FAVX = {
  "mail.google.com": "https://ssl.gstatic.com/ui/v1/icons/mail/rfr/gmail.ico",
  "calendar.google.com": "https://ssl.gstatic.com/calendar/images/dynamiclogo_2020q4/calendar_26_2x.png",
  "drive.google.com": "https://ssl.gstatic.com/images/branding/product/1x/drive_2020q4_32dp.png",
};
const FAV = (d) => FAVX[d] || `https://www.google.com/s2/favicons?domain=${d}&sz=64`;
const D = {
  url: "vnexpress.net",
  path: "/thoi-su",
  space: { name: "Công việc", icon: "briefcase" },
  spaces: [
    { name: "Cá nhân", icon: "house" },
    { name: "Công việc", icon: "briefcase", active: true },
    { name: "Đọc", icon: "book-open" },
  ],
  essentials: [
    { t: "Gmail", d: "mail.google.com" },
    { t: "Lịch", d: "calendar.google.com" },
    { t: "Zalo", d: "chat.zalo.me" },
    { t: "Messenger", d: "messenger.com" },
    { t: "Drive", d: "drive.google.com" },
    { t: "Notion", d: "notion.so" },
  ],
  tabs: [
    { t: "Báo VnExpress, báo tiếng Việt nhiều người xem nhất", d: "vnexpress.net", active: true },
    { t: "GitHub: khanhbtq99/deskway-browser", d: "github.com" },
  ],
  island: {
    name: "Tìm hiểu Hà Nội", color: "#3f7d6a",
    tabs: [
      { t: "Hà Nội – Wikipedia tiếng Việt", d: "vi.wikipedia.org" },
      { t: "YouTube", d: "youtube.com", sleep: true },
    ],
    child: { name: "Du lịch", color: "#b5654a", tabs: [{ t: "Vịnh Hạ Long – Wikipedia", d: "vi.wikipedia.org", sleep: true }] },
  },
  after: [
    { t: "Thời tiết Hà Nội 10 ngày tới", d: "nchmf.gov.vn", sleep: true },
  ],
  recent: [
    { t: "Hà Nội – Wikipedia tiếng Việt", d: "vi.wikipedia.org", when: "10 phút trước" },
    { t: "Cao tốc Biên Hòa – Vũng Tàu thông xe trước 31/12", d: "vnexpress.net", when: "25 phút trước" },
    { t: "khanhbtq99/deskway-browser", d: "github.com", when: "1 giờ trước" },
    { t: "Vịnh Hạ Long – Wikipedia", d: "vi.wikipedia.org", when: "Hôm qua" },
  ],
  settingsNav: ["Chung", "Giao diện", "Tab và bộ nhớ", "Chặn quảng cáo", "Mật khẩu", "Phím tắt", "Nhập dữ liệu", "Cập nhật"],
};
const I = (n, cls = "") => `<i data-lucide="${n}" class="ic ${cls}"></i>`;
const fav = (d, s = 16) => `<img class="fav" src="${FAV(d)}" width="${s}" height="${s}" alt="">`;
function done() { if (window.lucide) lucide.createIcons({ attrs: { "stroke-width": 1.5 } }); }
