// Alloy không bật OverscrollController cho lịch sử. Chỉ nhận chuỗi wheel ngang
// trusted, pixel; không tranh cuộn của trang. Hiệu ứng chỉ sống trong lượt vuốt.
(()=>{
  const idleMs = 130, minDistance = 84, dominance = 1.65;
  let gesture = null, timer = 0, indicator = null, indicatorIcon = null, fadingHost = null, animationFrame = 0;
  const state = () => Number(send('history-swipe-state', '')) || 0;
  const clamp = (n, lo, hi) => Math.max(lo, Math.min(hi, n));
  const hide = (animate=false) => {
    if (animationFrame) cancelAnimationFrame(animationFrame);
    animationFrame = 0;
    if (fadingHost) { fadingHost.remove(); fadingHost = null; }
    const host = indicator;
    indicator = null;
    const icon = indicatorIcon;
    indicatorIcon = null;
    if (!host) return;
    // Dù trang không có Web Animations API, không để lại phần tử hay timer.
    try {
      if (animate && icon && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
        const anim = icon.animate([{opacity:1}, {opacity:0}], {duration:110, easing:'ease-out'});
        fadingHost = host;
        const remove = () => { host.remove(); if (fadingHost === host) fadingHost = null; };
        anim.finished.then(remove,remove);
        return;
      }
    } catch (_) {}
    host.remove();
  };
  const preview = g => {
    if (!g.available || g.small === 0 || Math.abs(g.x) < 14 || Math.abs(g.x) < 1.3*g.y || g.blocked) { hide(false); return; }
    if (animationFrame) return;
    animationFrame = requestAnimationFrame(()=>{
      animationFrame = 0;
      if (gesture !== g || g.blocked || g.last.defaultPrevented || Math.abs(g.x) < 1.3*g.y || document.visibilityState !== 'visible') { hide(false); return; }
      try {
        if (!indicator) {
          if (fadingHost) { fadingHost.remove(); fadingHost = null; }
          const host = document.createElement('div');
          host.setAttribute('data-dw-history-indicator','');
          host.setAttribute('aria-hidden','true');
          host.inert = true;
          host.style.cssText = 'all:initial!important;position:fixed!important;top:50%!important;width:46px!important;height:46px!important;z-index:2147483647!important;pointer-events:none!important;display:block!important;';
          host.style.setProperty(g.direction < 0 ? 'left' : 'right','0','important');
          const shadow = host.attachShadow({mode:'closed'});
          const icon = document.createElement('div');
          // Mũi tên hướng lịch sử; không tạo chữ hay vùng tương tác của trang.
          icon.style.cssText = 'box-sizing:border-box;display:grid;place-items:center;width:46px;height:46px;border-radius:50%;background:#202124;color:#fff;box-shadow:0 3px 14px #0004;border:2px solid #ffffff60;pointer-events:none;';
          const arrow = document.createElement('span');
          arrow.style.cssText = 'display:block;width:13px;height:13px;border-left:2px solid currentColor;border-bottom:2px solid currentColor;transform:rotate('+ (g.direction < 0 ? '45' : '225') +'deg);margin-'+(g.direction < 0 ? 'left' : 'right')+':5px;';
          icon.append(arrow); shadow.append(icon);
          document.documentElement.append(host);
          indicator = host;
          indicatorIcon = icon;
        }
        const progress = clamp(Math.abs(g.x)/minDistance, 0, 1);
        const pull = clamp(Math.abs(g.x)*0.62, 0, 58);
        indicator.style.setProperty('transform','translate3d('+((g.direction < 0 ? 1 : -1)*(pull-29))+'px,-50%,0) scale('+ (0.84+0.16*progress) +')','important');
        indicator.style.setProperty('opacity',String(clamp(progress*1.7,0,1)),'important');
        // Đổi viền khi đủ ngưỡng; không gây bố cục lại hay chụp màn hình.
        indicator.style.setProperty('filter',ready(g) ? 'brightness(1.22)' : 'none','important');
      } catch (_) { hide(false); }
    });
  };
  const trace = (g, reason) => {
    if (!g || !g.trace) return;
    const n = v => String(clamp(Math.round(v),-100000,100000));
    // Chỉ mã kết quả và số đo tổng; tuyệt đối không ghi URL, toạ độ, nội dung.
    send('history-swipe-trace',[reason,n(g.count),n(g.small),n(g.x),n(g.y)].join(','));
  };
  const cancel = (reason='cancel', animate=false) => {
    const g = gesture;
    clearTimeout(timer); timer = 0; gesture = null;
    trace(g,reason);
    hide(animate);
  };
  const blocked = e => {
    const root = document.scrollingElement;
    for (const el of e.composedPath()) {
      if (!(el instanceof Element)) continue;
      if (el.isContentEditable || el.matches('input,textarea,select,canvas,video,iframe,object,embed,[role="slider"],[role="scrollbar"],[role="application"]')) return 'control';
      const st = getComputedStyle(el);
      if (st.overscrollBehaviorX === 'contain' || st.overscrollBehaviorX === 'none') return 'contain';
      // Một vùng thực sự cuộn ngang vẫn được ưu tiên kể cả khi đã tới mép.
      if (el.scrollWidth > el.clientWidth + 1 &&
          ((el === root && !/^(hidden|clip)$/.test(st.overflowX)) || /^(auto|scroll|overlay)$/.test(st.overflowX))) return 'scrollable';
    }
    if (root && root.scrollWidth > root.clientWidth + 1 && !/^(hidden|clip)$/.test(getComputedStyle(root).overflowX)) return 'scrollable';
    return '';
  };
  const ready = g => g.count >= 2 && g.small >= 2 && Math.abs(g.x) >= minDistance && Math.abs(g.x) >= dominance*g.y;
  const finish = () => {
    const g = gesture;
    if (!g) return;
    const reason = g.blocked || (g.last.defaultPrevented ? 'claimed' : '') ||
      (document.visibilityState !== 'visible' || location.href !== g.url ? 'cancel' : '') ||
      (!(state() & 1) ? 'disabled' : '') ||
      (!ready(g) ? 'short' : '');
    if (reason) { cancel(reason,true); return; }
    cancel('commit',true);
    // deltaX âm là ngón tay vuốt phải (lùi), dương vuốt trái (tiến).
    send('history-swipe', g.direction < 0 ? 'back' : 'forward');
  };
  addEventListener('wheel', e => {
    if (!e.isTrusted) return;
    const dx=e.deltaX, dy=e.deltaY, ax=Math.abs(dx), ay=Math.abs(dy);
    if (!Number.isFinite(dx)||!Number.isFinite(dy)) { cancel(); return; }
    if (ax===0 && ay===0) return;
    const valid=e.deltaMode===0 && !e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey && !e.buttons;
    if (!gesture) {
      // Đường cuộn thường: không IPC, không đọc layout, không hẹn giờ.
      if (ax===0 || ax<ay || e.momentum) return;
      const flags=state();
      if (!(flags&1) && !(flags&8)) return;
      if (!valid && !(flags&8)) return;
      const dir=Math.sign(dx);
      gesture={x:0,y:0,count:0,small:0,blocked:!(flags&1)?'disabled':!valid?'mode':blocked(e),
        target:e.target,last:e,url:location.href,direction:dir,trace:!!(flags&8),
        available:!!(flags&(dir<0?2:4))};
    }
    const g=gesture;
    if (g.last.defaultPrevented || e.defaultPrevented) g.blocked ||= 'claimed';
    if (!valid) g.blocked ||= 'mode';
    if (g.url!==location.href) g.blocked ||= 'cancel';
    // Từ bỏ khi người dùng đổi hướng rõ rệt/đổi sang cuộn dọc. Cho phép
    // vài pixel nhiễu chéo và nhịp chậm/coalesced của DirectManipulation.
    if (Math.sign(dx)!==g.direction && ax>12) g.blocked ||= 'reversed';
    if (ay>Math.max(22, ax*1.25)) g.blocked ||= 'vertical';
    if (e.target!==g.target) { g.blocked ||= blocked(e); g.target=e.target; }
    g.last=e;
    if (valid) {
      g.x+=dx; g.y+=ay;
      if (ax>0 && Math.sign(dx)===g.direction) { g.count++; if (ax<=64) g.small++; }
    }
    if (g.blocked) hide(false);
    else preview(g);
    clearTimeout(timer); timer=setTimeout(finish,idleMs);
  }, {capture:true,passive:true});
  addEventListener('blur',()=>cancel(),true);
  addEventListener('pagehide',()=>cancel(),true);
  addEventListener('pointerdown',()=>cancel(),{capture:true,passive:true});
  addEventListener('keydown',()=>cancel(),true);
  document.addEventListener('visibilitychange',()=>{
    if(document.visibilityState!=='visible') cancel();
  },true);
})();
