// Hai bài đo riêng cho Deskway thật, mỗi cảnh một tiến trình và một hồ sơ mới nên cảnh này hỏng không kéo cảnh khác:
//   node tests/ai/do.js vang <Deskway>  : làm đủ việc thường ngày khi bảng AI mở, đóng, chưa cài; báo bước nào làm Deskway văng.
//   node tests/ai/do.js ram  <Deskway>  : RAM chưa có gói AI / đã cài mà đóng / đang mở, nhiều lượt xen kẽ, cùng một thời điểm sau khi mở.
'use strict';
const { spawn, spawnSync } = require('child_process');
const http = require('http'), fs = require('fs'), path = require('path'), os = require('os');
const { serve } = require('./pages'), { Fake } = require('./model');
const [mode, exeArg] = process.argv.slice(2), exe = path.resolve(exeArg), win = process.platform === 'win32';
const ROOT = path.resolve(__dirname, '../..'), T = +process.env.AI_NHANH ? 0.1 : 1;
const sleep = ms => new Promise(r => setTimeout(r, ms * T));
const until = async (f, ms) => { const t = Date.now(); for (;;) { const v = f(); if (v) return v; if (Date.now() - t > ms) return null; await new Promise(r => setTimeout(r, 100)); } };
const listen = h => new Promise((ok, no) => { const s = http.createServer(h); s.on('error', no); s.listen(0, '127.0.0.1', () => { const p = s.address().port, s6 = http.createServer(h); s6.on('error', () => ok(p)); s6.listen(p, '::1', () => ok(p)); }); });
const hits = [], fake = new Fake(); let port, mport;

async function open() {
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'dw-do-')), st = path.join(profile, 'st'), err = path.join(profile, 'stderr.txt'); fs.mkdirSync(st);
  fs.writeFileSync(err, ''); const fd = fs.openSync(err, 'a'), n = hits.length;
  const p = spawn(win ? 'pwsh' : exe, win ? ['-NoProfile', '-File', path.join(__dirname, 'mo.ps1'), exe, err] : [], { cwd: path.dirname(exe), stdio: win ? 'ignore' : ['ignore', fd, fd], env: { ...process.env, DESKWAY_PROFILE: profile, DESKWAY_SELFTEST: st, DESKWAY_SELFTEST_WAIT: '5400', DESKWAY_SELFTEST_URLS: U('shop'), DESKWAY_AI_DEV: path.join(ROOT, 'addon-ai') } });
  const d = { p, profile, code: null, st, cmd: v => fs.appendFileSync(path.join(st, 'cmds.jsonl'), (typeof v === 'string' ? v : JSON.stringify(v)) + '\n'), err: () => fs.readFileSync(err, 'utf8') };
  p.on('exit', (c, s) => { d.code = c === null ? s : c; });
  if (!(await until(() => hits.length > n || d.code !== null, 60000))) throw new Error('Deskway không mở được trang');
  await sleep(5000);
  return d;
}
async function close(d) { if (d.code === null) { d.cmd({ cmd: 'quit' }); await until(() => d.code !== null, 12000); if (d.code === null) { if (win) spawnSync('taskkill', ['/F', '/T', '/IM', path.basename(exe)]); else d.p.kill('SIGKILL'); } } await new Promise(r => setTimeout(r, 1500)); }
const U = (h, p = '/') => `http://${h}.localhost:${port}${p}`;
async function ai(d, on) {
  d.cmd({ cmd: 'ai', op: 'install' }); if (!(await until(() => fs.existsSync(path.join(d.profile, 'ai/pack/panel.html')), 15000))) throw new Error('không cài được gói AI');
  d.cmd({ cmd: 'ai', op: 'save', data: { provider: 'openai', base: `http://127.0.0.1:${mport}/v1`, model: 'gia-1', max_steps: 40, max_tokens: 400000, blocked: [], allow_gov: false } });
  await sleep(800); d.cmd({ cmd: 'ai', op: 'key', data: { key: 'sk-khoa-that-123456' } }); await sleep(800);
  if (on) { d.cmd({ cmd: 'ai', op: 'toggle' }); await sleep(3000); d.cmd(`ai:document.querySelector('.hello .btn.main').click()`); await sleep(800); }
}
async function task(d) {
  let done = false; fake.play([() => ({ calls: [{ name: 'read_page', args: {} }] }), () => { done = true; return { text: 'Xong.' }; }]);
  d.cmd(`ai:(async()=>{await refresh(true);const i=document.getElementById('in');i.value='đọc';i.oninput();document.getElementById('go').click();})()`);
  await until(() => done || d.code !== null, 15000); await sleep(1000);
}

