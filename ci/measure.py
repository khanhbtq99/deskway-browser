#!/usr/bin/env python3
"""Cộng RAM (PSS) của mọi tiến trình có đường dẫn chứa chuỗi cho trước. In MB."""
import os, sys
needle = sys.argv[1]
total = 0
procs = 0
for pid in os.listdir("/proc"):
    if not pid.isdigit():
        continue
    try:
        exe = os.readlink(f"/proc/{pid}/exe")
        cmd = open(f"/proc/{pid}/cmdline", "rb").read().replace(b"\0", b" ").decode(errors="ignore")
    except OSError:
        continue
    if needle not in exe and needle not in cmd.split(" ")[0]:
        continue
    try:
        for line in open(f"/proc/{pid}/smaps_rollup"):
            if line.startswith("Pss:"):
                total += int(line.split()[1])
                procs += 1
    except OSError:
        pass
print(f"{total/1024:.0f} MB in {procs} processes")
