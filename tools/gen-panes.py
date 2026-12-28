# Vẽ hai nút của từng trang khi chia màn hình (đổi chỗ, đóng) thành một thanh ngang liền khối theo màu của Calm Workspace
# (ui/calm.css). Chạy: python3 tools/gen-panes.py  -> assets/panes/*.png
from PIL import Image, ImageDraw
import os
OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "panes")
W, H, SS = 34, 30, 8   # cỡ một nút ở 1x; vẽ to rồi thu nhỏ cho mịn
THEMES = {
    # nền, viền, nét thường, nét khi rê, nền khi rê, nền khi bấm, màu nhấn (đang chọn bằng bàn phím)
    "dark":  ((0x26, 0x28, 0x2f, 255), (0x44, 0x47, 0x50, 255), (0xa8, 0xac, 0xb8, 255), (0xec, 0xee, 0xf3, 255), (0x33, 0x36, 0x3e, 255), (0x3d, 0x40, 0x49, 255), (0x86, 0xa6, 0xf0, 255)),
    "light": ((0xff, 0xff, 0xff, 255), (0xcf, 0xd2, 0xda, 255), (0x4d, 0x52, 0x5e, 255), (0x17, 0x1a, 0x21, 255), (0xec, 0xee, 0xf2, 255), (0xdf, 0xe2, 0xe9, 255), (0x3a, 0x63, 0xc9, 255)),
}

def render(kind, theme, state, scale):
    bg, line, fg, fg_hot, bg_hot, bg_down, acc = THEMES[theme]
    k = scale * SS
    w, h, r = W * k, H * k, 10 * k
    im = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    # Nút đầu bo bên trái, nút cuối bo bên phải; phần thừa vẽ tràn ra ngoài ảnh.
    x0, x1 = (0, w + r) if kind == "swap" else (-r, w - 1)
    d.rounded_rectangle([x0, 0, x1, h - 1], radius=r, fill={"h": bg_hot, "p": bg_down}.get(state, bg), outline=line, width=k)
    if state == "f":
        d.rounded_rectangle([3 * k, 3 * k, w - 3 * k, h - 3 * k], radius=7 * k, outline=acc, width=2 * k)
    c = (w / 2, h / 2)
    col, lw = (fg if state == "n" else fg_hot), int(1.5 * k)
    def seg(*pts):
        p = [(c[0] + x * k, c[1] + y * k) for x, y in pts]
        d.line(p, fill=col, width=lw, joint="curve")
        for x, y in (p[0], p[-1]):
            d.ellipse([x - lw / 2, y - lw / 2, x + lw / 2, y + lw / 2], fill=col)
    if kind == "close":
        seg((-4.2, -4.2), (4.2, 4.2)); seg((-4.2, 4.2), (4.2, -4.2))
    else:  # hai mũi tên ngược chiều
        seg((-5.5, -3), (5.5, -3)); seg((2.7, -5.8), (5.5, -3), (2.7, -.2))
        seg((5.5, 3), (-5.5, 3)); seg((-2.7, .2), (-5.5, 3), (-2.7, 5.8))
    return im.resize((W * scale, H * scale), Image.LANCZOS)

os.makedirs(OUT, exist_ok=True)
for kind in ("swap", "close"):
    for theme in THEMES:
        for state, suf in (("n", ""), ("h", "-hover"), ("p", "-press"), ("f", "-focus")):
            for scale in (1, 2):
                render(kind, theme, state, scale).save(os.path.join(OUT, f"{kind}-{theme}{suf}@{scale}x.png"), optimize=True)
print("xong")
