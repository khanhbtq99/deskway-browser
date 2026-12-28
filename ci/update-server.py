#!/usr/bin/env python3
"""Máy chủ cập nhật thử, chỉ nghe trên chính máy này: có tải tiếp (Range) và có thể cắt kết nối giữa chừng.

  python ci/update-server.py <thư mục> <cổng> <file nhật ký> [--cut]

--cut: mỗi file lớn hơn 1 MB bị cắt sau một phần ba (ít nhất 1 MB) ở mỗi lượt, để thử tải tiếp.
"""
import http.server, os, re, sys
from pathlib import Path

ROOT, PORT, LOG, CUT = Path(sys.argv[1]).resolve(), int(sys.argv[2]), sys.argv[3], "--cut" in sys.argv


class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        p = (ROOT / self.path.split("?")[0].lstrip("/")).resolve()
        if ROOT not in p.parents or not p.is_file():
            return self.send_error(404)
        size = p.stat().st_size
        m = re.fullmatch(r"bytes=(\d+)-", self.headers.get("Range", ""))
        start = int(m[1]) if m else 0
        if start >= size > 0:
            return self.send_error(416)
        self.send_response(206 if m else 200)
        if m:
            self.send_header("Content-Range", f"bytes {start}-{size - 1}/{size}")
        self.send_header("Content-Length", str(size - start))
        self.end_headers()
        left = size - start
        if CUT and size > 1 << 20:
            left = min(left, max(1 << 20, size // 3))
        with open(LOG, "a", encoding="utf-8") as f:
            f.write(f"{p.name} from={start} send={left} of={size}\n")
        with open(p, "rb") as f:
            f.seek(start)
            while left > 0 and (b := f.read(min(left, 1 << 18))):
                self.wfile.write(b)
                left -= len(b)
        self.close_connection = True

    def log_message(self, *a):
        pass


http.server.ThreadingHTTPServer(("127.0.0.1", PORT), H).serve_forever()
