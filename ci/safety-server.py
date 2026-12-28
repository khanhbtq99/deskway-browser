"""Máy chủ thử cho ci/win-safety.ps1: mọi tên *.localhost trỏ về đây. Không đụng tới trang xấu thật nào.
Ghi mỗi yêu cầu "host đường-dẫn" ra file nhật ký để biết Deskway có gửi gì tới trang bị chặn không."""
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT, LOG = int(sys.argv[1]), sys.argv[2]
BAD = f"http://xau.localhost:{PORT}/"
LIST = "# danh sách thử\nxau.localhost\nphu.xau2.localhost\n"
FILES = {
    "/tai/hoa-don.pdf.exe": b"MZ" + b"0" * 4000, "/tai/cai-dat.exe": b"MZ" + b"1" * 4000, "/tai/chay.bat": b"echo x\r\n",
    "/tai/bao-cao.zip": b"PK" + b"2" * 4000, "/tai/lon.exe": b"MZ" + b"3" * 30_000_000,
}
NAV = """<!doctype html><title>do</title><script>
const n=+(new URLSearchParams(location.search).get('n')||0),t0=+(new URLSearchParams(location.search).get('t')||Date.now());
if(n>=150)document.title='DO '+((Date.now()-t0)/n).toFixed(3);else location.replace('/do?n='+(n+1)+'&t='+t0);</script>"""


class H(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_GET(self):
        host = self.headers.get("Host", "").split(":")[0]
        with open(LOG, "a", encoding="utf-8") as f:
            f.write(f"{host} {self.path}\n")
        path = self.path.split("?")[0]
        if path == "/chuyen":
            return self.send(302, b"", {"Location": BAD + "sau-chuyen-huong"})
        if path == "/list.txt":
            return self.send(200, LIST.encode(), {"Content-Type": "text/plain"})
        if path in FILES:
            name = path.rsplit("/", 1)[1]
            return self.send(200, FILES[path], {"Content-Type": "application/octet-stream", "Content-Disposition": f'attachment; filename="{name}"'})
        if path == "/do":
            return self.send(200, NAV.encode(), {})
        if path == "/khung":
            return self.send(200, f"<!doctype html><title>co khung con</title><p>trang thường<iframe src='{BAD}khung'></iframe>".encode(), {})
        self.send(200, f"<!doctype html><meta charset=utf-8><title>TRANG {host}</title><h1>{host}</h1>".encode(), {})

    def send(self, code, body, head):
        self.send_response(code)
        for k, v in ({"Content-Type": "text/html; charset=utf-8"} | head).items():
            self.send_header(k, v)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *a):
        pass


ThreadingHTTPServer(("127.0.0.1", PORT), H).serve_forever()
