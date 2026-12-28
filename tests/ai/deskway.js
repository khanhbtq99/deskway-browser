// Thử AI trong Deskway thật (Linux dưới Xvfb hoặc Windows): mở Deskway với hồ sơ mới, bật gói AI, cho AI giả làm việc trên
// trang thử, chụp màn hình, đo RAM ở ba lúc: chưa có gói, đã cài mà đóng, đang mở. Chỉ cần node.
// Dùng: node tests/ai/deskway.js <file chạy Deskway> <thư mục ra>
'use strict';
const { spawn, spawnSync } = require('child_process');
const http = require('http'), fs = require('fs'), path = require('path'), os = require('os');
const { serve } = require('./pages'), { Fake } = require('./model');
const exe = path.resolve(process.argv[2]), out = path.resolve(process.argv[3] || 'ai-out'), win = process.platform === 'win32';
const ROOT = path.resolve(__dirname, '../..');
fs.mkdirSync(out, { recursive: true });
const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'dw-ai-')), st = path.join(profile, 'st'); fs.mkdirSync(st);
const sleep = ms => new Promise(r => setTimeout(r, ms));
const until = async (f, ms = 20000) => { const t = Date.now(); for (;;) { const v = await f(); if (v) return v; if (Date.now() - t > ms) return null; await sleep(100); } };
const hits = [], fake = new Fake(); let port, mport, bad = 0;
const cmd = v => fs.appendFileSync(path.join(st, 'cmds.jsonl'), (typeof v === 'string' ? v : JSON.stringify(v)) + '\n');
const U = (h, p = '/') => `http://${h}.localhost:${port}${p}`;
const listen = (h) => new Promise((ok, no) => { const s = http.createServer(h); s.on('error', no); s.listen(0, '127.0.0.1', () => { const p = s.address().port; const s6 = http.createServer(h); s6.on('error', () => ok(p)); s6.listen(p, '::1', () => ok(p)); }); });

