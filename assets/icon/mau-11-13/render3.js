const { app, BrowserWindow } = require('electron');
const fs = require('fs'), path = require('path');
const icons = require(process.env.ICONS);
app.commandLine.appendSwitch('force-device-scale-factor', '1');
const svg = (b) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">${b}</svg>`;
app.whenReady().then(async () => {
  const out = path.join(__dirname, 'pro'); fs.mkdirSync(out, { recursive: true });
  const w = new BrowserWindow({ width: 400, height: 400, show: false, webPreferences: { offscreen: true } });
  await w.loadURL('about:blank');
  for (const [k, v] of Object.entries(icons)) { if (k.startsWith("__")) continue;
    fs.writeFileSync(path.join(out, k + '.svg'), svg(v.big));
    fs.writeFileSync(path.join(out, k + '-small.svg'), svg(v.small));
    for (const s of [1024, 512, 360, 256, 128, 64, 48, 40, 32, 30, 24, 20, 16]) {
      const sc = s <= 32 ? (v.smallScale || 1.2) : s <= 64 ? 1.1 : 1;
      const raw = s <= 32 ? v.small : v.big;
      const rimmed = (s > 32 && s <= 64) ? raw + `<path d="${icons.__sq||''}" fill="none" stroke="#fff" stroke-opacity=".22" stroke-width="20"/>` : raw;
      const body = sc === 1 ? rimmed : `<g transform="translate(512 512) scale(${sc}) translate(-512 -512)">${rimmed}</g>`;
      const data = await w.webContents.executeJavaScript(`new Promise(r=>{const i=new Image();i.onload=()=>{
        // Vẽ ở 4 lần kích thước rồi thu nhỏ từng nửa cho mượt, như cách xuất icon nhiều cỡ.
        let c=document.createElement('canvas');let n=${s}*4;c.width=c.height=n;let x=c.getContext('2d');x.drawImage(i,0,0,n,n);
        while(n>${s}){const m=Math.max(${s},n/2);const d=document.createElement('canvas');d.width=d.height=m;const y=d.getContext('2d');y.imageSmoothingQuality='high';y.drawImage(c,0,0,m,m);c=d;n=m;}
        r(c.toDataURL('image/png'))};i.src='data:image/svg+xml;base64,'+btoa(unescape(encodeURIComponent(${JSON.stringify(svg(body))})))})`);
      fs.writeFileSync(path.join(out, `${k}-${s}.png`), Buffer.from(data.split(',')[1], 'base64'));
    }
  }
  app.quit();
});