// ---------------- Văng khi mở không gian riêng tư ----------------
const priv = [['mở không gian riêng tư', d => d.cmd({ cmd: 'space_private' })], ['mở tab trong đó', d => d.cmd({ cmd: 'new', url: U('rieng') })], ['mở tab thứ hai', d => d.cmd({ cmd: 'new', url: U('shop') })], ['về không gian đầu', d => d.cmd({ cmd: 'space_switch', space: 1 })], ['vào lại', d => d.cmd({ cmd: 'space_private' })]];
const many = d => Promise.all([]).then(async () => { for (const h of ['login', 'form', 'tai', 'trao']) { d.cmd({ cmd: 'new', url: U(h) }); await sleep(1500); } d.cmd({ cmd: 'open_settings' }); await sleep(1500); });
const CANH = {
  'A không có AI': [null, priv],
  'B không có AI, nhiều tab và trang cài đặt trước đó': [many, priv],
  'C đã cài AI, bảng đóng': [d => ai(d, false), priv],
  'D bảng AI mở, chưa giao việc': [d => ai(d, true), priv],
  'E bảng AI mở, đã làm một việc': [async d => { await ai(d, true); await task(d); }, [...priv.slice(0, 2), ['giao việc trong không gian riêng tư', task], ...priv.slice(2)]],
  'F bảng AI mở, nhiều tab và trang cài đặt trước đó': [async d => { await ai(d, true); await task(d); await many(d); }, [...priv.slice(0, 2), ['giao việc trong không gian riêng tư', task]]],
  'G bảng AI mở, không gian thường mới, đổi màu nền': [d => ai(d, true), [['thêm không gian', d => d.cmd({ cmd: 'space_add', name: 'Mới', icon: 'work', color: 'green' })], ['mở tab', d => d.cmd({ cmd: 'new', url: U('shop') })], ['nền sáng', d => d.cmd({ cmd: 'settings', patch: { theme: 'light' } })], ['nền tối', d => d.cmd({ cmd: 'settings', patch: { theme: 'dark' } })]]],
};
const C = (what, ...cmds) => [what, async d => { for (const c of cmds) { d.cmd(c); await sleep(1200); } }];
const S = patch => ({ cmd: 'settings', patch }), T1 = { cmd: 'ai', op: 'toggle' };
// Bề rộng trang phải đứng yên khi bảng AI mở: nhảy qua lại thì chữ nhảy dòng và cú bấm rơi nhầm chỗ.
const rong = [['bề rộng trang đứng yên 4 giây', async d => {
  d.cmd({ cmd: 'new', url: U('form') }); await sleep(3000);
  d.cmd(`page:window.RS=[innerWidth];addEventListener('resize',()=>RS.push(innerWidth))`); await sleep(4000);
  const n = hits.length; d.cmd(`page:fetch('/__log?'+RS.join(','))`); const h = await until(() => hits.slice(n).find(x => x.includes('/__log?')), 6000);
  const l = h ? h.split('?')[1].split(',') : []; if (!h || l.length > 1) d.sai = `trang đổi bề rộng ${l.length - 1} lần: ${l.slice(0, 12).join(', ')}`;
  return h ? `trang rộng ${l[0]}` : 'không đọc được';
}]];
// Số của các tab đang có, đọc từ trạng thái Deskway ghi ra cho bài thử.
async function tabs(d) {
  const f = path.join(d.st, 'state.json'); fs.rmSync(f, { force: true }); d.cmd('probe');
  if (!(await until(() => fs.existsSync(f), 8000))) return []; await sleep(300);
  const s = JSON.parse(fs.readFileSync(f, 'utf8')).space, l = [...s.pinned]; for (const i of s.items) l.push(...(i.kind === 'tab' ? [i.tab] : i.tabs || [])); return l.map(t => t.id);
}
const nen = C('đổi nền sáng tối ba lần', ...[1, 2, 3].flatMap(() => [S({ theme: 'light' }), S({ theme: 'dark' })]));
Object.assign(CANH, {
  'N bảng AI mở, chia màn hình': [d => ai(d, true), [['chia đôi', async d => { d.cmd({ cmd: 'new', url: U('form') }); await sleep(2500); const t = await tabs(d); d.cmd({ cmd: 'split', tab: t[0] }); await sleep(2500); if (t.length < 2) d.sai = 'không đủ tab để chia'; }], nen, C('đóng mở bảng AI', T1, T1), ['giao việc', task], C('thôi chia', { cmd: 'unsplit' })]],
  'O bảng AI mở, thanh lệnh nổi': [async d => { await ai(d, true); d.cmd(S({ bar_top: true })); await sleep(2000); }, [['mở thanh lệnh', d => d.cmd(`ui:openBar('go')`)], nen, ['đóng mở thanh lệnh', async d => { for (let i = 0; i < 3; i++) { d.cmd('ui:closeBar()'); await sleep(700); d.cmd(`ui:openBar('new')`); await sleep(700); } }], C('đóng bảng AI khi thanh đang mở', T1, T1), ['đóng thanh lệnh', d => d.cmd('ui:closeBar()')], ['giao việc', task]]],
  'P bảng AI mở, đổi nền ngay trong Cài đặt': [d => ai(d, true), [C('mở Cài đặt', { cmd: 'open_settings' }), nen, C('trang AI', { cmd: 'ai', op: 'settings' }), nen]],
  'H bảng AI mở, trang tab mới': [d => ai(d, true), [C('mở trang tab mới', { cmd: 'new' }), C('mở thêm hai trang tab mới', { cmd: 'new' }, { cmd: 'new' })]],
  'I bảng AI mở, chỉ đổi màu nền': [d => ai(d, true), [C('nền sáng', S({ theme: 'light' })), C('nền tối', S({ theme: 'dark' }))]],
  'J bảng AI mở, xem nhanh và mặt bàn': [d => ai(d, true), [['xem nhanh', d => d.cmd({ cmd: 'glance', url: U('form') })], C('đóng xem nhanh', { cmd: 'peek_close' }), C('mặt bàn', { cmd: 'desk', on: true }, { cmd: 'desk', on: false })]],
  'K bảng AI mở, đổi bố cục': [d => ai(d, true), [C('thanh bên sang phải rồi về trái', S({ sidebar_right: true }), S({ sidebar_right: false })), C('thu gọn', S({ compact: true }), S({ compact: false })), C('chỉ biểu tượng', S({ sidebar_icons: true }), S({ sidebar_icons: false })), C('thanh địa chỉ trên trang', S({ bar_top: true }), S({ bar_top: false }))]],
  'L đóng mở bảng AI nhiều lần': [d => ai(d, true), [C('đóng mở sáu lần', T1, T1, T1, T1, T1, T1), ['đóng khi AI đang làm', async d => { fake.delay = 2500; const t = task(d); await sleep(1500); d.cmd(T1); await sleep(4000); fake.delay = 0; await t; }], C('mở lại', T1), ['giao việc', task]]],
  'M bảng AI mở, cửa sổ thứ hai và xoá không gian': [d => ai(d, true), [C('mở cửa sổ thứ hai', { cmd: 'new_window' }), C('đóng cửa sổ thứ hai', { cmd: 'close_window', win: 1 }), C('bảng AI trong lúc đó', T1, T1), C('xoá không gian riêng tư', { cmd: 'space_private' }, { cmd: 'space_switch', space: 1 }), ['giao việc', task]]],
  'W bảng AI mở, bề rộng trang': [d => ai(d, true), rong],
  'V bảng AI đóng, bề rộng trang': [null, rong],
});
const twice = d => (d.err().match(/Observers can only be added once/g) || []).length;
async function vang() {
  const only = process.env.AI_CANH ? process.env.AI_CANH.split('') : null, vong = +(process.env.AI_VONG || 2); let bad = 0; const shown = new Set();
  if (win) spawnSync('pwsh', ['-NoProfile', '-Command', `. ./ci/win-dumps.ps1; Enable-DwDumps`], { cwd: ROOT, stdio: 'inherit' });
  for (let v = 1; v <= vong; v++) for (const [name, [pre, steps]] of Object.entries(CANH)) {
    if (only && !only.includes(name[0])) continue;
    let d, dead = '';
    try {
      d = await open(); if (pre) await pre(d);
      const base = twice(d); let seen = base; const notes = base ? [`chuẩn bị: ${base} lần báo observer`] : [];
      if (d.code !== null) dead = 'lúc chuẩn bị';
      for (const [what, f] of steps) { if (dead) break; const g = await f(d); if (typeof g === 'string') notes.push(g); await sleep(2500); const n = twice(d); if (n > seen) notes.push(`${what}: báo observer`); seen = n; if (d.code !== null) dead = what; }
      if (!dead) { d.cmd({ cmd: 'quit' }); await until(() => d.code !== null, 12000); if (d.code !== 0) { dead = 'thoát'; } }
      if (d.sai) bad++;
      console.log(`${dead ? 'VĂNG' : d.sai ? 'SAI ' : 'ỔN  '} lượt ${v} ${name}${dead ? `: sau bước «${dead}», mã ${d.code}` : ''}${d.sai ? ': ' + d.sai : ''}${notes.length ? ' [' + notes.join('; ') + ']' : ''}`);
    } catch (e) { bad++; console.log(`HỎNG lượt ${v} ${name}: ${e.message}`); }
    if (dead) {
      bad++; console.log(d.err().split('\n').slice(-14).map(l => '    ' + l.slice(0, 300)).join('\n'));
      if (win && !shown.has(name[0])) shown.add(name[0]), spawnSync('pwsh', ['-NoProfile', '-Command', `. ./ci/win-dumps.ps1; Show-DwCrash '${name[0]}${v}'`], { cwd: ROOT, stdio: 'inherit' });
    }
    if (d) await close(d);
  }
  console.log(`KIỂM-VĂNG hỏng: ${bad}`); return bad;
}

