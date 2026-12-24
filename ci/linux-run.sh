#!/usr/bin/env bash
# Chạy Deskway thật dưới Xvfb, đo RAM, chụp màn hình, so với Chrome (và Zen nếu tải được).
set -u
OUT=$PWD/selftest; mkdir -p $OUT
URLS="https://vnexpress.net/ https://dantri.com.vn/ https://www.youtube.com/ https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam https://github.com/"
export DISPLAY=:99
Xvfb :99 -screen 0 1400x800x24 >/dev/null 2>&1 &
sleep 2
shot() { import -window root -quality 70 -resize 1400x800 "$OUT/$1.jpg"; }
mem() { python3 ci/measure.py "$1"; }
procs() { ps -eo pid,rss,args --sort=-rss | grep "[d]ist-linux/deskway" | awk '{t=$0; type="browser"; if (match(t,/--type=[a-z-]+/)) type=substr(t,RSTART+7,RLENGTH-7); sub_="" ; if (match(t,/--utility-sub-type=[a-zA-Z.]+/)) sub_=substr(t,RSTART+19,RLENGTH-19); if (match(t,/--renderer-client-id=[0-9]+/)) sub_="client " substr(t,RSTART+21,RLENGTH-21); printf "   %-10s %-28s %6d MB\n", type, sub_, $2/1024}'; }

echo "=== Deskway ==="
export DESKWAY_PROFILE=$RUNNER_TEMP/dw-profile DESKWAY_SELFTEST=$OUT DESKWAY_SELFTEST_URLS="$URLS" DESKWAY_SELFTEST_WAIT=40
export DESKWAY_CHROMIUM_FLAGS="--disable-gpu --disable-dev-shm-usage"
export LD_LIBRARY_PATH=$PWD/dist-linux:${LD_LIBRARY_PATH:-}
start=$(date +%s.%N)
timeout 240 ./dist-linux/deskway > $OUT/deskway.log 2>&1 &
DW=$!
for i in $(seq 1 30); do [ -d "$DESKWAY_PROFILE/User Data" ] && break; sleep 0.2; done
sleep 6; shot dw-0-start; xwininfo -root -tree | grep -i -E "deskway|[0-9]+x[0-9]+\+" | head -15; echo "RAM sau 6 giây (1 tab + thanh bên): $(mem dist-linux/deskway)"
for i in $(seq 1 120); do [ -f $OUT/phase1.json ] && break; sleep 1; done
echo "RAM 6 tab đang thức: $(mem dist-linux/deskway)"; procs; shot dw-1-tabs
for i in $(seq 1 30); do [ -f $OUT/phase15.json ] && break; sleep 1; done
echo "RAM sau khi cho 5 tab ngủ (chỉ còn tab đang xem): $(mem dist-linux/deskway)"; procs
for i in $(seq 1 60); do [ -f $OUT/phase2.json ] && break; sleep 1; done
sleep 8; shot dw-2-split
for i in $(seq 1 60); do [ -f $OUT/phase3.json ] && break; sleep 1; done
sleep 8; shot dw-3-webstore
wait $DW; echo "Deskway thoát với mã $?"
echo "--- thời gian khởi động"; cat $OUT/startup.json $OUT/ready.json 2>/dev/null; echo
for f in $OUT/phase*.json; do echo "--- $f"; cat $f; done
echo "--- nhật ký Deskway"; grep -v -i dbus $OUT/deskway.log | tail -40; grep -v -i dbus "$DESKWAY_PROFILE/deskway.log" 2>/dev/null | tail -60

echo "=== YouTube: chặn quảng cáo + SponsorBlock ==="
VID=""
for p in 0a1b 3f2c 7d4e b5a9 e1c3 4c8d 9b0f; do
  VID=$(curl -s "https://sponsor.ajay.app/api/skipSegments/$p?categories=%5B%22sponsor%22%5D" | python3 -c "import sys,json
try:
  d=json.load(sys.stdin); c=[x for x in d if any(s['segment'][0]>20 for s in x['segments'])]; print(c[0]['videoID'] if c else '')
except Exception: print('')")
  [ -n "$VID" ] && break
done
echo "Video có đoạn tài trợ: $VID"
if [ -n "$VID" ]; then
  ytrun() { # $1 tên, $2 file settings.json
    rm -rf $RUNNER_TEMP/dw-yt-$1; mkdir -p $RUNNER_TEMP/dw-yt-$1 $RUNNER_TEMP/st-yt-$1
    [ -n "$2" ] && echo "$2" > $RUNNER_TEMP/dw-yt-$1/settings.json
    DESKWAY_PROFILE=$RUNNER_TEMP/dw-yt-$1 DESKWAY_SELFTEST=$RUNNER_TEMP/st-yt-$1 DESKWAY_SELFTEST_URLS="https://www.youtube.com/watch?v=$VID" DESKWAY_SELFTEST_WAIT=60 \
      DESKWAY_CHROMIUM_FLAGS="--disable-gpu --disable-dev-shm-usage --autoplay-policy=no-user-gesture-required" timeout 120 ./dist-linux/deskway > $OUT/yt-$1.log 2>&1 &
    sleep 35; shot dw-yt-$1
    pkill -f dist-linux/deskway; sleep 3
    echo "--- nhật ký mô-đun YouTube ($1)"; grep "deskway-yt" $OUT/yt-$1.log | grep -v "pruned ad data [0-9][0-9]" | head -20
  }
  ytrun on ""
  ytrun off '{"adblock": false, "sponsorblock": false}'
  if command -v google-chrome >/dev/null; then
    google-chrome --no-first-run --no-default-browser-check --disable-gpu --autoplay-policy=no-user-gesture-required --user-data-dir=$RUNNER_TEMP/chrome-yt --window-size=1400,800 "https://www.youtube.com/watch?v=$VID" > /dev/null 2>&1 &
    sleep 30; shot chrome-yt; pkill -f /opt/google/chrome/chrome; sleep 2
  fi
fi

echo "=== Google Chrome cùng 6 trang ==="
if command -v google-chrome >/dev/null; then
  google-chrome --version
  google-chrome --no-first-run --no-default-browser-check --disable-gpu --disable-dev-shm-usage --user-data-dir=$RUNNER_TEMP/chrome-prof --window-size=1400,800 about:blank $URLS > /dev/null 2>&1 &
  sleep 46; echo "RAM Chrome 6 tab: $(mem /opt/google/chrome/chrome)"; shot chrome-1-tabs
  pkill -f /opt/google/chrome/chrome; sleep 2
fi

echo "=== Zen cùng 6 trang ==="
if [ -x ./zen/zen ]; then
  ./zen/zen --version 2>/dev/null
  mkdir -p $RUNNER_TEMP/zen-prof
  ./zen/zen --new-instance --profile $RUNNER_TEMP/zen-prof $URLS > /dev/null 2>&1 &
  sleep 46; echo "RAM Zen 6 tab: $(mem zen/zen)"; shot zen-1-tabs
  pkill -f zen/zen; sleep 2
fi

echo "=== Ảnh chụp (base64) ==="
for f in $OUT/*.jpg; do echo "BEGIN-IMAGE $(basename $f)"; base64 -w 0 $f; echo; echo "END-IMAGE"; done
