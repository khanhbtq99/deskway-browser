#!/usr/bin/env bash
# Thử kho mật khẩu: nhập CSV giả, mở trang đăng nhập trên máy, xem Deskway có tự điền không.
# Cũng mở chrome://password-manager/settings để xem trang đó có dùng được trong tab Deskway không.
set -u
OUT=$PWD/selftest-login; mkdir -p $OUT
export DISPLAY=:98
Xvfb :98 -screen 0 1400x800x24 >/dev/null 2>&1 &
sleep 2
(cd ci/login-site && python3 -m http.server 8765 --bind 127.0.0.1 >/dev/null 2>&1 &)
sleep 1
cat > $RUNNER_TEMP/pw.csv <<'CSV'
name,url,username,password,note
127.0.0.1,http://127.0.0.1:8765/,nguoi-thu@example.com,mat-khau-thu-123,
khac,https://example.com/,nguoi-khac,khong-duoc-dien,
CSV
export DESKWAY_PROFILE=$RUNNER_TEMP/dw-login DESKWAY_SELFTEST=$OUT DESKWAY_SELFTEST_WAIT=12 DESKWAY_SELFTEST_QUICK=1
export DESKWAY_SELFTEST_CSV=$RUNNER_TEMP/pw.csv
# Không có người bấm: giả lập bấm Điền trên thẻ của Deskway (bản thật chỉ điền khi người dùng bấm).
export DESKWAY_SELFTEST_PRESS_FILL=1
export DESKWAY_SELFTEST_URLS="deskway://settings http://127.0.0.1:8765/index.html http://127.0.0.1:8765/late.html http://127.0.0.1:8765/save.html http://127.0.0.1:8765/signup.html http://127.0.0.1:8765/hostile.html"
export DESKWAY_CHROMIUM_FLAGS="--disable-gpu --disable-dev-shm-usage"
export LD_LIBRARY_PATH=$PWD/dist-linux:${LD_LIBRARY_PATH:-}
timeout 120 ./dist-linux/deskway > $OUT/deskway.log 2>&1 &
DW=$!
sleep 11; import -window root -quality 80 $OUT/settings-tab.jpg
wait $DW
grep -a "deskway-login" $OUT/deskway.log
echo "--- Tab sau khi tải ---"
python3 -c "import json;[print(t['url'],'|',t['title']) for t in json.load(open('$OUT/phase1.json'))['tabs']]" 2>/dev/null
echo "--- File kho trên đĩa có lộ mật khẩu không ---"
if grep -q "mat-khau-thu-123" "$DESKWAY_PROFILE/passwords.bin"; then echo "LỘ"; else echo "không thấy mật khẩu dạng chữ thường"; fi
grep -a "\[deskway-loginsave\] hỏi lưu cho 127.0.0.1" $OUT/deskway.log >/dev/null && echo "LOGINSAVE_OK" || echo "LOGINSAVE_FAIL"
grep -a "\[deskway-newpw\] gợi ý mật khẩu mạnh cho 127.0.0.1" $OUT/deskway.log >/dev/null && echo "GENPW_OK" || echo "GENPW_FAIL"
grep -a -c "mat-khau-moi-456" $OUT/deskway.log | sed 's/^/Số dòng nhật ký có mật khẩu (phải là 0): /'
grep -a "trang=/index.html user=nguoi-thu@example.com passlen=16" $OUT/deskway.log >/dev/null && grep -a "trang=/late.html user=nguoi-thu@example.com passlen=16" $OUT/deskway.log >/dev/null && echo "LOGIN_OK" || echo "LOGIN_FAIL"

echo "--- Trang xấu (thay console.log, hàm điền, nghe ô mật khẩu, giả tin lưu mật khẩu mạnh) ---"
grep -a "hostile" $OUT/deskway.log
grep -a "lưu mật khẩu mạnh Deskway đã tạo" $OUT/deskway.log >/dev/null && echo "HOSTILE_SAVE_FAIL (trang giả tin đã lưu không hỏi)" || echo "HOSTILE_SAVE_OK (không lưu không hỏi)"
grep -a "hostile-stole-via-dwFill" $OUT/deskway.log >/dev/null && echo "HOSTILE_DWFILL_FAIL" || echo "HOSTILE_DWFILL_OK (không còn gọi hàm trên trang)"
for pw in mat-khau-thu-123 bi-ghi-de-999; do echo "Số dòng nhật ký có $pw (phải là 0): $(grep -a -c "$pw" $OUT/deskway.log)"; done

echo "BEGIN-IMAGE settings-tab.jpg"; base64 -w 0 $OUT/settings-tab.jpg; echo; echo "END-IMAGE"
