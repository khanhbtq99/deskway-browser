#!/usr/bin/env python3
"""Kiểm tra khoá dịch trên các trang đã chuyển, chỉ dùng thư viện chuẩn."""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FILES = [
    "ui/newtab.html", "ui/blocked.html", "ui/error.html",
    "ui/library.html", "ui/library.js", "ui/safety.js",
    "ui/settings.html", "ui/settings.js",
    "ui/sidebar.html", "ui/sidebar.js", "ui/ai-mark.js", "ui/tab-search.js",
]
RUST_FILES = ["src/shell.rs", "src/shell/pane_buttons.rs", "src/shell/translate.rs", "src/shell/translate/host.rs", "src/handlers.rs", "src/import.rs", "src/keys.rs", "src/update.rs"]
VI = re.compile(r"[À-ÃÈ-ÊÌÍÒ-ÕÙÚÝà-ãè-êìíò-õùúýĂăĐđĨĩŨũƠơƯưẠ-ỹ]")
CALL = re.compile(r"""\b(T|trf|tr)\s*\(\s*(["'`])((?:\\.|(?!\2).)*?)\2""", re.S)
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
            fn, quote, key = match.groups()
            if quote == '"':
                key = json.loads('"' + key + '"')
            table = errors if path == "ui/error.html" else tables["tr" if fn == "trf" else fn]
            line = source.count("\n", 0, match.start()) + 1
            if not table.get(key):
                yield f"{path}:{line} thiếu bản dịch: {key}"
            elif sorted(SLOT.findall(key)) != sorted(SLOT.findall(table[key])):
                yield f"{path}:{line} sai chỗ trống: {key}"
        for line, text in enumerate(CALL.sub(blank, source).splitlines(), 1):
            if path == "ui/sidebar.js":
                # Tên thương hiệu và phép bỏ dấu để tìm lệnh, không phải chữ giao diện.
                text = text.replace('"Cốc Cốc"', '').replace('"Shopee Việt Nam"', '')
                text = text.replace('/đ/g', '').replace('/Đ/g', '')
            if VI.search(text):
                yield f"{path}:{line} chưa bọc: {text.strip()}"


    # Rust chứa cả nhật ký, mã lệnh, chuỗi tự kiểm tra và dữ liệu mẫu, không dịch các phần đó.
    # Kiểm tra mọi khoá được bọc, cả lời gọi trf có chỗ trống và nhãn phím tắt là hằng số.
    for path in RUST_FILES:
        source = COMMENTS.sub(blank, read(path))
        for match in CALL.finditer(source):
            fn, _, key = match.groups()
            if fn not in ("tr", "trf"):
                continue
            line = source.count("\n", 0, match.start()) + 1
            translated = tables["tr"].get(key)
            if not translated:
                yield f"{path}:{line} thiếu bản dịch: {key}"
            elif sorted(SLOT.findall(key)) != sorted(SLOT.findall(translated)):
                yield f"{path}:{line} sai chỗ trống: {key}"
        # Không bắt lỗi chuỗi trong nhật ký, ca thử, hay tên nhãn được dịch khi gửi snapshot.
        if path != "src/keys.rs":
            non_test = source.split("#[cfg(test)]", 1)[0]
            for line, text in enumerate(CALL.sub(blank, non_test).splitlines(), 1):
                if any(x in text for x in ("eprintln!", "core::log(", "console.log(")):
                    continue
                for literal in re.findall(r'"((?:\\.|[^"\\])*)"', text):
                    if VI.search(literal) and literal not in ("Cốc Cốc", "Phiên tab (session.json)", "Đảo thử", "lần cập nhật chưa xong", "không chạy được {HELPER}: {e}"):
                        yield f"{path}:{line} chưa bọc: {literal}"
        if path == "src/keys.rs":
            for key in re.findall(r'\("[^"]+",\s*"([^"]+)",\s*acc::', source):
                if key not in tables["tr"]:
                    yield f"{path} thiếu bản dịch nhãn phím tắt: {key}"
    # Tên và mô tả theme được dùng chung với thanh bên; chỉ dịch động trên trang Cài đặt.
    for key in re.findall(r'\["[^"]+",\s*"[^"]+",\s*"([^"]+)"\]', read("ui/look.js")):
        if key not in tables["T"]:
            yield f"ui/look.js thiếu bản dịch mô tả theme: {key}"


if __name__ == "__main__":
    issues = list(check())
    for issue in issues:
        print(issue)
    print(f"{len(issues)} lỗi")
    raise SystemExit(bool(issues))
