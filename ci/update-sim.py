#!/usr/bin/env python3
"""Chạy deskway-update thật (tiến trình thật, file thật) với một Deskway giả nhẹ, không cần CEF:
mất điện ở từng bước, mất điện lúc đang sửa, file tải bị sửa, bản mới không nạp được, tắt ngang, treo, file bị bỏ,
và máy không còn Deskway.exe thì lệnh Windows tự chạy khi đăng nhập có cứu được không.

  SIM_KEY=<khoá bí mật dùng một lần> python3 ci/update-sim.py <deskway-update> <update_sim> [--wine]

Dựng cả hai trong tools/update-sim với DESKWAY_UPDATE_PUBKEY là khoá công khai tương ứng và DESKWAY_BUILD_VERSION=9.0.0.
`update_sim keygen` in ra một cặp khoá mới: <khoá bí mật> <khoá công khai>.
"""
import json, os, shutil, subprocess, sys, tempfile, time, traceback
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HELPER_SRC, SIM = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
WINE = ["wine"] if "--wine" in sys.argv else []
WIN = bool(WINE) or os.name == "nt"
HELPER = "deskway-update.exe" if WIN else "deskway-update"
EXE = "Deskway.exe" if WIN else "deskway"
for p in (HELPER_SRC, SIM):
    if not p.is_file():
        sys.exit(f"không có {p}")
ROOT = Path(tempfile.mkdtemp(prefix="dw-sim-"))


def native(p):
    return "Z:" + str(p).replace("/", "\\") if WINE else str(p)


def run(cmd, env=None, timeout=60):
    return subprocess.run(WINE + [str(c) for c in cmd], env={**os.environ, **(env or {})}, timeout=timeout, stdout=subprocess.DEVNULL, stderr=sys.stderr if "--loud" in sys.argv else subprocess.DEVNULL).returncode


def tree(d):
    return {p.relative_to(d).as_posix(): p.read_bytes() for p in d.rglob("*") if p.is_file() and ".update" not in p.relative_to(d).parts}


class World:
    def __init__(self, name, mode="ok"):
        self.dir = ROOT / name
        # Đường dẫn có dấu cách và dấu tiếng Việt, như khi người dùng tự giải nén ở đâu đó.
        self.inst, rel = self.dir / "Thư mục của tôi/Deskway mới", self.dir / "rel"
        self.log = self.dir / "log.txt"
        for d, v, m in ((self.inst, "9.0.0", "ok"), (rel, "9.0.1", mode)):
            (d / "locales").mkdir(parents=True)
            shutil.copy2(SIM, d / EXE)
            shutil.copy2(HELPER_SRC, d / HELPER)
            (d / "Deskway.dll").write_text(f"{v}\n{m}\n", newline="\n")
            (d / "libcef.dll").write_text(v)
            (d / "locales/vi.pak").write_text("vi")
        # File chạy của bản mới phải khác bản cũ để bị thay thật.
        with open(rel / EXE, "ab") as f:
            f.write(b"\0" * 64)
        with open(rel / HELPER, "ab") as f:
            f.write(b"\0" * 64)
        (rel / "licenses.txt").write_text("moi")
        (self.inst / "locales/am.pak").write_text("am")
        self.old = tree(self.inst)
        self.new = tree(rel)
        assert run([SIM, "sign", native(rel), "9.0.1", "locales/am.pak"]) == 0
        st = self.inst / ".update/staging/9.0.1"
        (st / "files").mkdir(parents=True)
        for f in ("manifest.json", "manifest.json.sig"):
            shutil.copy2(rel / f, st / f)
        for p, b in self.new.items():
            if self.old.get(p) != b:
                (st / "files" / p).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(rel / p, st / "files" / p)
        (self.inst / ".update/ready.json").write_text(json.dumps({"version": "9.0.1"}))
        self.helper = self.inst / ".update/helper" / HELPER

    def call(self, cmd, cut=None, restart=False, timeout=60):
        self.helper.parent.mkdir(parents=True, exist_ok=True)
        if not self.helper.exists():
            shutil.copy2(HELPER_SRC, self.helper)
        env = {"SIM_LOG": native(self.log), "DESKWAY_UPDATE_SELFTEST": "1", "DESKWAY_UPDATE_WATCH_SECS": "8"}
        if cut:
            env["DESKWAY_UPDATE_CUT_AT"] = str(cut)
        # recover chạy đúng như lệnh trong RunOnce: không tham số nào khác.
        args = [cmd] if cmd == "recover" else [cmd, "--exe", EXE] + (["--restart"] if restart else [])
        return run([self.helper] + args, env, timeout)

    def open(self):
        return run([self.inst / EXE], {"SIM_LOG": native(self.log), "DESKWAY_UPDATE_SELFTEST": "1"})

    def lines(self):
        return self.log.read_text().split("\n")[:-1] if self.log.exists() else []

    def wait(self, last, secs=20):
        t = time.time()
        while time.time() - t < secs:
            if self.lines()[-1:] == [last]:
                time.sleep(0.3)
                return
            time.sleep(0.1)
        raise AssertionError(f"đợi '{last}', có {self.lines()}\n{self.update_log()}")

    def update_log(self):
        p = self.inst / ".update/update.log"
        return p.read_text(encoding="utf-8") if p.exists() else ""

    def is_(self, want, what):
        got = tree(self.inst)
        if got != want:
            diff = {k for k in {*got, *want} if got.get(k) != want.get(k)}
            raise AssertionError(f"{what}: khác ở {sorted(diff)}\n{self.update_log()}")


