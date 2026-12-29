"""Real Chromium regression and process-lifetime memory test (separate test tools).
Usage: python3 assets/translate/tests/run.py /path/to/chrome-headless-shell /path/to/model-fixture
The fixture contains the six Mozilla gzip files from catalog.json for en-vi and es-en.
Python simulates the Rust IPC and streams 256KiB chunks from disk (no model bytes
in the persistent page/sidebar). Each burst is a new ephemeral BrowserContext,
closed on idle/cancel/error, like the production isolated CEF RequestContext.
No live page text or network requests leave Chromium.
"""
import base64
from collections import deque
import json
import os
from pathlib import Path
import shutil
import statistics
import sys
import tempfile
import threading
import time
import uuid

import psutil
from playwright.sync_api import sync_playwright

engine = Path(__file__).resolve().parents[1]
repo = engine.parents[1]
chrome, fixture = (Path(p).resolve() for p in sys.argv[1:3])
catalog = json.loads((engine / "catalog.json").read_text())["packs"]
glue = (engine / "bergamot-translator.js").read_text()
worker = (engine / "worker.js").read_text()
tests, samples = [], []
stage, stop = "startup", False


def check(ok, label):
    tests.append({"ok": bool(ok), "label": label})
    print(("OK " if ok else "FAIL ") + label, flush=True)
    if not ok:
        raise AssertionError(label)


def sampler():
    while not stop:
        rss = pss = 0
        for proc in psutil.Process(os.getpid()).children(recursive=True):
            try:
                if "chrome-headless" not in proc.name() and str(chrome) not in proc.cmdline()[:1]:
                    continue
                info = proc.memory_full_info()
                rss += info.rss
                pss += getattr(info, "pss", 0)
            except (psutil.NoSuchProcess, psutil.AccessDenied):
                pass
        samples.append((stage, rss, pss))
        time.sleep(.15)


def route_for(lang):
    pairs = ["en-vi"] if lang == "en" else [lang + "-en", "en-vi"]
    wasm = engine / "bergamot.wasm.gz"
    assets = [{"kind": "wasm", "name": "bergamot-translator.wasm", "leg": None,
               "size": wasm.stat().st_size, "rawSize": 4960506,
               "hash": "f38ef807636a7c994afedaab7ff8ffe0d590d21897f05139f747b80fd7bbe926"}]
    paths = [wasm]
    legs = []
    for leg, pair in enumerate(pairs):
        pack = catalog[pair]
        precision = "int8shiftAll" if any(a["kind"] == "model" and a["name"].endswith("intgemm8.bin") for a in pack["files"]) else "int8shiftAlphaAll"
        legs.append({"source": pack["source"], "target": pack["target"], "precision": precision})
        for file in pack["files"]:
            path = fixture / Path(file["path"]).name
            assert path.stat().st_size == file["size"], path
            a = {k: v for k, v in file.items() if k not in ("path", "raw_size")}
            a.update(rawSize=file["raw_size"], leg=leg)
            assets.append(a)
            paths.append(path)
    return assets, paths, legs


HOST_INIT = """() => {
  window.__dwTranslateSend = raw => { window.__qaHostSend(raw); };
  const NativeWorker=window.Worker;
  window.qaPeakHeap=0;
  window.Worker=class extends NativeWorker {
    constructor(...args){super(...args);this.addEventListener("message",e=>{
      window.qaPeakHeap=Math.max(window.qaPeakHeap,e.data.heap||0);
    })}
  };
}"""


