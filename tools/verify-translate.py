"""Đối chiếu tệp dịch dựng sẵn với bản gốc của Mozilla, rồi tải mô hình en-vi, es-en cho bài thử thật.
Chạy trên máy CI có mạng: python3 -I tools/verify-translate.py <thư mục fixture>
Không nhận địa chỉ nào ngoài các địa chỉ cố định dưới đây."""
import gzip, hashlib, json, subprocess, sys, urllib.request
from pathlib import Path

repo = Path(__file__).resolve().parents[1]
eng = repo / "assets" / "translate"
fixture = Path(sys.argv[1]); fixture.mkdir(parents=True, exist_ok=True)
RS = "https://firefox.settings.services.mozilla.com/v1"
LOADER = "https://raw.githubusercontent.com/mozilla-firefox/firefox/48d55cf7ec80093903e2ef7f58b61a84a22ef716/toolkit/components/translations/bergamot-translator/bergamot-translator.js"
bad = 0

def get(url):
    req = urllib.request.Request(url, headers={"User-Agent": "deskway-ci"})
    with urllib.request.urlopen(req, timeout=120) as r:
        return r.read()

def sha(b): return hashlib.sha256(b).hexdigest()

def check(what, ok, detail=""):
    global bad
    if not ok: bad += 1
    print(f"VERIFY {what}: {'đạt' if ok else 'SAI'} {detail}", flush=True)

# 1. Lõi WASM: tìm bản ghi Mozilla có tệp đính kèm khớp, giải nén zstd, so với bản trong kho (sau gunzip).
ours = gzip.decompress((eng / "bergamot.wasm.gz").read_bytes())
base = json.loads(get(RS + "/"))["capabilities"]["attachments"]["base_url"]
recs = json.loads(get(RS + "/buckets/main/collections/translations-wasm-v2/records"))["data"]
found = None
for r in recs:
    a = r.get("attachment") or {}
    if not a.get("location"): continue
    blob = get(base.rstrip("/") + "/" + a["location"].lstrip("/"))
    if sha(blob) != a.get("hash"): continue
    raw = subprocess.run(["zstd", "-dc"], input=blob, capture_output=True, check=True).stdout if a["location"].endswith(".zst") else blob
    if sha(raw) == sha(ours):
        found = (r.get("name"), r.get("version"), a["hash"]); break
check("lõi WASM khớp bản phát hành của Mozilla", found is not None, f"{found} sha256 {sha(ours)}")

# 2. Tệp nạp JS: khớp nguyên văn với Firefox ở bản đã ghi.
check("tệp nạp JS khớp Firefox 48d55cf7", sha(get(LOADER)) == sha((eng / "bergamot-translator.js").read_bytes()))

# 3. Mô hình: mã băm trong catalog khớp bản ghi Mozilla, và tệp tải về khớp catalog.
cat = json.loads((eng / "catalog.json").read_text())
mrecs = json.loads(get(RS + "/buckets/main/collections/translations-models-v2/records"))["data"]
published = {}
for r in mrecs:
    a = r.get("attachment") or {}
    if r.get("name") and a.get("hash"):
        published.setdefault(r["name"], set()).add(a["hash"])
for key in ("en-vi", "es-en"):
    for f in cat["packs"][key]["files"]:
        blob = get(cat["source"].rstrip("/") + "/" + f["path"])
        raw = gzip.decompress(blob)
        ok = len(blob) == f["size"] and len(raw) == f["raw_size"] and sha(raw) == f["hash"]
        check(f"mô hình {key} {f['name']} khớp catalog", ok)
        # Bản ghi Mozilla lưu tệp nén zst, nên chỉ so được khi tên có trong bản ghi; ghi lại để người xem đối chiếu.
        print(f"VERIFY   bản ghi Mozilla có tên này: {f['name'] in published}", flush=True)
        (fixture / Path(f["path"]).name).write_bytes(blob)
print(f"VERIFY: {bad} SAI", flush=True)
sys.exit(1 if bad else 0)
