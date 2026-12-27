#!/usr/bin/env bash
# Thử phần AI ngoài CEF. Cần electron: ELECTRON=/đường/dẫn/electron. Chia các bài ra 3 phần chạy cùng lúc.
set -u
cd "$(dirname "$0")/../.."
cargo build --features dox --example ai_host 2>&1 | grep -E "^error" -A8
E=${ELECTRON:-electron}
run() { local d=$((80 + $1)); shift; Xvfb :$d -screen 0 1400x900x24 >/dev/null 2>&1 & local x=$!; sleep 1; DISPLAY=:$d timeout 170 "$E" --no-sandbox --disable-gpu tests/ai/run.js "$@" 2>&1 | grep -v -i "dbus\|gpu\|ERROR:"; kill $x; }
if [ $# -gt 0 ]; then run 9 "$@"; exit; fi
run 1 1 2 3 4 5 6 7 > /tmp/ai-t1.txt & run 2 8 9 10 11 12 13 14 > /tmp/ai-t2.txt & run 3 15 16 17 18 19 20 21 22 23 24 25 > /tmp/ai-t3.txt & 
wait
cat /tmp/ai-t1.txt /tmp/ai-t2.txt /tmp/ai-t3.txt
