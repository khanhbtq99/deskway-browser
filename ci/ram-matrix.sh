#!/usr/bin/env bash
# So các cách giảm RAM khi 5 trong 6 tab bị ẩn. Chạy sau linux-run.sh (cần Xvfb và dist-linux).
# RAM thật = tổng PSS của các tiến trình Deskway + phần zram đang chiếm (bộ nhớ nén vẫn nằm trong RAM),
# để không "giảm RAM" bằng cách đẩy ra đĩa.
set -u
URLS="https://vnexpress.net/ https://dantri.com.vn/ https://www.youtube.com/ https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam https://github.com/"
export DISPLAY=:99 LD_LIBRARY_PATH=$PWD/dist-linux:${LD_LIBRARY_PATH:-}

echo "--- swap trước khi bật zram"; swapon --show
# Giả lập Memory Compression của Windows bằng zram (bộ nhớ nén trong RAM), tắt swap ra đĩa.
sudo swapoff -a || true
if sudo modprobe zram num_devices=1 2>/dev/null; then
  echo lz4 | sudo tee /sys/block/zram0/comp_algorithm >/dev/null || true
  echo 4G | sudo tee /sys/block/zram0/disksize >/dev/null
  sudo mkswap /dev/zram0 >/dev/null && sudo swapon -p 100 /dev/zram0
fi
echo "--- swap sau khi bật zram"; swapon --show
zram_mb() { if [ -r /sys/block/zram0/mm_stat ]; then awk '{printf "%d", $3/1048576}' /sys/block/zram0/mm_stat; else echo 0; fi; }
pss() { python3 ci/measure.py dist-linux/deskway | awk '{print $1}'; }

run() {
  local name=$1 mode=$2; shift 2
  local out=$RUNNER_TEMP/m-$name; rm -rf $out; mkdir -p $out
  local z0=$(zram_mb)
  env "$@" DESKWAY_PROFILE=$RUNNER_TEMP/mp-$name DESKWAY_SELFTEST=$out DESKWAY_SELFTEST_QUICK=1 DESKWAY_SELFTEST_MODE=$mode \
    DESKWAY_SELFTEST_URLS="$URLS" DESKWAY_SELFTEST_WAIT=40 \
    DESKWAY_CHROMIUM_FLAGS="--disable-gpu --disable-dev-shm-usage ${FLAGS:-}" timeout 180 ./dist-linux/deskway > $out/log 2>&1 &
  local pid=$!
  for i in $(seq 1 120); do [ -f $out/phase1.json ] && break; sleep 1; done
  sleep 3; local awake=$(pss) za=$(zram_mb)
  for i in $(seq 1 40); do [ -f $out/phase15.json ] && break; sleep 1; done
  local after=$(pss) zb=$(zram_mb)
  wait $pid
  local zd=$(( zb - za )); [ $zd -lt 0 ] && zd=0
  echo "MATRIX $name | 6 tab mở: ${awake} MB | sau khi ẩn 5 tab: ${after} MB + zram ${zd} MB = $(( after + zd )) MB | mở lại: $(cat $out/resume.json 2>/dev/null || echo '-')"
  grep -a "deskway-cold" $out/log | grep -v "lệnh 1[12] được" | head -24
}
run ngu sleep
run lanh-chi-dong-bang cold DESKWAY_COLD_NOTRIM=1
run lanh-day-du cold
FLAGS=--enable-low-end-device-mode run lanh-day-du-may-yeu cold
