"""Serve HTTPS on loopback with a deliberately expired test-only certificate.

No network dependency, certificate-store changes, or project signing keys.
The runner starts this process in a fresh temporary directory and deletes it
after the real browser has exercised its certificate warning.
"""
import http.server
from pathlib import Path
import shutil
import ssl
import subprocess
import sys
import time


def find_openssl():
    exe = shutil.which("openssl")
    if exe:
        return exe
    # Git for Windows ships OpenSSL, but its usr/bin may not be on PATH.
    git = shutil.which("git")
    if git:
        for parent in Path(git).resolve().parents:
            candidate = parent / "usr" / "bin" / "openssl.exe"
            if candidate.is_file():
                return str(candidate)
    raise RuntimeError("OpenSSL is required for the loopback certificate test")


def make_certificate(directory):
    exe = find_openssl()
    (directory / "index.txt").write_text("", encoding="ascii")
    (directory / "serial").write_text("01\n", encoding="ascii")
    # Explicit dates: openssl x509 -days -1 is not portable.
    (directory / "fixture.cnf").write_text(
        """[req]
distinguished_name = req_dn
[req_dn]
[ca]
default_ca = fixture_ca
[fixture_ca]
database = index.txt
new_certs_dir = .
serial = serial
default_md = sha256
policy = fixture_policy
x509_extensions = fixture_ext
[fixture_policy]
commonName = supplied
[fixture_ext]
basicConstraints = critical,CA:FALSE
keyUsage = critical,digitalSignature,keyEncipherment
extendedKeyUsage = serverAuth
subjectAltName = DNS:localhost,IP:127.0.0.1
""",
        encoding="ascii",
    )

    def run(*args):
        return subprocess.run(
            [exe, *args], cwd=directory, check=True, capture_output=True, text=True
        ).stdout

    run(
        "req", "-new", "-newkey", "rsa:2048", "-nodes", "-keyout", "key.pem",
        "-out", "req.pem", "-subj", "/CN=localhost", "-config", "fixture.cnf",
    )
    run(
        "ca", "-selfsign", "-batch", "-config", "fixture.cnf",
        "-startdate", "20200101000000Z", "-enddate", "20200102000000Z",
        "-keyfile", "key.pem", "-in", "req.pem", "-out", "cert.pem", "-notext",
    )
    end = run("x509", "-in", "cert.pem", "-noout", "-enddate").strip()
    if not end.startswith("notAfter=") or ssl.cert_time_to_seconds(end[9:]) >= time.time():
        raise RuntimeError("Generated TLS test certificate is not expired: " + end)
    print("Expired loopback TLS certificate: " + end, flush=True)


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/plain; charset=utf-8")
        self.end_headers()
        self.wfile.write(b"TLS fixture: the browser must have a certificate warning.")


def main(directory):
    make_certificate(directory)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(directory / "cert.pem", directory / "key.pem")
    # Ask the OS for a free port so parallel test groups cannot collide.
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.socket = context.wrap_socket(server.socket, server_side=True)
        port = server.server_address[1]
        # Publish readiness only after the certificate and TLS listener are both set up.
        temporary = directory / "ready.tmp"
        temporary.write_text(str(port), encoding="ascii")
        temporary.replace(directory / "ready.txt")
        print(f"HTTPS fixture ready at 127.0.0.1:{port}", flush=True)
        server.serve_forever()


if __name__ == "__main__":
    try:
        main(Path(sys.argv[1]).resolve())
    except subprocess.CalledProcessError as error:
        # Include diagnostics without printing key contents.
        print(f"OpenSSL failed ({error.returncode}): {error.stderr}", file=sys.stderr)
        sys.exit(1)
