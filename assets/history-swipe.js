// Alloy không bật OverscrollController cho lịch sử. Chỉ nhận chuỗi wheel ngang
// thực sự (pixel, nhiều nhịp nhỏ), không giành quyền cuộn của trang.
(()=>{
  const idleMs = 180, minDistance = 125;
  let gesture = null, timer = 0;
  const cancel = () => { clearTimeout(timer); timer = 0; gesture = null; };
  const blocked = e => {
    const root = document.scrollingElement;
    for (const el of e.composedPath()) {
      if (!(el instanceof Element)) continue;
      // Không lấy vuốt ở ô chỉnh sửa, điều khiển, bản đồ/canvas, hoặc iframe.
      if (el.isContentEditable || el.matches('input,textarea,select,canvas,video,iframe,object,embed,[role="slider"],[role="scrollbar"],[role="application"]')) return true;
      const st = getComputedStyle(el);
      if (st.overscrollBehaviorX === 'contain' || st.overscrollBehaviorX === 'none') return true;
      // Cả khi đang ở cuối carousel/bảng, không biến cuộn trong nó thành lùi trang.
      if (el.scrollWidth > el.clientWidth + 1 && (el === root || /^(auto|scroll|overlay)$/.test(st.overflowX))) return true;
    }
    return !!root && root.scrollWidth > root.clientWidth + 1;
  };
  const finish = () => {
    const g = gesture;
    cancel();
    if (!g || g.blocked || g.last.defaultPrevented || document.visibilityState !== 'visible' ||
        location.href !== g.url || g.count < 4 || g.small < 2 ||
        Math.abs(g.x) < minDistance || Math.abs(g.x) < 2.5 * g.y) return;
    // deltaX âm là ngón tay vuốt sang phải (lùi) trong giao diện LTR.
    send('history-swipe', g.x < 0 ? 'back' : 'forward');
  };
  addEventListener('wheel', e => {
    if (!e.isTrusted) return;
    const dx = e.deltaX, dy = e.deltaY, ax = Math.abs(dx), ay = Math.abs(dy);
    if (!Number.isFinite(dx) || !Number.isFinite(dy)) { cancel(); return; }
    // Nhịp kết thúc rỗng không phải cuộn dọc; quán tính từ tài liệu trước không mở lượt mới.
    if (ax === 0 && ay === 0) return;
    if (e.momentum && !gesture) return;
    const pure = e.deltaMode === 0 && !e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey && !e.buttons && ax > 0 && ax >= 2 * ay;
    if (!gesture) {
      // Cuộn dọc là đường thường gặp: không tính toán bố cục, không đặt timer.
      if (!pure) return;
      gesture = { x: 0, y: 0, count: 0, small: 0, blocked: blocked(e),
        target: e.target, last: e, url: location.href, direction: Math.sign(dx) };
    }
    const g = gesture;
    // Kiểm tra lại defaultPrevented của nhịp trước sau khi trang đã xử lý
    // wheel (listener thụ động không bao giờ gọi preventDefault).
    if (g.last.defaultPrevented || !pure || g.url !== location.href ||
        (Math.sign(dx) !== g.direction && ax > 5)) g.blocked = true;
    if (e.target !== g.target) {
      if (pure && blocked(e)) g.blocked = true;
      g.target = e.target;
    }
    g.last = e;
    if (pure) {
      g.x += dx; g.y += ay; g.count++;
      if (ax <= 60) g.small++;
    }
    clearTimeout(timer);
    timer = setTimeout(finish, idleMs);
  }, {capture:true, passive:true});
  addEventListener('blur', cancel, true);
  addEventListener('pagehide', cancel, true);
  addEventListener('pointerdown', cancel, {capture:true, passive:true});
  addEventListener('keydown', cancel, true);
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState !== 'visible') cancel();
  }, true);
})();
