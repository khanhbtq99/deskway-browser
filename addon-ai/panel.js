// Giao diện bảng AI. Mọi chữ từ AI và từ trang đều vào bằng textContent: không có HTML, không có liên kết bấm được.
'use strict';

const $ = id => document.getElementById(id);
const log = $('log');
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
const wait = new Map();
let seq = 0, steps = null, state = {}, running = false;

const send = v => window.deskway && deskway.send(JSON.stringify(v));
function bridge(cmd, data) {
  if (cmd === 'stop' || cmd === 'finish') { send({ cmd }); return Promise.resolve(); }
  return new Promise((ok, no) => { const id = ++seq; wait.set(id, { ok, no }); send({ ...data, cmd, id }); });
}

function add(node) {
  const near = log.scrollHeight - log.scrollTop - log.clientHeight < 80;
  log.append(node);
  if (near || node.classList.contains('ask') || node.classList.contains('me')) log.scrollTop = log.scrollHeight;
  return node;
}
function endSteps() { if (steps) steps.classList.remove('now'); steps = null; }

// ---------------- Thẻ hỏi ----------------
const ASK = {
  site: a => ({ h: `Cho AI vào ${a.site} không?`, p: 'AI sẽ đọc được và bấm được trên trang này trong việc đang làm.', q: a.url && [['Địa chỉ', a.url]], yes: 'Cho vào' }),
  send: a => ({ h: 'Cho AI gửi hoặc lưu không?', yes: 'Cho phép' }),
  buy: a => ({ h: 'Cho AI bấm nút mua hoặc trả tiền không?', p: 'Bấm xong có thể mất tiền. Bạn xem lại món và số tiền trên trang trước.', yes: 'Bấm nút này' }),
  delete: a => ({ h: 'Cho AI xoá hoặc huỷ không?', p: 'Có thể không lấy lại được.', yes: 'Cho xoá' }),
  signin: a => ({ h: 'Cho AI bấm nút đăng nhập hoặc tài khoản không?', yes: 'Cho phép' }),
  accept: a => ({ h: 'Cho AI đồng ý thay bạn không?', p: 'Bạn đọc điều khoản hoặc quyền trên trang trước khi cho.', yes: 'Đồng ý' }),
  download: a => ({ h: 'Cho AI tải file này không?', yes: 'Cho tải' }),
  unknown: a => ({ h: 'Cho AI bấm chỗ này không?', p: 'Deskway không rõ nút này làm gì.', yes: 'Cho bấm' }),
  share: a => ({ h: `Đưa chữ này sang ${a.site} không?`, p: `Chữ này có thể lấy từ ${a.from.join(', ')}.`, q: [['Chữ sẽ đưa sang', a.text]], yes: 'Cho đưa sang' }),
  hidden: a => ({ h: 'Mở lại tab AI đang làm không?', p: `AI chỉ làm khi bạn thấy được trang. Tab: ${a.title}`, yes: 'Mở lại' }),
  takeover: a => ({ h: 'Để AI làm tiếp không?', p: 'Bạn vừa bấm hoặc gõ trên trang nên AI đã dừng tay.', yes: 'Làm tiếp', no: 'Để mình làm' }),
};
const asks = new Map();
function card(o, answer) {
  const c = el('section', 'ask');
  c.append(el('h2', '', o.h));
  if (o.p) c.append(el('p', '', o.p));
  for (const [k, v] of o.q || []) { const q = el('div', 'q'); q.append(el('b', '', k), document.createTextNode(v)); c.append(q); }
  const row = el('div', 'row'), yes = el('button', 'btn main', o.yes), no = el('button', 'btn', o.no || 'Không');
  // Thẻ vừa hiện thì nút chưa nhận bấm: tránh bấm nhầm khi đang bấm chỗ khác.
  yes.disabled = true; setTimeout(() => { yes.disabled = false; }, 600);
  const end = v => { c.className = 'ask done'; c.textContent = `${o.h.replace(/ không\?$/, '')}: ${v ? 'đã cho phép' : 'không cho'}`; answer(v); };
  yes.onclick = () => end(true); no.onclick = () => end(false);
  row.append(yes, no); c.append(row);
  return c;
}
function onAsk(a) {
  endSteps();
  const o = (ASK[a.kind] || ASK.unknown)(a);
  o.q = [...(o.q || [])];
  if (a.label) o.q.push([`Nút trên ${a.site}`, a.label]);
  if (a.href) o.q.push(['Địa chỉ', a.href]);
  for (const t of a.typed || []) o.q.push([`Đã gõ vào ${t.label}`, t.text]);
  const c = card(o, yes => { asks.delete(a.ask); send({ cmd: 'answer', ask: a.ask, yes }); });
  asks.set(a.ask, c); add(c);
}

// ---------------- Tin từ Deskway ----------------
window.__ai = {
  recv(m) {
    if (m.t === 'reply') { const w = wait.get(m.id); wait.delete(m.id); if (!w) return; if (m.ok) w.ok(m.data); else { const e = new Error(m.error); e.code = m.code; w.no(e); } }
    else if (m.t === 'step') { if (!steps) steps = add(el('div', 'steps now')); steps.append(el('div', '', m.text)); log.scrollTop = log.scrollHeight; }
    else if (m.t === 'ask') onAsk(m);
    else if (m.t === 'ask_done') { const c = asks.get(m.ask); if (c) c.remove(); asks.delete(m.ask); }
    else if (m.t === 'usage') { $('use').hidden = false; $('use').textContent = `${m.steps}/${m.max_steps} bước, ${num(m.tokens)}/${num(m.max_tokens)} token`; }
    else if (m.t === 'theme') { document.documentElement.dataset.theme = m.dark ? 'dark' : 'light'; if (m.bg) document.documentElement.style.setProperty('--bg', m.bg); }
    else if (m.t === 'tab') refresh();
    else if (m.t === 'stopped') { for (const c of asks.values()) c.remove(); asks.clear(); }
  },
};
const num = n => n < 1000 ? String(n) : n < 1e6 ? `${Math.round(n / 1000)}k` : `${(n / 1e6).toFixed(1)}M`;

