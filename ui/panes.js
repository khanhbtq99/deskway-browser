// Đầu bảng web: một cửa sổ con cùng tiến trình với thanh bên, chỉ Calm Workspace.
"use strict";

let panelHeaderName = "", panelHeaderSeq = 0;

function disposePanelHeader(name) {
  const p = POPS[name];
  POP_QUEUE.delete(name);
  if (popOpen.fails) delete popOpen.fails[name];
  // Khi Rust chưa gắn view, đóng sau popReady thay vì để view mồ côi.
  if (p && !p.ready && !p.win.closed) { p.onready = () => disposePanelHeader(name); return; }
  if (p) {
    delete POPS[name];
    send({ cmd: "pop_close", name });
  }
}

function panelHeaderSync() {
  if (!native) return;
  const index = S?.panel;
  const panel = Number.isInteger(index) ? S.settings?.panels?.[index] : null;
  const want = native && calm() && panel;
  if (!want) {
    if (panelHeaderName) {
      const old = panelHeaderName;
      panelHeaderName = "";
      disposePanelHeader(old);
    }
    return;
  }
  // Mỗi lần mở tên mới: pop_close đến muộn không thể huỷ view vừa mở lại.
  const name = panelHeaderName || (panelHeaderName = "dw-panel-" + (++panelHeaderSeq).toString(36));
  const p = popOpen(name);
  if (!p) return;
  if (!p.ready) { p.onready = () => { if (panelHeaderName === name) panelHeaderSync(); else disposePanelHeader(name); }; return; }
  const key = JSON.stringify([index, panel.name, !!panel.pinned]);
  if (p.panelKey !== key) {
    p.panelKey = key;
    const pin = panel.pinned ? T("Bỏ ghim bảng") : T("Ghim bảng");
    const button = (action, label, icon, attr = "") =>
      `<button type="button" data-panel-head="${action}" title="${esc(label)}" aria-label="${esc(label)}" ${attr}><svg viewBox="0 0 24 24">${icon}</svg></button>`;
    p.doc.body.innerHTML = `<div class="web-panel-head"><span class="web-panel-name" title="${esc(panel.name)}">${esc(panel.name)}</span>
      ${button("pin", pin, '<path d="m15 4 5 5-3 1-3 5v3l-4-4-5-1 3-3 1-5 3-1 3 0M10 14l-6 6"/>', `aria-pressed="${!!panel.pinned}"`)}
      ${button("tab", T("Mở thành tab"), '<path d="M13 4h7v7M20 4l-9 9M9 5H4v15h15v-5"/>')}
      ${button("close", T("Đóng bảng"), '<path d="M6 6l12 12M18 6 6 18"/>')}</div>`;
    p.doc.querySelector(".web-panel-head").addEventListener("click", (e) => {
      const b = e.target.closest("[data-panel-head]");
      if (!b || S?.panel !== index || !calm()) return;
      const current = S.settings.panels[index];
      if (!current) return;
      const act = b.dataset.panelHead;
      if (act === "pin") send({ cmd: "panel_pin", index, on: !current.pinned });
      else {
        // Cửa sổ con sẽ bị gỡ: chờ cú bấm kết thúc trước khi gửi lệnh đóng.
        for (const x of p.doc.querySelectorAll("[data-panel-head]")) x.disabled = true;
        setTimeout(() => {
          if (S?.panel === index && calm() && panelHeaderName === name && POPS[name] === p && p.panelKey === key) {
            send({ cmd: act === "tab" ? "panel_to_tab" : "panel_close", index });
            // Nếu địa chỉ chưa tải xong hay không mở được, vẫn cho bấm lại.
            if (POPS[name] === p) for (const x of p.doc.querySelectorAll("[data-panel-head]")) x.disabled = false;
          }
        }, 30);
      }
    });
  }
  popSync(p);
  if (!p.shown) popShow(name, {});
}