def normal():
    w = World("normal")
    assert w.call("apply", restart=True) == 0
    w.wait("9.0.1 open")
    w.is_(w.new, "sau cập nhật")
    assert not (w.inst / ".update/journal.json").exists()
    r = w.dir / "verify.json"
    assert run([w.inst / HELPER, "verify", native(r)]) == 0
    assert json.loads(r.read_text()) == {"version": "9.0.1", "bad": [], "pending": False}, r.read_text()


def quit_only():
    w = World("quit")
    assert w.call("apply") == 0
    w.is_(w.new, "cài khi tắt")
    assert w.lines() == [], "không được tự mở lại"
    w.open()
    w.wait("9.0.1 open")
    assert not (w.inst / ".update/journal.json").exists()


def cut(k):
    """Mất điện ở bước k. Trả về False khi không còn bước k."""
    w = World(f"cut{k}")
    code = w.call("apply", cut=k)
    if code != 86:
        assert code == 0
        return False
    if (w.inst / ".update/journal.json").exists() and json.loads((w.inst / ".update/journal.json").read_text())["phase"] == "trial":
        w.is_(w.new, f"bước {k}, đã thay xong")
        return True
    if k % 2 and (w.inst / EXE).exists():
        w.open()  # người dùng mở lại Deskway
        w.wait("9.0.0 open")
    else:
        # Windows đăng nhập lại: chạy lệnh RunOnce. Mất điện thêm một lần nữa ngay lúc đang sửa.
        w.call("recover", cut=2)
        assert w.call("recover") == 0, w.update_log()
    w.is_(w.old, f"bước {k}, sau khi sửa")
    w.open()
    assert w.lines()[-1] == "9.0.0 open"
    assert w.call("apply", restart=True) == 0
    w.wait("9.0.1 open")
    w.is_(w.new, f"bước {k}, cập nhật lại")
    return True


def tampered():
    w = World("tamper")
    (w.inst / ".update/staging/9.0.1/files/Deskway.dll").write_text("9.0.1\nok\n# them ma la\n")
    w.call("apply", restart=True)
    w.wait("9.0.0 open")
    w.is_(w.old, "file tải bị sửa")
    w = World("tamper-ready")
    (w.inst / ".update/ready.json").write_text(json.dumps({"version": "9.0.1", "files": ["../../x"]}))
    m = w.inst / ".update/staging/9.0.1/manifest.json"
    m.write_text(m.read_text().replace('"notes": ""', '"notes": "x"'))
    w.call("apply", restart=True)
    w.wait("9.0.0 open")
    w.is_(w.old, "bản kê bị sửa")


def broken(mode):
    w = World(f"broken-{mode}", mode)
    w.call("apply", restart=True)
    w.wait("9.0.0 open")
    w.is_(w.old, f"bản mới {mode}")
    assert json.loads((w.inst / ".update/failed.json").read_text()) == {"9.0.1": 3}
    if mode == "hang":
        assert w.lines() == ["9.0.0 open"], w.lines()
    if mode == "crash":
        assert w.lines() == ["9.0.1 crash", "9.0.0 open"], w.lines()


def crash_after_quit():
    """Cài khi tắt, không có ai theo dõi: người dùng tự mở, tắt ngang hai lần, lần ba về bản cũ."""
    w = World("crash-quit", "crash")
    assert w.call("apply") == 0
    for _ in range(3):
        w.open()
    w.wait("9.0.0 open")
    assert w.lines() == ["9.0.1 crash", "9.0.1 crash", "9.0.1 giveup", "9.0.0 open"], w.lines()
    w.is_(w.old, "về bản cũ")


def main():
    jobs = [normal, quit_only, tampered, lambda: broken("nohealth"), lambda: broken("crash"), lambda: broken("hang"), crash_after_quit]
    names = ["bình thường", "cài khi tắt", "file tải bị sửa", "bản mới không nạp được", "bản mới tắt ngang", "bản mới treo", "tắt ngang sau khi cài lúc tắt"]
    bad = 0
    with ThreadPoolExecutor(4) as ex:
        for name, f in [(n, ex.submit(j)) for n, j in zip(names, jobs)]:
            try:
                f.result()
                print(f"SIM đạt: {name}")
            except Exception as e:
                bad += 1
                print(f"SIM HỎNG: {name}: {str(e) or traceback.format_exc(limit=-1)}")
        cuts = [(k, ex.submit(cut, k)) for k in range(1, 41)]
        n = 0
        for k, f in cuts:
            try:
                n += bool(f.result())
            except Exception as e:
                bad += 1
                print(f"SIM HỎNG: mất điện ở bước {k}: {str(e) or traceback.format_exc(limit=-1)}")
    print(f"SIM: đã cắt ngang ở {n} bước, {bad} lỗi")
    if n < 10:
        bad += 1
        print("SIM HỎNG: số bước quá ít, bài thử cắt ngang không chạy đúng")
    shutil.rmtree(ROOT, ignore_errors=True)
    sys.exit(1 if bad else 0)


main()
