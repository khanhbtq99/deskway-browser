// Mẫu icon 11–13: vẽ ở lưới 1024. Mỗi mẫu có bản lớn (chất liệu, ánh sáng) và bản nhỏ (16–32 px, hình gọn, nét dày).
const SQ = (() => { // khung 824 px, siêu elip n=5: góc cong liên tục như icon macOS
  const a = 412, c = 512, n = 5, pts = [];
  for (let i = 0; i < 360; i++) {
    const th = (i / 360) * 2 * Math.PI, ct = Math.cos(th), st = Math.sin(th);
    pts.push([c + a * Math.sign(ct) * Math.abs(ct) ** (2 / n), c + a * Math.sign(st) * Math.abs(st) ** (2 / n)]);
  }
  return "M" + pts.map((p) => p.map((v) => v.toFixed(1)).join(" ")).join("L") + "Z";
})();
const D_BOWL = (x, y, h, w) => `M${x} ${y}h${w * 0.18}a${h / 2} ${h / 2} 0 0 1 0 ${h}h-${w * 0.18}`;
module.exports = {
  __sq: SQ,
  // 11. D thuỷ tinh: phát triển từ mẫu 1. Nền than chì có ánh sáng từ trên, chữ D bằng thuỷ tinh mờ,
  // thân chữ là ba tab dọc, tab trên cùng sáng và có vạch thẻ cam.
  d_glass: {
    name: "11 · D thuỷ tinh",
    big: `<defs>
      <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#40414c"/><stop offset=".5" stop-color="#202027"/><stop offset="1" stop-color="#141418"/></linearGradient>
      <radialGradient id="glow" cx=".28" cy=".1" r=".85"><stop offset="0" stop-color="#ffffff" stop-opacity=".2"/><stop offset=".55" stop-color="#ffffff" stop-opacity="0"/></radialGradient>
      <linearGradient id="rim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity=".38"/><stop offset=".2" stop-color="#ffffff" stop-opacity=".08"/><stop offset="1" stop-color="#ffffff" stop-opacity=".03"/></linearGradient>
      <linearGradient id="glass" x1="0" y1="0" x2=".5" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset=".55" stop-color="#ececf2"/><stop offset="1" stop-color="#c9cbd8"/></linearGradient>
      <linearGradient id="frost" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity=".34"/><stop offset="1" stop-color="#ffffff" stop-opacity=".16"/></linearGradient>
      <linearGradient id="orange" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffb26e"/><stop offset="1" stop-color="#f0652a"/></linearGradient>
      <filter id="sh" x="-30%" y="-30%" width="160%" height="170%"><feGaussianBlur in="SourceAlpha" stdDeviation="16"/><feOffset dy="18"/><feComponentTransfer><feFuncA type="linear" slope=".5"/></feComponentTransfer><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>
    </defs>
    <path d="${SQ}" fill="url(#bg)"/>
    <path d="${SQ}" fill="url(#glow)"/>
    <path d="${SQ}" fill="none" stroke="url(#rim)" stroke-width="4"/>
    <g transform="translate(-36 0)">
    <g filter="url(#sh)">
      <rect x="296" y="300" width="144" height="120" rx="38" fill="url(#glass)"/>
      <rect x="296" y="452" width="144" height="120" rx="38" fill="url(#frost)"/>
      <rect x="296" y="604" width="144" height="120" rx="38" fill="url(#frost)"/>
      <path d="M512 300h28a212 212 0 0 1 0 424h-28" fill="none" stroke="url(#glass)" stroke-width="104" stroke-linecap="round"/>
    </g>
    <rect x="297.5" y="453.5" width="141" height="117" rx="36.5" fill="none" stroke="#fff" stroke-opacity=".28" stroke-width="3"/>
    <rect x="297.5" y="605.5" width="141" height="117" rx="36.5" fill="none" stroke="#fff" stroke-opacity=".28" stroke-width="3"/>
    <rect x="296" y="330" width="14" height="60" rx="7" fill="url(#orange)"/></g>`,
    small: `<defs><linearGradient id="bgs" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4b4c58"/><stop offset="1" stop-color="#22222a"/></linearGradient></defs>
      <path d="${SQ}" fill="url(#bgs)"/>
      <path d="${SQ}" fill="none" stroke="#ffffff" stroke-opacity=".28" stroke-width="44"/>
    <g transform="translate(-38 0)">
      <rect x="268" y="268" width="176" height="488" rx="56" fill="#f2f2f6"/>
      <path d="M528 300h24a212 212 0 0 1 0 424h-24" fill="none" stroke="#f2f2f6" stroke-width="136" stroke-linecap="round"/>
      <rect x="268" y="316" width="36" height="104" rx="18" fill="#f07a35"/></g>`,
  },
  // 12. Cửa sổ nhiều lớp (kiểu Fluent, không có tấm nền): khung trình duyệt bằng các lớp kính chồng nhau,
  // cột thanh bên màu chàm đậm, trang web xanh sáng, một đảo tab màu cam.
  layers: {
    name: "12 · Cửa sổ nhiều lớp",
    smallScale: 1.06,
    big: `<defs>
      <linearGradient id="back" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#5b5cf0"/><stop offset="1" stop-color="#2c2a8c"/></linearGradient>
      <linearGradient id="front" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#7fe3ff"/><stop offset=".55" stop-color="#3fa2f5"/><stop offset="1" stop-color="#2f6be0"/></linearGradient>
      <linearGradient id="hl" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".55"/><stop offset=".35" stop-color="#fff" stop-opacity="0"/></linearGradient>
      <linearGradient id="or" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffc07a"/><stop offset="1" stop-color="#f2632a"/></linearGradient>
      <linearGradient id="tab" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#fff" stop-opacity=".95"/><stop offset="1" stop-color="#fff" stop-opacity=".7"/></linearGradient>
      <filter id="s1" x="-20%" y="-20%" width="140%" height="150%"><feGaussianBlur in="SourceAlpha" stdDeviation="22"/><feOffset dy="26"/><feComponentTransfer><feFuncA type="linear" slope=".35"/></feComponentTransfer><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>
    </defs>
    <g filter="url(#s1)"><rect x="96" y="152" width="740" height="660" rx="112" fill="url(#back)"/></g>
    <rect x="96" y="152" width="740" height="660" rx="112" fill="url(#hl)"/>
    <rect x="164" y="250" width="180" height="56" rx="28" fill="url(#tab)"/>
    <rect x="164" y="338" width="180" height="56" rx="28" fill="#fff" fill-opacity=".35"/>
    <rect x="164" y="426" width="180" height="56" rx="28" fill="#fff" fill-opacity=".35"/>
    <circle cx="200" cy="278" r="16" fill="url(#or)"/>
    <g filter="url(#s1)"><rect x="392" y="232" width="536" height="640" rx="84" fill="url(#front)"/></g>
    <rect x="392" y="232" width="536" height="640" rx="84" fill="url(#hl)"/>
    <rect x="393.5" y="233.5" width="533" height="637" rx="82.5" fill="none" stroke="#fff" stroke-opacity=".45" stroke-width="3"/>
    <rect x="456" y="316" width="260" height="36" rx="18" fill="#fff" fill-opacity=".92"/>
    <rect x="456" y="388" width="392" height="24" rx="12" fill="#fff" fill-opacity=".45"/>
    <rect x="456" y="436" width="320" height="24" rx="12" fill="#fff" fill-opacity=".45"/>`,
    small: `<defs><linearGradient id="b2" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#5b5cf0"/><stop offset="1" stop-color="#2c2a8c"/></linearGradient>
      <linearGradient id="f2" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#7fe3ff"/><stop offset="1" stop-color="#2f6be0"/></linearGradient></defs>
      <rect x="64" y="128" width="896" height="768" rx="140" fill="url(#b2)"/>
      <rect x="140" y="260" width="200" height="80" rx="40" fill="#fff"/>
      <rect x="140" y="390" width="200" height="80" rx="40" fill="#fff" fill-opacity=".45"/>
      <rect x="400" y="208" width="496" height="620" rx="96" fill="url(#f2)"/>`,
  },
  // 13. Ruy băng chữ D: một dải liền gấp thành chữ D, cuối thân chữ gấp như dấu trang (gợi Deskmark).
  // Dải chuyển màu ấm (hổ phách → san hô → hồng) trên nền mực, mặt gấp tối hơn để tạo khối.
  ribbon: {
    name: "13 · Ruy băng chữ D",
    big: `<defs>
      <linearGradient id="ink" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2b2a3a"/><stop offset="1" stop-color="#121218"/></linearGradient>
      <radialGradient id="g3" cx=".25" cy=".05" r="1"><stop offset="0" stop-color="#fff" stop-opacity=".18"/><stop offset=".45" stop-color="#fff" stop-opacity="0"/></radialGradient>
      <linearGradient id="rb" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffc35a"/><stop offset=".45" stop-color="#ff7a59"/><stop offset="1" stop-color="#e2407f"/></linearGradient>
      <linearGradient id="rbs" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffcf6e"/><stop offset=".55" stop-color="#ff8a55"/><stop offset="1" stop-color="#f05a5a"/></linearGradient>
      <linearGradient id="shine" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#fff" stop-opacity=".0"/><stop offset=".5" stop-color="#fff" stop-opacity=".35"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>
      <filter id="s3" x="-20%" y="-20%" width="140%" height="150%"><feGaussianBlur in="SourceAlpha" stdDeviation="20"/><feOffset dy="24"/><feComponentTransfer><feFuncA type="linear" slope=".5"/></feComponentTransfer><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>
    </defs>
    <path d="${SQ}" fill="url(#ink)"/>
    <path d="${SQ}" fill="url(#g3)"/>
    <path d="${SQ}" fill="none" stroke="#fff" stroke-opacity=".12" stroke-width="4"/>
    <g transform="translate(-36 0)">
    <g filter="url(#s3)">
      <path d="M392 300h140a212 212 0 0 1 0 424H392" fill="none" stroke="url(#rb)" stroke-width="112"/>
    </g>
    <g filter="url(#s3)">
      <path d="M296 244h120v536l-60-44-60 44z" fill="url(#rbs)"/>
    </g>
    <path d="M296 244h120v8H296z" fill="#fff" fill-opacity=".35"/>
    <path d="M532 256c70 0 128 30 166 78" fill="none" stroke="url(#shine)" stroke-width="10" stroke-linecap="round"/></g>`,
    small: `<defs><linearGradient id="ink2" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2b2a3a"/><stop offset="1" stop-color="#141419"/></linearGradient>
      <linearGradient id="rb2" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffb84f"/><stop offset=".5" stop-color="#ff7354"/><stop offset="1" stop-color="#e2407f"/></linearGradient></defs>
      <path d="${SQ}" fill="url(#ink2)"/>
    <g transform="translate(-26 0)">
      <path d="M380 312h152a200 200 0 0 1 0 400H380" fill="none" stroke="url(#rb2)" stroke-width="150"/>
      <path d="M268 236h148v552l-74-52-74 52z" fill="#ffbf5f"/></g>`,
  },
};