class Harness:
    def __init__(self, browser, root):
        self.browser = browser
        self.cdp = browser.new_browser_cdp_session()
        self.ctx = browser.new_context(viewport={"width": 900, "height": 700})
        self.page = self.ctx.new_page()
        self.sidebar = self.ctx.new_page()
        self.sidebar.set_viewport_size({"width": 360, "height": 850})
        self.queue = deque()
        self.sidebar.expose_binding("__qaSidebarSend", lambda _, raw: self.queue.append(("sidebar", json.loads(raw))))
        self.page.expose_binding("__qaPageSend", lambda _, kind, raw: self.queue.append(("page", json.loads(raw))))
        self.page.goto((root / "test.html").as_uri())
        self.page.evaluate("qaInit()")
        self.sidebar.add_init_script("window.deskwayLanguage = 'vi'; window.confirm = () => { throw Error('modal consent'); };")
        self.sidebar.goto((repo / "ui/sidebar.html").as_uri() + "?noprompt=1&look=calm&theme=light")
        self.page.bring_to_front()
        self.sidebar.evaluate("""() => {
          const old=demo.handle;
          demo.handle=cmd=>{
            if(cmd.cmd==="translate_consent"){
              window.__qaSidebarSend(JSON.stringify(cmd));
            }else old(cmd);
          };
        }""")
        self.host_ctx = self.host = None
        self.token = self.pending = None
        self.lang = self.assets = self.paths = self.legs = None
        self.loaded = False
        self.corrupt = False
        self.cache = set()
        self.generation = self.closed = self.chunk_calls = self.host_errors = self.peak_heap = 0
        self.host_pids = set()
        self.exited = []

    def renderers(self):
        return {int(p["id"]) for p in self.cdp.send("SystemInfo.getProcessInfo")["processInfo"] if p["type"] == "renderer"}

    def control(self, op, **kwargs):
        self.page.evaluate("(m)=>qaControl(m)", {"op": op, **kwargs})

    def show_card(self, yes):
        pairs = ["en-vi"] if self.lang == "en" else [self.lang + "-en", "en-vi"]
        missing = sum(f["size"] for pair in pairs if pair not in self.cache for f in catalog[pair]["files"])
        question = f"Tải mô hình dịch từ kho Mozilla ({missing / 1_000_000:.1f} MB)? Chữ trên trang chỉ được dịch trên máy."
        cards = [{"kind": "translate", "token": self.token, "text": question}] if yes else []
        self.sidebar.evaluate("""cards=>{demo.state.prompts=cards; __dw.update(demo.state)}""", cards)

    def start(self, mode="page", text=""):
        self.close_host()
        self.page.bring_to_front()
        self.token = uuid.uuid4().hex
        self.pending = None
        self.page.evaluate("m=>qaStart(m)", {"mode": mode, "text": text, "nonce": self.token})

    def open_host(self):
        assert self.host is None
        old = self.renderers()
        self.generation += 1
        gen = self.generation
        self.host_ctx = self.browser.new_context(viewport={"width": 1, "height": 1})
        self.host = self.host_ctx.new_page()
        self.host.expose_binding("__qaHostSend", lambda _, raw: self.queue.append((gen, json.loads(raw))))
        self.host.add_init_script("(" + HOST_INIT + ")()")
        self.host.on("console",lambda msg: print("HOST_CONSOLE",msg.text,flush=True) if msg.type=="error" else None)
        self.host.on("pageerror",lambda error: print("HOST_ERROR",error,flush=True))
        self.host.goto((repo / "ui/translate-host.html").as_uri())
        self.page.bring_to_front()
        self.host.wait_for_function("typeof window.__dwTranslate === 'object'")
        assert self.host.evaluate("typeof window.deskway === 'undefined' && typeof window.__dwTranslateSend === 'undefined'")
        self.host_pids = self.renderers() - old
        print("opened renderer", self.host_pids, "visible",self.page.evaluate("document.visibilityState"),flush=True)
        assert self.host_pids, "new host context must have a separate renderer"
        self.host.evaluate("a=>__dwTranslate.start(...a)", [self.token, self.assets, self.legs, glue, worker])

    def close_host(self):
        if self.host_ctx is None:
            return
        self.peak_heap = max(self.peak_heap, self.host.evaluate("window.qaPeakHeap||0"))
        pids = self.host_pids
        # No explicit terminate needed: close the entire ephemeral browser context.
        self.host_ctx.close()
        self.host_ctx = self.host = None
        self.loaded = False
        self.closed += 1
        until = time.monotonic() + 12
        while pids & self.renderers() and time.monotonic() < until:
            time.sleep(.1)
        gone = not (pids & self.renderers())
        self.exited.append((sorted(pids), gone))
        assert gone, f"translation renderer still alive: {pids & self.renderers()}"

    def dispatch(self, kind, m):
        if m.get("token") != self.token:
            return
        if kind == "sidebar":
            if m["cmd"] == "translate_consent":
                self.show_card(False)
                if m["allow"]:
                    self.cache.update(["en-vi"] if self.lang == "en" else [self.lang + "-en", "en-vi"])
                    self.control("begin")
                else:
                    self.control("restore")
            return
        if kind == "page":
            op = m["op"]
            if op == "ready":
                print("page ready",m["lang"],flush=True)
                self.lang = m["lang"].split("-")[0].lower()
                self.assets, self.paths, self.legs = route_for(self.lang)
                if all(pair in self.cache for pair in (["en-vi"] if self.lang == "en" else [self.lang + "-en", "en-vi"])):
                    self.control("begin")
                else:
                    self.show_card(True)
            elif op == "batch":
                print("page batch",m["batch"],flush=True)
                self.pending = m
                if self.host is None:
                    self.open_host()
                elif self.loaded:
                    self.host.evaluate("a=>__dwTranslate.batch(...a)", [self.token, m["batch"], m["texts"]])
            elif op in ("idle", "cancel"):
                print("page",op,flush=True)
                self.close_host()
            return
        if kind != self.generation or self.host is None:
            return  # late callback from a destroyed renderer
        cmd = m["cmd"]
        if cmd == "translate_chunk":
            self.chunk_calls += 1
            a, offset = m["asset"], m["offset"]
            with self.paths[a].open("rb") as f:
                f.seek(offset)
                chunk = f.read(256 * 1024)
            if self.corrupt and a == 1 and offset == 0:
                data = bytearray(chunk)
                data[len(data) // 2] ^= 255
                chunk = bytes(data)
            self.host.evaluate("a=>__dwTranslate.chunk(...a)", [self.token, a, offset, base64.b64encode(chunk).decode()])
        elif cmd == "translate_worker_ready":
            print("worker loaded",flush=True)
            self.loaded = True
            self.host.evaluate("a=>__dwTranslate.batch(...a)", [self.token, self.pending["batch"], self.pending["texts"]])
        elif cmd == "translate_result":
            self.pending = None
            self.control("result", batch=m["batch"], texts=m["texts"])
        elif cmd == "translate_error":
            self.host_errors += 1
            self.pending = None
            self.close_host()
            self.control("stop", text="Lỗi")

    def pump(self):
        self.page.wait_for_timeout(5)
        for _ in range(6):
            if not self.queue:
                break
            self.dispatch(*self.queue.popleft())

    def until(self, predicate, label, timeout=150):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            self.pump()
            if predicate():
                return
        raise AssertionError("timeout: " + label)

    def settle(self, seconds):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            self.pump()

    def choose(self, allow):
        btn = self.sidebar.locator(f'[data-translate-consent="{int(allow)}"]')
        self.until(lambda: btn.count() == 1, "card shown")
        btn.click()
        self.page.bring_to_front()

    def text(self, selector):
        return self.page.locator(selector).text_content()

    def status(self):
        return self.page.evaluate("qaStatus()")

    def run(self):
        global stage
        stage = "baseline"
        self.settle(2.5)

        self.start()
        self.choose(False)
        self.settle(.4)
        check(self.generation == 0 and self.chunk_calls == 0 and self.text("#title") == "Hello, world!",
              "declined real app card, no renderer/no model load")

        stage = "en-active"
        self.page.evaluate("scrollTo(0, 300)")
        self.start()
        self.choose(True)
        self.until(lambda: self.text("#title") == "Xin chào, thế giới!" and self.host is None, "direct")
        stage = "en-idle"
        self.settle(4)
        check(self.text("#para") == "Trình duyệt này dịch văn bản trên thiết bị của bạn.", "real en-vi")
        check(self.page.locator("#link").get_attribute("href") == "#example" and self.text("#link") == "Xin chào, thế giới!", "link unchanged")
        check(self.page.locator("#input").input_value() == "Hello, world!" and self.page.locator("#area").input_value() == "Do not translate this." and self.page.locator("#pw").input_value() == "private-secret", "input and password untouched")
        check(all(self.text(s) == "Hello, world!" for s in ("#editable", "#skip", "#hidden")), "editable, hidden, translate=no untouched")
        check(abs(self.page.evaluate("scrollY") - 300) < 2, "scroll preserved")
        check(self.exited[-1][1] and self.closed == 1, "direct renderer exited")

        stage = "dynamic-active"
        self.page.evaluate("""()=>{const p=document.createElement("p");p.id="dynamic";p.textContent="Hello, world!";document.body.append(p)}""")
        self.until(lambda: self.text("#dynamic") == "Xin chào, thế giới!" and self.host is None, "dynamic")
        check(self.closed == 2 and self.exited[-1][1] and self.exited[-1][0] != self.exited[-2][0], "dynamic uses new renderer and exits")
        self.control("restore")
        check(self.text("#title") == "Hello, world!" and self.text("#para") == "This browser translates text on your device." and self.text("#dynamic") == "Hello, world!" and self.text("#mixed") == " Keep Hello, world! here. ", "exact restore")
        before = self.generation
        self.page.locator("#dynamic").evaluate("(p)=>p.textContent='Another page.'")
        self.settle(.3)
        check(self.generation == before, "restore stops observer")
        self.page.evaluate("()=>{const r=document.createRange();r.selectNodeContents(document.querySelector('#title'));getSelection().removeAllRanges();getSelection().addRange(r)}")
        stage = "selection-active"
        self.start("selection", "Hello, world!")
        self.until(lambda: self.status() == "Xin chào, thế giới!" and self.host is None, "selection")
        check(self.text("#title") == "Hello, world!", "selection does not mutate page")
        self.page.evaluate("qaClose()")
        check(self.page.evaluate("!roots.at(-1).host.isConnected"), "selection close")
        self.page.evaluate("()=>{getSelection().removeAllRanges();document.documentElement.lang='es';document.querySelector('#title').textContent='Hola, mundo!'}")
        stage = "pivot-before"
        self.settle(2)
        stage = "pivot-active"
        self.start("selection", "Hola, mundo!")
        self.choose(True)
        self.until(lambda: self.status() not in ("Đang chuẩn bị", "Đang dịch") and self.host is None, "pivot")
        check(self.status() == "Xin chào, thế giới!", "real es-en-vi pivot: " + str(self.status()))
        stage = "pivot-idle"
        self.settle(4)
        check(self.exited[-1][1], "pivot renderer exited")
        self.page.evaluate("qaClose()")

        stage = "corrupt-active"
        self.page.evaluate("document.documentElement.lang='en'")
        self.corrupt = True
        self.start("selection", "Hello, world!")
        self.until(lambda: self.host_errors == 1 and self.host is None, "corrupt")
        check(self.status() == "Lỗi" and self.exited[-1][1], "integrity error visible, renderer exited")
        check(self.page.evaluate("failures.length===0"), "no uncaught errors")
        stage = "cancel-active"
        self.corrupt = False
        before = self.generation
        self.start("selection", "Hello, world!")
        self.until(lambda: self.generation > before and self.host is not None, "new renderer starts")
        self.page.evaluate("qaClose()")
        self.until(lambda: self.host is None, "cancel while loading")
        check(self.exited[-1][1] and self.status() is not None and self.page.evaluate("!roots.at(-1).host.isConnected"), "cancel during model loading exits renderer")
        check(self.generation == self.closed == 6 and all(gone for _, gone in self.exited), "all six isolated renderers exited")

        # Both skins/languages use the existing card/buttons (not a JS modal).
        stage = "card-ui"
        for language in ("vi", "en"):
            for look, theme in ((look, theme) for look in ("frost", "calm") for theme in ("light", "dark")):
                ctx = self.browser.new_context(viewport={"width": 360, "height": 850})
                p = ctx.new_page()
                p.add_init_script(f"window.deskwayLanguage='{language}'; window.confirm=()=>{{throw Error('modal');}};")
                p.goto((repo / "ui/sidebar.html").as_uri() + f"?noprompt=1&look={look}&theme={theme}")
                p.evaluate("""()=>{window.qaCard=[];const old=demo.handle;demo.handle=cmd=>{if(cmd.cmd==='translate_consent')qaCard.push(cmd);else old(cmd)};
                   demo.state.prompts=[{kind:"translate",text:"Test 26.9 MB",token:"0123456789abcdef0123456789abcdef"}];__dw.update(demo.state)}""")
                yes = p.locator('[data-translate-consent="1"]')
                check(yes.inner_text() == ("Download model" if language == "en" else "Tải mô hình"), f"{look}/{theme}/{language} localized card")
                privacy = p.locator(".card:has([data-translate-consent]) .d").inner_text()
                check(("private space" in privacy if language == "en" else "không gian riêng tư" in privacy), f"{look}/{theme}/{language} private cache disclosure")
                yes.click()
                check(p.evaluate("""qaCard.length===1&&qaCard[0].allow===true&&qaCard[0].token==='0123456789abcdef0123456789abcdef'"""), f"{look}/{theme}/{language} card action")
                ctx.close()

        stage = "done"
        self.settle(1)
        return {"tests": tests, "peakHeap": self.peak_heap, "hostCount": self.generation, "closed": self.closed, "rendererExit": self.exited, "chunkCalls": self.chunk_calls}


with tempfile.TemporaryDirectory(prefix="deskway-translation-qa-") as td:
    root = Path(td)
    shutil.copyfile(engine / "page.js", root / "page.js")
    shutil.copyfile(engine / "tests" / "page.html", root / "test.html")
    threading.Thread(target=sampler, daemon=True).start()
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=str(chrome), headless=True,
                                    args=["--allow-file-access-from-files", "--disable-gpu",
                                          "--host-resolver-rules=MAP * ~NOTFOUND", "--disable-background-networking"])
        try:
            result = Harness(browser, root).run()
        except Exception as e:
            result = {"error": str(e), "tests": tests}
        print(json.dumps(result, ensure_ascii=False), flush=True)
        browser.close()
    stop = True

# Peak is the maximum in each stage; settled is median of the final 1 s of that
# stage (important after close, rather than measuring the transient close itself).
for name in ("baseline", "en-active", "en-idle", "dynamic-active", "selection-active", "pivot-before", "pivot-active", "pivot-idle", "corrupt-active"):
    group = [x for x in samples if x[0] == name]
    if group:
        peak = [round(max(x[i] for x in group) / 2**20, 1) for i in (1, 2)]
        settled = [round(statistics.median(x[i] for x in group[-7:]) / 2**20, 1) for i in (1, 2)]
        print(name, "RSS/PSS peak MiB", peak, "settled", settled, flush=True)
sys.exit(0 if "error" not in result and all(t["ok"] for t in result["tests"]) else 1)