// ---------------- RAM ----------------
function ram() {
  if (win) { const r = spawnSync('powershell', ['-NoProfile', '-Command', `$p=Get-Process ${path.basename(exe, '.exe')} -ErrorAction SilentlyContinue; "$(($p|Measure-Object PrivateMemorySize64 -Sum).Sum/1MB) $($p.Count)"`], { encoding: 'utf8' }).stdout.trim().replace(/,/g, '.').split(' ').map(Number); return { mb: r[0], n: r[1] }; }
  let kb = 0, n = 0; const me = fs.realpathSync(process.env.AI_SOI || exe);
  for (const x of fs.readdirSync('/proc').filter(x => /^\d+$/.test(x))) try { if (fs.readlinkSync(`/proc/${x}/exe`) !== me) continue; kb += +/^Pss:\s+(\d+)/m.exec(fs.readFileSync(`/proc/${x}/smaps_rollup`, 'utf8'))[1]; n++; } catch (e) { /* tiến trình vừa hết */ }
  return { mb: kb / 1024, n };
}
const med = l => { const s = [...l].sort((a, b) => a - b), m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
async function sample() { const l = []; for (let i = 0; i < 5; i++) { l.push(ram()); await sleep(1000); } return { mb: med(l.map(x => x.mb)), n: med(l.map(x => x.n)) }; }
async function ramTest() {
  const CACH = [['chưa có gói', null], ['đã cài, đóng', d => ai(d, false)], ['đang mở', d => ai(d, true)], ['mở rồi đóng', async d => { await ai(d, true); d.cmd({ cmd: 'ai', op: 'toggle' }); }]];
  const so = CACH.map(() => []), tt = CACH.map(() => []), vong = +(process.env.AI_VONG || 5); let bad = 0;
  for (let v = 0; v < vong; v++) for (let k = 0; k < CACH.length; k++) {
    const i = (k + v) % CACH.length, t0 = Date.now(), d = await open(); // xen kẽ, mỗi lượt bắt đầu ở một cách khác
    try { if (CACH[i][1]) await CACH[i][1](d); await new Promise(r => setTimeout(r, Math.max(0, 32000 * T - (Date.now() - t0)))); const m = await sample(); if (!m.n || d.code !== null) throw new Error('không thấy tiến trình'); so[i][v] = m.mb; tt[i].push(m.n); } catch (e) { bad++; console.log(`HỎNG đo ${CACH[i][0]}: ${e.message}`); }
    await close(d);
  }
  CACH.forEach(([n], i) => console.log(`RAM ${n}: ${so[i].length ? Math.round(med(so[i].filter(Number.isFinite))) : '?'} MB, ${med(tt[i])} tiến trình (các lượt ${so[i].map(x => Math.round(x)).join(', ')})`));
  // So từng cặp trong cùng một lượt.
  for (let i = 1; i < CACH.length; i++) { const l = so[i].map((x, v) => x - so[0][v]).filter(Number.isFinite); console.log(`RAM thêm khi ${CACH[i][0]}: ${Math.round(med(l))} MB (từng lượt ${l.map(x => Math.round(x)).join(', ')})`); }
  console.log(`KIỂM-RAM hỏng: ${bad}`); return bad;
}
(async () => { port = await listen((q, r) => serve(q, r, port, hits)); mport = await listen((q, r) => fake.handle(q, r)); process.exit((await (mode === 'ram' ? ramTest() : vang())) ? 1 : 0); })().catch(e => { console.log('HỎNG cả bài: ' + e.stack); process.exit(1); });
