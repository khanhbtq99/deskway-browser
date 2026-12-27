#!/usr/bin/env bash
# Kiểm một bản thử trước khi duyệt thành bản ổn định:
#   ci/check-release.sh <thư mục có manifest.json và manifest.json.sig> <phiên bản> <bản ổn định hiện tại hoặc rỗng> <danh sách file.tsv: tên<TAB>cỡ>
# Khoá công khai lấy từ biến PUBKEY, và PUBKEY_SPARE nếu có.
set -euo pipefail
export LC_ALL=C
dir=$1 ver=$2 now=$3 assets=$4
fail() { echo "::error::$1"; exit 1; }
[[ "$ver" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "Số phiên bản phải có dạng 0.2.116"
[[ "${PUBKEY:-}" =~ ^[0-9a-f]{64}$ ]] || fail "Chưa có biến DESKWAY_UPDATE_PUBKEY"
unhex() { python3 -c 'import sys; sys.stdout.buffer.write(bytes.fromhex(sys.stdin.read().strip()))'; }
unhex < "$dir/manifest.json.sig" > "$dir/sig.bin"
good=""
for k in "$PUBKEY" "${PUBKEY_SPARE:-}"; do
  [ -n "$k" ] || continue
  # Vỏ DER cố định của khoá công khai Ed25519, theo sau là 32 byte khoá.
  printf '302a300506032b6570032100%s' "$k" | unhex > "$dir/pub.der"
  if openssl pkeyutl -verify -pubin -keyform DER -inkey "$dir/pub.der" -rawin -in "$dir/manifest.json" -sigfile "$dir/sig.bin" >/dev/null 2>&1; then good=1; fi
done
[ -n "$good" ] || fail "Chữ ký của bản $ver không đúng"
[ "$(jq -r .version "$dir/manifest.json")" = "$ver" ] || fail "Bản kê không phải của $ver"
if [ -n "$now" ]; then
  [ "$now" != "$ver" ] && [ "$(printf '%s\n%s\n' "$now" "$ver" | sort -V | tail -1)" = "$ver" ] || fail "$ver không mới hơn bản ổn định hiện tại ($now): máy đã cài sẽ không nhận"
fi
# Mọi file trong bản kê phải có trên bản phát hành, đúng cỡ.
missing=$(jq -r '.files[] | [(.name // .path), (.size|tostring)] | @tsv' "$dir/manifest.json" | sort | comm -23 - <(sort "$assets"))
[ -z "$missing" ] || fail "Bản phát hành thiếu hoặc sai cỡ file: $(echo "$missing" | head -5 | tr '\n\t' ' :')"
echo "Bản $ver: chữ ký đúng, đủ $(jq '.files | length' "$dir/manifest.json") file, mới hơn ${now:-chưa có bản nào}"
