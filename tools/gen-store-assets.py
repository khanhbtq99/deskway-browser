"""Vẽ các ô biểu tượng cho gói Microsoft Store từ biểu tượng có sẵn. Chạy lại khi đổi biểu tượng:
python3 tools/gen-store-assets.py (cần Pillow). Kết quả ở installer/store/Assets, đã đưa vào repo."""
import pathlib
from PIL import Image, IcoImagePlugin

root = pathlib.Path(__file__).resolve().parent.parent
out = root / "installer/store/Assets"
out.mkdir(parents=True, exist_ok=True)
big = Image.open(root / "assets/icon/deskway-512.png").convert("RGBA")
ico = IcoImagePlugin.IcoFile(open(root / "assets/icon/deskway.ico", "rb"))
sizes = {s[0] for s in ico.sizes()}


def icon(n):
    # Cỡ nhỏ lấy đúng hình đã vẽ riêng trong .ico (nét rõ hơn thu từ hình lớn).
    if n in sizes and n < 128:
        return ico.getimage((n, n)).convert("RGBA")
    return big.resize((n, n), Image.LANCZOS)


def tile(canvas, share):
    """Biểu tượng nằm giữa ô trong suốt, chiếm `share` cạnh ô."""
    n = round(canvas * share)
    im = Image.new("RGBA", (canvas, canvas), (0, 0, 0, 0))
    im.alpha_composite(icon(n), ((canvas - n) // 2, (canvas - n) // 2))
    return im


for scale in (100, 125, 150, 200, 400):
    k = scale / 100
    tile(round(44 * k), 1.0).save(out / f"Square44x44Logo.scale-{scale}.png", optimize=True)
    tile(round(50 * k), 1.0).save(out / f"StoreLogo.scale-{scale}.png", optimize=True)
    if scale < 400:
        tile(round(150 * k), 0.66).save(out / f"Square150x150Logo.scale-{scale}.png", optimize=True)
for n in (16, 20, 24, 32, 40, 48, 64, 256):
    for alt in ("", "_altform-unplated", "_altform-lightunplated"):
        icon(n).save(out / f"Square44x44Logo.targetsize-{n}{alt}.png", optimize=True)
