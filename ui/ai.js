// Trang cài đặt AI (deskway://ai). Khoá API gõ ở đây được gửi thẳng cho Deskway để mã hoá, rồi xoá khỏi ô;
// trang này và bảng AI không bao giờ đọc lại được khoá.
"use strict";
const $ = (s) => document.querySelector(s);
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const send = (cmd) => window.deskway && deskway.send(JSON.stringify(cmd));
const ai = (op, data) => send({ cmd: "ai", op, data });
let S = null, A = null, models = [], removing = false;

window.__dw = new Proxy({
  update(s) { S = s; theme(); },
  ai(a) {
    A = a;
    if (a.models) models = a.models;
    if (a.error) toast(a.error, true); else if (a.ok) toast(a.ok);
    render();
  },
  toast(m) { toast(m); },
}, { get: (o, k) => o[k] || (() => {}) });

function theme() {
  const t = S && S.settings.theme;
  document.documentElement.dataset.theme = t === "light" || (t === "auto" && matchMedia("(prefers-color-scheme: light)").matches) ? "light" : "dark";
}
let tt = 0;
function toast(m, bad) { const t = $("#toast"); t.textContent = m; t.hidden = false; clearTimeout(tt); tt = setTimeout(() => { t.hidden = true; }, bad ? 9000 : 4000); }

const NAV = [["bat", "Bật AI"], ["noi", "Nối với AI"], ["luat", "Giới hạn và trang cấm"]];
const row = (b, small, ctl) => `<div class="row"><div class="txt"><b>${b}</b>${small ? `<small>${small}</small>` : ""}</div>${ctl || ""}</div>`;

function render() {
  if (!A) return;
  const c = A.config, busy = A.busy;
  $("#nav").innerHTML = NAV.map(([id, n]) => `<a href="#${id}">${n}</a>`).join("");
  const keep = document.activeElement && document.activeElement.id;
  const base = c.base || "";
  $("#main").innerHTML = `
  <section id="bat"><h2>Bật AI</h2>
    <p class="lead">Nhắn việc ở bảng bên cạnh, AI đọc trang, bấm và gõ trong tab giúp bạn. Gói AI nằm ngoài Deskway: bật thì tải về, đóng bảng là không còn gì chạy.</p>
    <div class="card">${A.installed
      ? row("Gói AI đã cài", "Mở bằng nút AI ở chân thanh bên hoặc Ctrl+Shift+A.", removing
        ? `<button class="btn" data-op="rm">Gỡ, giữ khoá</button><button class="btn danger" data-op="rmkey">Gỡ và xoá khoá</button><button class="btn quiet" data-op="rmno">Thôi</button>`
        : `<button class="btn" data-op="open">Mở bảng AI</button><button class="btn" data-op="rm?">Gỡ</button>`)
      : row("Gói AI chưa cài", "Tải từ nơi phát hành Deskway, có kiểm chữ ký.", `<button class="btn primary" data-op="install" ${busy === "install" ? "disabled" : ""}>${busy === "install" ? "Đang tải…" : "Bật AI"}</button>`)}
    </div>
  </section>
  <section id="noi"><h2>Nối với AI</h2>
    <p class="lead">Lời bạn nhắn và chữ trên trang AI đang làm được gửi tới địa chỉ này. Tiền gọi API do nơi đó tính với bạn.</p>
    <div class="card">
      ${row("Kiểu API", "9router, Ollama, LM Studio, OpenRouter đều dùng kiểu OpenAI.", `<select id="provider">${[["openai", "OpenAI và tương thích"], ["anthropic", "Anthropic (Claude)"], ["gemini", "Google Gemini"]].map(([v, n]) => `<option value="${v}" ${c.provider === v ? "selected" : ""}>${n}</option>`).join("")}</select>`)}
      ${row("Địa chỉ", "Để trống thì dùng địa chỉ của hãng. Chương trình trên máy này viết dạng http://localhost:20128/v1.", `<input class="input" id="base" value="${esc(base)}" placeholder="${esc(A.base_default[c.provider])}" spellcheck="false" autocomplete="off">`)}
      ${row("Khoá API", A.has_key ? "Đã có khoá, mã hoá trên máy này. Dán khoá mới để thay." : "Được mã hoá trên máy này, chỉ gửi tới địa chỉ ở trên.", `<input class="input" id="key" type="password" placeholder="${A.has_key ? "••••••••" : "Dán khoá"}" autocomplete="off" spellcheck="false"><button class="btn" data-op="key">Lưu khoá</button>${A.has_key ? '<button class="btn quiet" data-op="nokey">Xoá</button>' : ""}`)}
      ${row("Mô hình", models.length ? `${models.length} mô hình dùng được.` : "Gõ tên, hoặc lấy danh sách từ địa chỉ trên.", `<input class="input" id="model" list="models" value="${esc(c.model)}" spellcheck="false" autocomplete="off"><datalist id="models">${models.map((m) => `<option value="${esc(m)}">`).join("")}</datalist><button class="btn" data-op="models" ${busy === "models" ? "disabled" : ""}>${busy === "models" ? "Đang nối…" : "Lấy danh sách"}</button>`)}
    </div>
  </section>
  <section id="luat"><h2>Giới hạn và trang cấm</h2>
    <p class="lead">Hết giới hạn thì AI dừng và hỏi bạn có làm tiếp không.</p>
    <div class="card">
      ${row("Số bước cho một việc", "Mỗi lần đọc, bấm, gõ là một bước.", `<select id="max_steps">${opts([15, 40, 80, 150], c.max_steps)}</select>`)}
      ${row("Số token cho một việc", "Mỗi bước gửi lại cả cuộc trò chuyện nên số này tăng nhanh.", `<select id="max_tokens">${opts([100000, 200000, 400000, 1000000, 3000000], c.max_tokens)}</select>`)}
      ${row("Ngân hàng, ví, chứng khoán, kho mật khẩu", `AI không bao giờ chạy ở ${A.never} trang này và mọi trang có tên ngân hàng.`, '<span class="tag">Luôn cấm</span>')}
      ${row("Trang cơ quan nhà nước (gov.vn)", "Tắt thì AI không đọc và không bấm ở các trang này.", `<button class="switch ${c.allow_gov ? "on" : ""}" id="allow_gov" role="switch" aria-checked="${!!c.allow_gov}" aria-label="Cho AI chạy ở trang gov.vn"></button>`)}
      ${row("Cấm thêm trang", c.blocked.length ? c.blocked.map((b) => `${esc(b)} <button class="btn quiet sm" data-un="${esc(b)}">Bỏ</button>`).join(" ") : "Ví dụ trang nội bộ cơ quan, hộp thư riêng.", `<input class="input" id="addblock" placeholder="tên miền" spellcheck="false" autocomplete="off"><button class="btn" data-op="block">Cấm</button>`)}
    </div>
  </section>`;
  const k = keep && document.getElementById(keep);
  if (k) k.focus();
}
const fmt = (n) => (n >= 1e6 ? `${n / 1e6} triệu` : n >= 1000 ? `${n / 1000} nghìn` : n);
const opts = (l, v) => [...new Set([...l, v])].sort((a, b) => a - b).map((n) => `<option value="${n}" ${n === v ? "selected" : ""}>${fmt(n)}</option>`).join("");

