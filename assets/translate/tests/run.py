"""Optional real-Chromium regression test (Playwright + psutil installed separately).
Usage: python3 assets/translate/tests/run.py /path/to/chrome-headless-shell /path/to/model-fixture
The fixture contains the six Mozilla gzip files from catalog.json for en-vi and es-en.
No live page text or requests leave Chromium; the Rust bridge is simulated.
"""
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
import threading
import time
import psutil
from playwright.sync_api import sync_playwright

engine = Path(__file__).resolve().parents[1]
repo = engine.parents[1]
chrome, fixture = map(Path, sys.argv[1:3])
chrome = chrome.resolve()
fixture = fixture.resolve()
samples = []
stage = "startup"
stop = False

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
        time.sleep(.25)

with tempfile.TemporaryDirectory(prefix="deskway-translation-qa-") as td:
    root = Path(td)
    for name in ("bergamot-translator.js", "bergamot.wasm.gz", "worker.js", "page.js", "catalog.json"):
        shutil.copyfile(engine / name, root / name)
    shutil.copyfile(repo / "ui" / "translate-host.js", root / "translate-host.js")
    shutil.copyfile(engine / "tests" / "page.html", root / "test.html")
    catalog = json.loads((engine / "catalog.json").read_text())
    for key in ("en-vi", "es-en"):
        for asset in catalog["packs"][key]["files"]:
            name = Path(asset["path"]).name
            shutil.copyfile(fixture / name, root / name)
    threading.Thread(target=sampler, daemon=True).start()
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=str(chrome), headless=True,
                                    args=["--allow-file-access-from-files", "--disable-gpu",
                                          "--host-resolver-rules=MAP * ~NOTFOUND"])
        page = browser.new_page(viewport={"width": 900, "height": 700})
        page.on("pageerror", lambda e: print("PAGEERROR", e, flush=True))
        page.goto((root / "test.html").as_uri())
        page.evaluate("() => {window.qaPromise=runQA().then(r=>{window.qaDone=r}).catch(e=>{window.qaDone={error:String(e.stack||e)}})}")
        last = ""
        deadline = time.monotonic() + 300
        while time.monotonic() < deadline:
            stage = page.evaluate("getPhase()")
            if stage != last:
                print("stage", stage, flush=True)
                last = stage
            done = page.evaluate("window.qaDone??null")
            if done is not None:
                break
            time.sleep(.2)
        else:
            done = {"error": "timeout"}
        print(json.dumps(done, ensure_ascii=False), flush=True)
        browser.close()
    stop = True
for name in sorted({x[0] for x in samples}):
    subset = [x for x in samples if x[0] == name]
    print(name, "RSS peak MiB", round(max(x[1] for x in subset)/2**20,1),
          "PSS peak MiB", round(max(x[2] for x in subset)/2**20,1), flush=True)
sys.exit(0 if "error" not in done and all(t["ok"] for t in done["tests"]) else 1)
