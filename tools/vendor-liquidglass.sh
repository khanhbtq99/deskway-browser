#!/usr/bin/env bash
# Tạo lại ui/liquidglass.js từ gói npm chính thức, để ai cũng kiểm được file trong repo đúng là bản gốc.
# Chỉ đổi hai chỗ: bọc trong một hàm và thay dòng `export` bằng window.LiquidGlassLib, vì trang giao diện
# của Deskway mở bằng file:// và Chromium không cho nạp module từ file://.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
(cd "$tmp" && npm pack --silent @ybouane/liquidglass@1.0.3 >/dev/null && tar xzf ./*.tgz)
src=$tmp/package/dist/index.js
echo "9630e5af0e9c27c3a88a2c4a7096a4f5e0f12e92afc6333f1552835dcc399bed  $src" | sha256sum -c --quiet
{
  cat tools/vendor-liquidglass.head
  echo '(() => {'
  sed -e '/^export {$/,/^};$/d' -e '/^\/\/# sourceMappingURL=/d' "$src"
  echo 'window.LiquidGlassLib = { LiquidGlass, DEFAULTS };'
  echo '})();'
} > ui/liquidglass.js
rm -rf "$tmp"
echo "ui/liquidglass.js: $(wc -c < ui/liquidglass.js) byte"