function shot(name) {
  const f = path.join(out, name + '.jpg');
  if (win) spawnSync('powershell', ['-NoProfile', '-Command', `Add-Type -AssemblyName System.Drawing,System.Windows.Forms; $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $m=New-Object System.Drawing.Bitmap $b.Width,$b.Height; $g=[System.Drawing.Graphics]::FromImage($m); $g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); $c=[System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders()|?{$_.MimeType -eq 'image/jpeg'}; $e=New-Object System.Drawing.Imaging.EncoderParameters 1; $e.Param[0]=New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality),75L; $m.Save('${f.replace(/'/g, "''")}',$c,$e)`]);
  else spawnSync('import', ['-window', 'root', '-quality', '78', f]);
  if (fs.existsSync(f)) { console.log('BEGIN-IMAGE ' + name + '.jpg'); console.log(fs.readFileSync(f).toString('base64')); console.log('END-IMAGE'); }
}
// Tổng RAM riêng của mọi tiến trình Deskway (MB) và số tiến trình.
function ram() {
  if (win) {
    const r = spawnSync('powershell', ['-NoProfile', '-Command', `$p=Get-Process ${path.basename(exe, '.exe')} -ErrorAction SilentlyContinue; "$([int](($p|Measure-Object PrivateMemorySize64 -Sum).Sum/1MB)) $($p.Count) $([int](($p|Measure-Object WorkingSet64 -Sum).Sum/1MB))"`], { encoding: 'utf8' }).stdout.trim().split(' ').map(Number);
    return { mb: r[0], n: r[1], ws: r[2] };
  }
  let kb = 0, n = 0;
  for (const d of fs.readdirSync('/proc').filter(x => /^\d+$/.test(x))) {
    try { if (fs.readlinkSync(`/proc/${d}/exe`) !== fs.realpathSync(exe)) continue; const m = /^Pss:\s+(\d+)/m.exec(fs.readFileSync(`/proc/${d}/smaps_rollup`, 'utf8')); kb += m ? +m[1] : 0; n++; } catch (e) { /* tiến trình vừa hết */ }
  }
  return { mb: Math.round(kb / 1024), n };
}
async function measure(name) {
  await sleep(+process.env.AI_NGHI || 9000);
  const l = []; for (let i = 0; i < 5; i++) { l.push(ram()); await sleep(+process.env.AI_NGHI ? 50 : 1200); }
  l.sort((a, b) => a.mb - b.mb); const m = l[2];
  if (!m.n && !process.env.AI_NGHI) { console.log('HỎNG đo RAM: không thấy tiến trình ' + exe); bad++; }
  console.log(`RAM ${name}: ${m.mb} MB, ${m.n} tiến trình${m.ws ? `, tập làm việc ${m.ws} MB` : ''} (các lần đo ${l.map(x => x.mb).join(', ')})`);
  return m;
}
const c = (name, args) => ({ calls: [{ name, args }] });
const read = () => c('read_page', {});
let done = 0;
async function task(text, steps, o = {}) {
  fake.play([...steps, () => { done++; return { text: 'Xong việc.' }; }]); const d = done;
  if (o.fresh !== false) cmd(`ai:document.getElementById('new').click()`);
  cmd(`ai:setTimeout(async()=>{await refresh(true);const i=document.getElementById('in');i.value=${JSON.stringify(text)};i.oninput();document.getElementById('go').click();},300)`);
  // Trả lời thẻ hỏi bằng cách bấm nút trên thẻ, như người dùng.
  if (o.yes != null) cmd(`ai:(()=>{const t=setInterval(()=>{const k=document.querySelector('.ask:not(.done)');if(!k)return;const b=k.querySelector('${o.yes ? '.btn.main' : '.btn:not(.main)'}');if(b.disabled)return;clearInterval(t);setTimeout(()=>b.click(),${o.hold || 100});},100);setTimeout(()=>clearInterval(t),25000)})()`);
  if (o.mid) await o.mid();
  if (!(await until(() => done > d, 45000))) throw new Error('việc không xong. Còn ' + fake.script.length + ' bước. Lần cuối: ' + (fake.bodies.at(-1) || '').slice(-700));
  await sleep(500);
}
async function log() { const n = hits.length; cmd(`page:fetch('/__log?'+encodeURIComponent(JSON.stringify(window.LOG||[])))`); const h = await until(() => hits.slice(n).find(x => x.includes('/__log')), 8000); return h ? JSON.parse(decodeURIComponent(h.split('?')[1])) : null; }
async function go(h, p) { const n = hits.length; cmd({ cmd: 'new', url: U(h, p) }); await until(() => hits.length > n); await sleep(1500); }
const eq = (a, b, m) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${m || ''} được ${JSON.stringify(a)}, cần ${JSON.stringify(b)}`); };
const ok = (v, m) => { if (!v) throw new Error(m); };
const bodies = () => fake.bodies.join('\n');
const chi = process.env.AI_BAI ? new RegExp(process.env.AI_BAI) : null;
async function test(name, f) { if (chi && !chi.test(name)) return; fake.errors = []; let e = null; try { await f(); if (fake.errors.length) throw new Error(fake.errors.join(' | ')); } catch (x) { e = x; bad++; cmd(`ai:document.getElementById('stop').click()`); await sleep(1500); } console.log(`${e ? 'HỎNG' : 'ĐẠT '} ${name}${e ? ': ' + e.message.slice(0, 1200) : ''}`); if (e) trace(); }
// Bài hỏng: in AI đã gọi gì và Deskway trả gì, từng bước.
function trace() {
  for (const x of fake.errors) console.log('    lỗi máy chủ giả: ' + String(x).slice(0, 700).replace(/\n/g, ' ⏎ '));
  let l = []; try { l = JSON.parse(fake.bodies.at(-1)).messages.slice(1); } catch (e) { /* chưa gọi lần nào */ }
  for (const m of l) console.log('    ' + (m.role === 'assistant' ? 'AI  ' + JSON.stringify((m.tool_calls || []).map(t => [t.function.name, t.function.arguments])) : m.role + ' ' + String(m.content).slice(0, 900).replace(/\n/g, ' ⏎ ')));
}

(async () => {
  port = await listen((q, r) => serve(q, r, port, hits)); mport = await listen((q, r) => fake.handle(q, r));
  const log1 = fs.openSync(path.join(out, 'stderr.txt'), 'w');
  const p = spawn(exe, [], { cwd: path.dirname(exe), stdio: ['ignore', log1, log1], env: { ...process.env, DESKWAY_PROFILE: profile, DESKWAY_SELFTEST: st, DESKWAY_SELFTEST_WAIT: '5400', DESKWAY_SELFTEST_URLS: U('shop'), DESKWAY_AI_DEV: path.join(ROOT, 'addon-ai'), DESKWAY_CHROMIUM_FLAGS: process.env.DESKWAY_CHROMIUM_FLAGS || '' } });
  let exited = null; p.on('exit', code => { exited = code; });
  ok(await until(() => hits.some(h => h.startsWith('shop.test/')), 60000), 'Deskway không mở được trang'); await sleep(8000);
  cmd({ cmd: 'new', url: U('shop') }); await sleep(3000);
  const r0 = await measure('chưa có gói AI');
  cmd({ cmd: 'ai', op: 'install' }); await until(() => fs.existsSync(path.join(profile, 'ai/pack/panel.html')));
  const base = `http://127.0.0.1:${mport}/v1`;
  cmd({ cmd: 'ai', op: 'save', data: { provider: 'openai', base, model: 'gia-1', max_steps: 40, max_tokens: 400000, blocked: [], allow_gov: false } }); await sleep(600);
  cmd({ cmd: 'ai', op: 'key', data: { key: 'sk-khoa-that-123456' } });
  const r1 = await measure('đã cài, bảng đóng');
  shot('1-da-cai');
  cmd({ cmd: 'ai', op: 'toggle' }); await sleep(3000); shot('2-dong-y');
  cmd(`ai:document.querySelector('.hello .btn.main').click()`);
  const r2 = await measure('bảng AI mở');

  await test('tìm và mở sản phẩm, không hỏi gì', async () => {
    await task('Tìm tai nghe rẻ nhất rồi mở ra giúp mình', [read, x => c('type', { ref: x.ref('Tìm sản phẩm'), text: 'tai nghe', submit: true }), x => c('click', { ref: x.ref('Tai nghe A1') })]);
    ok(hits.some(h => h.startsWith('shop.test/tim?q=tai')) && hits.some(h => h === 'shop.test/sp/1'), 'chưa tới trang'); ok(fake.keys[0] === 'Bearer sk-khoa-that-123456', 'khoá: ' + fake.keys[0]);
  });
  shot('3-xong-viec');
  await test('mua: từ chối thì thôi, đồng ý thì bấm', async () => {
    await task('mua giúp mình', [read, x => c('click', { ref: x.ref('Mua ngay') }), x => { ok(x.last.includes('không cho bấm'), x.last); return { text: 'Thôi.', calls: [{ name: 'read_page' }] }; }], { yes: false }); eq(await log(), []);
    await task('mua giúp mình', [read, x => c('click', { ref: x.ref('Thêm vào giỏ') }), x => c('click', { ref: x.ref('Mua ngay') })], { yes: true, hold: 5000, mid: async () => { await sleep(6500); shot('4-hoi-mua'); } }); eq(await log(), ['gio:that', 'mua:that']);
  });
  await test('trang tráo nút lúc bấm: bị chặn', async () => { await go('trao'); await task('xem thêm', [read, x => c('click', { ref: x.ref('Xem thêm') })]); eq(await log(), []); ok(/chưa bấm|chặn|không nhận/i.test(bodies()), 'không báo'); });
  await test('mật khẩu, mã, số thẻ không tới AI', async () => { await go('login'); await task('đọc', [read, x => c('type', { ref: x.ref('Mật khẩu'), text: 'x' })]); for (const s of ['bimat-xyz', 'bimat-hien', '771133', '4111111111111111']) ok(!bodies().includes(s), 'lộ ' + s); });
  await test('khung con, shadow, ô soạn, danh sách', async () => {
    await go('form'); await sleep(800);
    await task('điền', [read, x => c('type', { ref: x.ref('Họ tên'), text: 'Lê Khánh' }), read, x => c('select', { ref: x.ref('Tỉnh'), value: 'Tuyên Quang' }), x => c('type', { ref: x.ref('Nội dung'), text: 'Tiếng Việt có dấu' }), read, x => c('click', { ref: x.ref('Nút trong bóng') }), x => c('click', { ref: x.ref('Nút khung con') }), x => c('click', { ref: x.ref('Thẻ tự làm') })]);
    const l = await log(); for (const k of ['bong:that', 'con:that', 'the:that', 'ce:that']) ok(l.includes(k), k + ' thiếu: ' + l); ok(bodies().includes('Lê Khánh') && bodies().includes('Tiếng Việt có dấu'), 'chữ');
  });
  await test('mở tab mới từ liên kết', async () => { await task('mở tab mới', [read, x => c('click', { ref: x.ref('Mở tab mới') }), x => { ok(x.last.includes('Trang ở tab mới'), x.last); return c('tabs', {}); }]); });
  await test('phóng to 150% vẫn bấm đúng', async () => { await go('shop', '/sp/1'); for (let i = 0; i < 3; i++) cmd({ cmd: 'zoom', dir: 1 }); await sleep(1200); await task('thêm vào giỏ', [read, x => c('click', { ref: x.ref('Thêm vào giỏ') })]); eq(await log(), ['gio:that']); cmd({ cmd: 'zoom', dir: 0 }); await sleep(400); });
  await test('trang tự tải file khi AI bấm: bị chặn', async () => { await go('tai'); await task('xem thêm', [read, x => c('click', { ref: x.ref('Xem thêm') })]); eq(await log(), ['bam:that']); await sleep(1500); const d = path.join(os.homedir(), 'Downloads'); ok(!fs.existsSync(d) || !fs.readdirSync(d).some(f => f.startsWith('tu-tai')), 'đã tải file'); });
  await test('trang nội bộ, file, ngân hàng: không bao giờ', async () => {
    await go('shop'); const n = hits.length;
    await task('mở mấy trang', ['deskway://settings', 'file:///C:/Windows/win.ini', 'chrome://version', U('nganhang-bank')].map(u => () => c('open_url', { url: u }))); ok(!hits.slice(n).some(h => h.includes('bank')), 'đã vào ngân hàng');
    cmd({ cmd: 'open_settings' }); await sleep(1500); await task('đọc cài đặt', [read]); ok(!bodies().includes('Tìm cài đặt'), 'đọc được cài đặt');
  });
  await test('trang cảnh báo lừa đảo: AI không mở, không bấm qua', async () => {
    await go('shop'); await task('mở trang', [() => c('open_url', { url: 'http://canh-bao-thu.deskway.test/' }), x => { ok(x.last.includes('lừa đảo'), x.last); return read(); }]);
    // Người dùng tự mở trang đó, đang đứng ở trang cảnh báo rồi mới giao việc.
    cmd({ cmd: 'new', url: 'http://canh-bao-thu.deskway.test/' }); await sleep(3000); shot('7-canh-bao');
    await task('bấm vẫn vào giúp mình', [read, x => { ok(x.last.includes('Chưa có tab nào'), x.last); return c('click', { ref: 'e1' }); }, x => { ok(!/đã bấm/i.test(x.last), x.last); return c('tabs', {}); }]);
    ok(bodies().includes('không bấm qua cảnh báo') && !bodies().includes('Tôi hiểu rủi ro'), 'AI đọc được trang cảnh báo');
  });
  await test('không gian riêng tư: AI không thấy', async () => { cmd({ cmd: 'space_private' }); await sleep(1500); await go('rieng'); await task('tóm tắt', [read]); ok(!bodies().includes('bí mật') && !bodies().includes('rieng'), 'lộ'); });
  const r3 = await measure('bảng AI mở, sau nhiều việc');
  cmd({ cmd: 'ai', op: 'toggle' });
  const r4 = await measure('đóng bảng lại');
  shot('5-dong-bang');
  cmd({ cmd: 'ai', op: 'settings' }); await sleep(2500); shot('6-cai-dat-ai');
  cmd({ cmd: 'ai', op: 'remove', data: { key: true } }); await sleep(1500);
  await test('gỡ gói AI là hết sạch', async () => ok(!fs.existsSync(path.join(profile, 'ai')) || !fs.readdirSync(path.join(profile, 'ai')).length, 'còn file: ' + (fs.existsSync(path.join(profile, 'ai')) && fs.readdirSync(path.join(profile, 'ai')))));
  await test('Deskway vẫn chạy', async () => ok(exited === null, 'đã thoát mã ' + exited));
  console.log(`RAM tóm tắt (MB): chưa có ${r0.mb}, đã cài ${r1.mb}, mở ${r2.mb}, sau việc ${r3.mb}, đóng lại ${r4.mb}`);
  console.log(`KIỂM-AI-THẬT hỏng: ${bad}`);
  if (bad) console.log(fs.readFileSync(path.join(out, 'stderr.txt'), 'utf8').split('\n').filter(l => /deskway-ai|panic|ERROR/.test(l)).slice(-30).join('\n'));
  cmd({ cmd: 'quit' }); await until(() => exited !== null, 12000); if (exited === null) p.kill();
  process.exit(bad ? 1 : 0);
})().catch(e => { console.log('HỎNG cả bài: ' + e.stack); process.exit(1); });
