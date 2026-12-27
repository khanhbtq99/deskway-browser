# Vẽ ba nút cạnh khung xem nhanh (đóng, mở thành tab, chia đôi) thành một thanh dọc liền khối, bo tròn hai đầu,
# theo màu của kiểu A (ui/sidebar.css). Chạy: python3 tools/gen-glance.py  -> assets/glance/*.png
from PIL import Image, ImageDraw
import os
OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "glance")
S = 36          # cỡ một nút ở 1x
SS = 8          # vẽ to rồi thu nhỏ cho mịn
THEMES = {
    # nền, viền, nét thường, nét khi rê, nền khi rê, nền khi bấm
    "dark":  ((0x24, 0x26, 0x2c, 245), (235, 238, 245, 30), (0xc4, 0xc8, 0xd2, 255), (0xf3, 0xf5, 0xf9, 255), (0x31, 0x34, 0x3b, 250), (0x3a, 0x3d, 0x45, 252)),
    "light": ((0xf6, 0xf7, 0xf9, 245), (20, 24, 40, 34), (0x4d, 0x52, 0x5e, 255), (0x16, 0x18, 0x1d, 255), (0xe6, 0xe8, 0xed, 250), (0xdc, 0xdf, 0xe6, 252)),
}
POS = {"close": "top", "open": "mid", "split": "bot"}

def seg(draw, w, pos, bg, line, sc):
    r = w // 2
    # nền: bo tròn đầu trên với nút đầu, đầu dưới với nút cuối
    top = 0 if pos == "top" else -r
    bot = w if pos == "bot" else w + r
    draw.rounded_rectangle([0, top, w - 1, bot - 1], radius=r, fill=bg, outline=line, width=sc)
    if pos != "bot":   # vạch ngăn mảnh giữa hai nút, thụt vào hai bên
        draw.line([w * 0.32, w - sc / 2, w * 0.68, w - sc / 2], fill=line[:3] + (line[3] // 2,), width=sc)

def glyph(draw, w, kind, fg, sc):
    lw = int(1.5 * sc)
    c = w / 2
    a = 5.2 * sc
    if kind == "close":
        draw.line([c - a, c - a, c + a, c + a], fill=fg, width=lw)
        draw.line([c - a, c + a, c + a, c - a], fill=fg, width=lw)
        for x, y in [(c - a, c - a), (c + a, c + a), (c - a, c + a), (c + a, c - a)]:
            draw.ellipse([x - lw / 2, y - lw / 2, x + lw / 2, y + lw / 2], fill=fg)
    elif kind == "open":
        # khung có mũi tên đi ra góc trên phải
        b = 6.0 * sc
        draw.line([c - b, c - b + 2.5 * sc, c - b, c + b], fill=fg, width=lw)
        draw.line([c - b, c + b, c + b - 2.5 * sc, c + b], fill=fg, width=lw)
        draw.line([c + b, c + 1.2 * sc, c + b, c + b - 2.5 * sc], fill=fg, width=lw)
        draw.line([c - b + 2.5 * sc, c - b, c - 1.2 * sc, c - b], fill=fg, width=lw)
        draw.arc([c - b, c - b, c - b + 5 * sc, c - b + 5 * sc], 180, 270, fill=fg, width=lw)
        draw.arc([c - b, c + b - 5 * sc, c - b + 5 * sc, c + b], 90, 180, fill=fg, width=lw)
        draw.arc([c + b - 5 * sc, c + b - 5 * sc, c + b, c + b], 0, 90, fill=fg, width=lw)
        t = 7.2 * sc
        draw.line([c - 0.4 * sc, c + 0.4 * sc, c + t, c - t], fill=fg, width=lw)
        draw.line([c + 2.2 * sc, c - t, c + t, c - t], fill=fg, width=lw)
        draw.line([c + t, c - t, c + t, c - 2.2 * sc], fill=fg, width=lw)
    else:
        # hai cột: khung bo góc chia đôi, nửa phải tô nhạt
        b = 6.4 * sc
        draw.rounded_rectangle([c - b, c - b * 0.82, c + b, c + b * 0.82], radius=2.6 * sc, outline=fg, width=lw)
        draw.line([c, c - b * 0.82, c, c + b * 0.82], fill=fg, width=lw)
        r, g, bl, _ = fg
        draw.rounded_rectangle([c + lw / 2, c - b * 0.82 + lw / 2, c + b - lw / 2, c + b * 0.82 - lw / 2], radius=1.6 * sc, fill=(r, g, bl, 70))

def render(kind, theme, state, scale):
    bg, line, fg, fg_hot, bg_hot, bg_down = THEMES[theme]
    w = S * scale * SS
    sc = scale * SS
    im = Image.new("RGBA", (w, w), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    seg(d, w, POS[kind], {"n": bg, "h": bg_hot, "p": bg_down}[state], line, sc)
    glyph(d, w, kind, fg if state == "n" else fg_hot, sc)
    return im.resize((S * scale, S * scale), Image.LANCZOS)

for kind in POS:
    for theme in THEMES:
        for state, suf in (("n", ""), ("h", "-hover"), ("p", "-press")):
            for scale in (1, 2):
                render(kind, theme, state, scale).save(os.path.join(OUT, f"{kind}-{theme}{suf}@{scale}x.png"), optimize=True)
print("xong")
