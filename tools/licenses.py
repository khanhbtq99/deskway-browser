#!/usr/bin/env python3
"""Gom giấy phép của mọi thư viện Rust có trong bản Windows (theo Cargo.lock) vào một file.

  python tools/licenses.py <file kết quả>
"""
import json, subprocess, sys
from pathlib import Path

meta = json.loads(subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"], check=True, capture_output=True).stdout)
pkgs = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
# Chỉ thư viện đi vào chương trình, bỏ thư viện chỉ dùng lúc dựng hay lúc thử.
seen, todo = set(), [meta["resolve"]["root"]]
while todo:
    i = todo.pop()
    if i in seen:
        continue
    seen.add(i)
    todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
seen.discard(meta["resolve"]["root"])

texts, heads, none = {}, [], []
for p in sorted((pkgs[i] for i in seen), key=lambda p: (p["name"], p["version"])):
    name = f"{p['name']} {p['version']}"
    heads.append(f"{name}: {p.get('license') or 'xem file giấy phép'}" + (f", {p['repository']}" if p.get("repository") else ""))
    root = Path(p["manifest_path"]).parent
    files = sorted(f for f in root.iterdir() if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")))
    if not files:
        none.append(name)
    for f in files:
        texts.setdefault(f.read_text(encoding="utf-8", errors="replace").strip(), []).append(name)

out = [f"Thư viện Rust trong Deskway: {len(heads)}", "", *heads, ""]
if none:
    out += ["Các gói sau không kèm file giấy phép, áp dụng giấy phép ghi ở trên: " + ", ".join(none), ""]
for t, who in sorted(texts.items(), key=lambda x: x[1]):
    out += ["=" * 80, "Áp dụng cho: " + ", ".join(sorted(set(who))), "=" * 80, t, ""]
Path(sys.argv[1]).write_text("\n".join(out), encoding="utf-8")
print(f"{len(heads)} thư viện, {len(texts)} văn bản giấy phép, {len(none)} gói không kèm file")