// ---------------- Cuộc trò chuyện ----------------
const agent = new Agent(bridge, {
  say: t => { endSteps(); add(el('div', 'ai', t)); },
  error: e => {
    endSteps(); add(el('div', 'err', e.message || String(e)));
    if (e.code === 'consent' || e.code === 'setup') refresh(true);
  },
  limit: msg => new Promise(ok => {
    endSteps();
    const c = add(card({ h: 'Làm tiếp không?', p: `${msg} Làm tiếp sẽ tốn thêm token.`, yes: 'Làm tiếp', no: 'Dừng ở đây' }, ok));
    limitCard = { c, ok };
  }),
  busy: on => { running = on; $('stop').hidden = !on; document.querySelector('.box').hidden = on; $('new').disabled = on; if (!on) { endSteps(); $('in').focus(); } refresh(); },
});
let limitCard = null;

function submit() {
  const t = $('in').value.trim();
  if (!t || running || !state.ready || !state.consented) return;
  const h = log.querySelector('.hello'); if (h) h.remove();
  $('in').value = ''; size();
  add(el('div', 'me', t));
  agent.send(t);
}
function size() { const i = $('in'); i.style.height = 'auto'; i.style.height = i.scrollHeight + 'px'; $('go').disabled = !i.value.trim(); }

function hello() {
  const h = el('div', 'hello');
  if (!state.ready) {
    h.append(el('h1', '', 'Chưa nối với AI nào'), el('p', '', 'Chọn địa chỉ API, dán khoá và chọn mô hình trong trang cài đặt AI. Khoá được mã hoá trên máy này.'));
    const b = el('button', 'btn main', 'Mở cài đặt AI'); b.onclick = () => send({ cmd: 'settings' });
    const r = el('div', 'row'); r.append(b); h.append(r);
  } else if (!state.consented) {
    h.append(el('h1', '', 'Trước khi dùng lần đầu'));
    const ul = el('ul');
    const li = (b, t) => { const l = el('li'); l.append(el('b', '', b + ' '), document.createTextNode(t)); ul.append(l); };
    li('Gửi đi:', 'lời bạn nhắn và chữ trên trang AI đang làm, kể cả chữ trong ô nhập thường.');
    li('Gửi tới:', state.local ? `${state.target}, chương trình trên máy này. Nó có thể chuyển tiếp cho hãng AI bạn đã nối.` : `${state.target}.`);
    li('Không gửi:', 'mật khẩu, cookie, số thẻ, tab riêng tư, file trên máy.');
    li('Luôn hỏi trước:', 'khi gửi, mua, xoá, đăng nhập và khi sang trang khác.');
    h.append(ul);
    const b = el('button', 'btn main', 'Đồng ý, bắt đầu dùng'); b.onclick = async () => { state = await bridge('consent'); paint(true); };
    const r = el('div', 'row'); r.append(b); h.append(r);
  } else if (state.refused) {
    h.append(el('h1', '', 'AI không chạy ở trang này'), el('p', '', `Đây là ${state.refused}. Mở trang khác rồi nhắn cho AI.`));
  } else {
    h.append(el('h1', '', state.site ? `AI sẽ làm trên ${state.site}` : 'Bạn cần làm gì?'), el('p', '', 'Ví dụ: tóm tắt trang này, tìm tai nghe dưới 500 nghìn, điền giúp mẫu này theo thông tin mình đưa.'));
  }
  return h;
}
function paint(force) {
  const w = document.querySelector('.where');
  w.classList.toggle('on', running);
  $('where').textContent = running ? 'AI đang làm' : 'Trợ lý AI';
  $('where2').textContent = state.site ? (state.refused ? `${state.site}: AI không chạy ở đây` : state.site) : '';
  const old = log.querySelector('.hello');
  const blocked = !(state.ready && state.consented);
  if (old || !log.children.length || force || blocked) { if (old) old.remove(); if (!agent.history.length || !state.ready || !state.consented) add(hello()); }
  $('in').disabled = !(state.ready && state.consented);
  size();
}
async function refresh(force) { try { state = await bridge('state'); paint(force); } catch (e) { /* bảng đang đóng */ } }

$('go').onclick = submit;
$('in').oninput = size;
$('in').onkeydown = e => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); submit(); } };
$('stop').onclick = () => { agent.stop(); if (limitCard) { limitCard.c.remove(); limitCard.ok(false); limitCard = null; } add(el('div', 'note', 'Đã dừng.')); };
$('new').onclick = () => { if (running) return; agent.reset(); log.replaceChildren(); $('use').hidden = true; endSteps(); refresh(true); };
$('set').onclick = () => send({ cmd: 'settings' });
$('close').onclick = () => send({ cmd: 'close' });
addEventListener('focus', () => refresh());
refresh(true);
