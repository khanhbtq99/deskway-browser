#!/usr/bin/env bash
# Thử tiện ích Chrome trong tab Deskway (tab kiểu Alloy): nạp một tiện ích giải nén có content script,
# mở một trang, xem tiêu đề tab có dấu "[dw-ext]" không.
set -u
OUT=$PWD/selftest-ext; mkdir -p $OUT
export DISPLAY=:97
Xvfb :97 -screen 0 1400x800x24 >/dev/null 2>&1 &
sleep 2
(cd ci/login-site && python3 -m http.server 8766 --bind 127.0.0.1 >/dev/null 2>&1 &)
sleep 1
export DESKWAY_PROFILE=$RUNNER_TEMP/dw-ext DESKWAY_SELFTEST=$OUT DESKWAY_SELFTEST_WAIT=15 DESKWAY_SELFTEST_QUICK=1
export DESKWAY_SELFTEST_URLS="http://127.0.0.1:8766/index.html"
export DESKWAY_CHROMIUM_FLAGS="--disable-gpu --disable-dev-shm-usage --load-extension=$PWD/ci/test-extension --disable-features=DisableLoadExtensionCommandLineSwitch"
export LD_LIBRARY_PATH=$PWD/dist-linux:${LD_LIBRARY_PATH:-}
timeout 90 ./dist-linux/deskway > $OUT/deskway.log 2>&1
python3 -c "import json;[print(t['url'],'|',t['title']) for t in json.load(open('$OUT/phase1.json'))['tabs']]" 2>/dev/null
grep -a "dw-ext-test\|extension" $OUT/deskway.log | head -10
if python3 -c "import json,sys;sys.exit(0 if any('[dw-ext]' in t['title'] for t in json.load(open('$OUT/phase1.json'))['tabs']) else 1)" 2>/dev/null; then echo "EXT_OK"; else echo "EXT_FAIL"; fi