function save(patch) {
  const c = { ...A.config, ...patch };
  A.config = c;
  ai("save", { provider: c.provider, base: c.base, model: c.model, max_steps: +c.max_steps, max_tokens: +c.max_tokens, blocked: c.blocked, allow_gov: !!c.allow_gov });
}
document.addEventListener("change", (e) => {
  const id = e.target.id, v = e.target.value.trim();
  if (id === "provider") { models = []; save({ provider: v, base: "", model: "" }); }
  else if (id === "base") { models = []; save({ base: v }); }
  else if (id === "model") save({ model: v });
  else if (id === "max_steps" || id === "max_tokens") save({ [id]: +v });
});
function saveKey() { const i = $("#key"), v = i.value; i.value = ""; if (v.trim()) ai("key", { key: v.trim() }); }
function addBlock() { const v = $("#addblock").value.trim(); if (v) save({ blocked: [...A.config.blocked, v] }); }
document.addEventListener("keydown", (e) => { if (e.key !== "Enter") return; if (e.target.id === "key") saveKey(); if (e.target.id === "addblock") addBlock(); });
document.addEventListener("click", (e) => {
  const b = e.target.closest("button"); if (!b) return;
  if (b.dataset.un) return save({ blocked: A.config.blocked.filter((x) => x !== b.dataset.un) });
  if (b.id === "allow_gov") return save({ allow_gov: !A.config.allow_gov });
  switch (b.dataset.op) {
    case "install": ai("install"); break;
    case "open": ai("toggle"); break;
    case "rm?": removing = true; render(); break;
    case "rmno": removing = false; render(); break;
    case "rm": removing = false; ai("remove", { key: false }); break;
    case "rmkey": removing = false; models = []; ai("remove", { key: true }); break;
    case "key": saveKey(); break;
    case "nokey": ai("key", { key: "" }); break;
    case "models": ai("models"); break;
    case "block": addBlock(); break;
  }
});
theme(); send({ cmd: "refresh" }); ai("state");
