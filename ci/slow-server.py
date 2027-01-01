"""Máy chủ thử cho nhóm dot8: phục vụ ci/test-pages, riêng /slow chờ 8 giây mới trả lời,
để thấy Deskway hiện gì trong lúc trang mới chưa về (trang cũ còn trên màn hình)."""
import http.server
import sys
import time

ROOT = sys.argv[2] if len(sys.argv) > 2 else "."


class H(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *a, **k):
        super().__init__(*a, directory=ROOT, **k)

    def do_GET(self):
        if self.path.startswith("/slow"):
            time.sleep(8)
            body = "<!doctype html><title>Trang chậm</title><p>slow-done</p>".encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        super().do_GET()

    def log_message(self, *a):
        pass


http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
