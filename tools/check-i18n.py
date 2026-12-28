#!/usr/bin/env python3
"""Kiểm tra khoá dịch trên các trang đã chuyển, chỉ dùng thư viện chuẩn."""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FILES = [
    "ui/newtab.html", "ui/blocked.html", "ui/error.html",
    "ui/library.html", "ui/library.js", "ui/safety.js",
]
VI = re.compile(r"[À-ÃÈ-ÊÌÍÒ-ÕÙÚÝà-ãè-êìíò-õùúýĂăĐđĨĩŨũƠơƯưẠ-ỹ]")
CALL = re.compile(r"""\b(T|tr)\s*\(\s*(["'`])((?:\\.|(?!\2).)*?)\2""", re.S)
SLOT = re.compile(r"\{\w+\}")
COMMENTS = re.compile(r"/\*.*?\*/|<!--.*?-->|^[ \t]*//[^\n]*", re.M | re.S)


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


def blank(match):
    return "\n" * match.group().count("\n")


def check():
    js = read("ui/en.js")
    main, error = js.split("Object.assign(window.deskwayEnglish, ")
    tables = {
        "T": json.JSONDecoder().raw_decode(main[main.index("{"):])[0],
        "tr": dict(re.findall(r'"([^"]+)"\s*=>\s*"([^"]+)"', read("src/i18n.rs"))),
    }
    errors = json.loads(error.strip().removesuffix(");"))
    for path in FILES:
        source = COMMENTS.sub(blank, read(path))
        for match in CALL.finditer(source):
            fn, _, key = match.groups()
            table = errors if path == "ui/error.html" else tables[fn]
            line = source.count("\n", 0, match.start()) + 1
            if not table.get(key):
                yield f"{path}:{line} thiếu bản dịch: {key}"
            elif sorted(SLOT.findall(key)) != sorted(SLOT.findall(table[key])):
                yield f"{path}:{line} sai chỗ trống: {key}"
        for line, text in enumerate(CALL.sub(blank, source).splitlines(), 1):
            if VI.search(text):
                yield f"{path}:{line} chưa bọc: {text.strip()}"


if __name__ == "__main__":
    issues = list(check())
    for issue in issues:
        print(issue)
    print(f"{len(issues)} lỗi")
    raise SystemExit(bool(issues))
