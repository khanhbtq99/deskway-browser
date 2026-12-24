// Kiểm tra mô-đun YouTube của Deskway với trang YouTube giả (không cần mạng).
const { app, BrowserWindow, protocol, session } = require("electron");
const fs = require("fs"), path = require("path");
const YT = fs.readFileSync(process.argv[process.argv.length-1], "utf8");
const cfg = { adblock: true, sponsorblock: true, categories: ["sponsor", "selfpromo", "interaction"], selftest: false };
fs.writeFileSync(path.join(__dirname, "preload.js"),
  `const {webFrame}=require("electron");webFrame.executeJavaScript(${JSON.stringify(`(function(){var __DW_CFG=${JSON.stringify(cfg)};${YT}})()`)});`);
const ID = "dQw4w9WgXcQ";
const PAGE = `<!doctype html><html><head><meta charset=utf-8></head><body>
<div id="movie_player" class="html5-video-player" style="width:640px;height:360px;position:relative">
<video src="https://www.youtube.com/v.webm" muted autoplay style="width:100%"></video>
<div class="ytp-progress-bar" style="position:absolute;bottom:0;left:0;right:0;height:5px;background:#555"></div></div>
<ytd-ad-slot-renderer id="ad-banner-slot" style="display:block;height:50px">ad</ytd-ad-slot-renderer>
<script>
window.ytInitialPlayerResponse = {videoDetails:{videoId:"${ID}"}, adPlacements:[{a:1}], playerAds:[{b:1}], adSlots:[1], streamingData:{}};
window.__res = {initialPruned: !("adPlacements" in window.ytInitialPlayerResponse) && !("playerAds" in window.ytInitialPlayerResponse)};
fetch("/youtubei/v1/player?key=x",{method:"POST"}).then(r=>r.json()).then(j=>{__res.fetchPruned=!j.adPlacements&&!j.playerAds&&!!j.streamingData;});
__res.parsePruned = !JSON.parse('{"playerResponse":{"adPlacements":[1],"x":1}}').playerResponse.adPlacements;
fetch("/api/stats/ads?x=1").then(r=>r.text()).then(t=>{__res.adStatsStubbed = (t==="{}");});
setInterval(()=>console.log("T "+document.querySelector("video").currentTime.toFixed(1)+" "+document.querySelector("video").paused),1000);
setTimeout(()=>{ // giả lập quảng cáo video lọt qua
  const p=document.getElementById("movie_player"); p.classList.add("ad-showing");
  const b=document.createElement("button"); b.className="ytp-skip-ad-button"; b.onclick=()=>{__res.skipClicked=true; p.classList.remove("ad-showing"); b.remove();}; p.append(b);
}, 1500);
</script></body></html>`;
app.commandLine.appendSwitch("autoplay-policy","no-user-gesture-required");
app.whenReady().then(() => {
  protocol.handle("https", async (req) => {
    const u = new URL(req.url);
    if (u.hostname === "sponsor.ajay.app" && u.pathname.startsWith("/api/skipSegments/"))
      return new Response(JSON.stringify([{ videoID: ID, segments: [{ category: "sponsor", segment: [6, 14], UUID: "u1", actionType: "skip" }] }]), { headers: { "content-type": "application/json" } });
    if (u.hostname === "sponsor.ajay.app") return new Response("ok");
    if (u.pathname === "/watch") return new Response(PAGE, { headers: { "content-type": "text/html" } });
    if (u.pathname === "/v.webm") {
      const buf = fs.readFileSync(path.join(__dirname, "v.webm"));
      const m = /bytes=(\d+)-(\d*)/.exec(req.headers.get("range") || "");
      if (!m) return new Response(buf, { headers: { "content-type": "video/webm", "accept-ranges": "bytes", "content-length": String(buf.length) } });
      const a = +m[1], b = m[2] ? +m[2] : buf.length - 1;
      return new Response(buf.subarray(a, b + 1), { status: 206, headers: { "content-type": "video/webm", "accept-ranges": "bytes", "content-range": `bytes ${a}-${b}/${buf.length}`, "content-length": String(b - a + 1) } });
    }
    if (u.pathname.startsWith("/youtubei/v1/player")) return new Response(JSON.stringify({ adPlacements: [1], playerAds: [2], streamingData: { ok: 1 } }), { headers: { "content-type": "application/json" } });
    return new Response("not mocked", { status: 404 });
  });
  const w = new BrowserWindow({ width: 800, height: 500, show: true, webPreferences: { preload: path.join(__dirname, "preload.js"), contextIsolation: false, sandbox: false, autoplayPolicy: "no-user-gesture-required" } });
  w.webContents.on("console-message", (e) => { const m = e.message || ""; if (m.includes("deskway-yt")||m.startsWith("T ")) console.log(m); });
  w.loadURL(`https://www.youtube.com/watch?v=${ID}`);
  setTimeout(async () => {
    const r = await w.webContents.executeJavaScript(`({...window.__res, stats: window.__dwYT, t: document.querySelector("video").currentTime, bars: document.querySelectorAll(".dw-sb-bar").length, toast: !!document.querySelector(".dw-sb-toast"), adSlotHidden: getComputedStyle(document.getElementById("ad-banner-slot")).display==="none"})`);
    console.log("RESULT " + JSON.stringify(r));
    const img = await w.webContents.capturePage(); fs.writeFileSync(path.join(__dirname, "shot.png"), img.toPNG());
    app.exit(0);
  }, 12000);
});
