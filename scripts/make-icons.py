#!/usr/bin/env python3
"""
Cova mağara logosunu çizer ve tüm ikon dosyalarını yeniden üretir.

Çizim `src/components/ui/CovaLogo.tsx` ile aynı geometriyi kullanır (64 birimlik
tuval): gece mavisi kemerli kaya, ağzında bal rengi ışık, içeriden bakan iki göz.
Her boyut 16 kat büyük çizilip küçültülür; böylece 16 px'te bile kenarlar temiz
kalır.

Kullanım (depo kökünden):  python3 scripts/make-icons.py
Gereken tek paket Pillow'dur (`pip install pillow`); proje bağımlılığı değildir,
yalnızca ikonlar değişince çalıştırılır. Üretilen dosyalar depoya eklenir.
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

try:
    from PIL import Image, ImageChops, ImageDraw, ImageFilter
except ImportError:  # pragma: no cover - yalnızca yerel araç
    sys.exit("Pillow gerekli: pip install pillow")

ROOT = Path(__file__).resolve().parent.parent
TAURI_ICONS = ROOT / "src-tauri" / "icons"
EXT_ICONS = ROOT / "extensions" / "cova-claude-bridge" / "icons"

SS = 16  # süper örnekleme: 64 birim -> 1024 px

Point = tuple[float, float]


def hex_rgb(h: str) -> tuple[int, int, int]:
    h = h.lstrip("#")
    return int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16)


def bezier(p0: Point, p1: Point, p2: Point, p3: Point, n: int = 48) -> list[Point]:
    out = []
    for i in range(n + 1):
        t = i / n
        u = 1 - t
        x = u**3 * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t**3 * p3[0]
        y = u**3 * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t**3 * p3[1]
        out.append((x, y))
    return out


def dome(left: float, right: float, top: float, base: float, shoulder: float) -> list[Point]:
    """Kemerli tepe, düz taban: CovaLogo.tsx'teki iki kübik eğri."""
    mid = (left + right) / 2
    pts = bezier((left, base), (left, shoulder), (mid - (right - left) * 0.27, top), (mid, top))
    pts += bezier((mid, top), (mid + (right - left) * 0.27, top), (right, shoulder), (right, base))[1:]
    return pts


# Logonun 64 birimlik geometrisi (CovaLogo.tsx ile aynı).
ROCK = dome(5, 59, 8, 57, 27)
MOUTH = dome(17.5, 46.5, 27.5, 57, 38)
EYES = [(27.2, 44.0), (36.8, 44.0)]
EYE_R = (2.5, 3.4)


class Canvas:
    """64 birimlik koordinatları süper örneklenmiş piksellere çevirir."""

    def __init__(self, scale: float = 1.0, dx: float = 0.0, dy: float = 0.0):
        self.size = 64 * SS
        self.k = SS * scale
        self.dx = dx * SS
        self.dy = dy * SS

    def pt(self, p: Point) -> tuple[float, float]:
        return (p[0] * self.k + self.dx, p[1] * self.k + self.dy)

    def poly(self, pts: list[Point]) -> list[tuple[float, float]]:
        return [self.pt(p) for p in pts]

    def mask(self) -> Image.Image:
        return Image.new("L", (self.size, self.size), 0)


def vertical_gradient(size: int, top: str, bottom: str) -> Image.Image:
    t, b = hex_rgb(top), hex_rgb(bottom)
    col = Image.new("RGBA", (1, size))
    for y in range(size):
        f = y / max(1, size - 1)
        col.putpixel((0, y), tuple(round(t[i] + (b[i] - t[i]) * f) for i in range(3)) + (255,))
    return col.resize((size, size))


def radial_gradient(size: int, center: tuple[float, float], radius: float, stops: list[tuple[float, str]]) -> Image.Image:
    """Merkezden dışa doğru renk duraklı dairesel geçiş (küçük çizilip büyütülür)."""
    small = 256
    k = size / small
    img = Image.new("RGBA", (small, small))
    px = img.load()
    cols = [(o, hex_rgb(c)) for o, c in stops]
    for y in range(small):
        for x in range(small):
            d = math.hypot(x * k - center[0], y * k - center[1]) / radius
            d = min(1.0, d)
            for i in range(len(cols) - 1):
                o0, c0 = cols[i]
                o1, c1 = cols[i + 1]
                if d <= o1 or i == len(cols) - 2:
                    f = 0 if o1 == o0 else max(0.0, min(1.0, (d - o0) / (o1 - o0)))
                    px[x, y] = tuple(round(c0[j] + (c1[j] - c0[j]) * f) for j in range(3)) + (255,)
                    break
    return img.resize((size, size), Image.BICUBIC)


def paint(base: Image.Image, fill: Image.Image, mask: Image.Image) -> None:
    base.alpha_composite(Image.composite(fill, Image.new("RGBA", base.size, (0, 0, 0, 0)), mask))


def draw_cave(img: Image.Image, cv: Canvas, *, rock_top: str, rock_bottom: str, rim: bool) -> None:
    size = cv.size
    # Kaya.
    rock_mask = cv.mask()
    ImageDraw.Draw(rock_mask).polygon(cv.poly(ROCK), fill=255)
    paint(img, vertical_gradient(size, rock_top, rock_bottom), rock_mask)

    # Kayanın tepesinde ince ışık kenarı.
    if rim:
        rim_img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        arc = bezier((12, 30), (17, 18), (24, 13), (32, 13))
        w = round(2.2 * cv.k)
        dr = ImageDraw.Draw(rim_img)
        dr.line(cv.poly(arc), fill=(255, 255, 255, 255), width=w, joint="curve")
        for p in (arc[0], arc[-1]):  # yuvarlak uçlar
            x, y = cv.pt(p)
            dr.ellipse((x - w / 2, y - w / 2, x + w / 2, y + w / 2), fill=(255, 255, 255, 255))
        rim_img.putalpha(rim_img.getchannel("A").point(lambda a: a * 40 // 255))
        img.alpha_composite(rim_img)

    # Ağızdan kayaya taşan sıcak ışık (kayanın içinde kalır).
    spill = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    cx, cy = cv.pt((32, 55))
    r = 20 * cv.k
    ImageDraw.Draw(spill).ellipse((cx - r, cy - r * 0.8, cx + r, cy + r * 0.8), fill=hex_rgb("#ff9f3a") + (120,))
    spill = spill.filter(ImageFilter.GaussianBlur(7 * cv.k))
    spill.putalpha(ImageChops.multiply(spill.getchannel("A"), rock_mask))
    img.alpha_composite(spill)

    # Mağara ağzı.
    mouth_mask = cv.mask()
    ImageDraw.Draw(mouth_mask).polygon(cv.poly(MOUTH), fill=255)
    glow = radial_gradient(
        size,
        cv.pt((32, 54.6)),
        23 * cv.k,
        [(0.0, "#ffe7ad"), (0.38, "#ffb547"), (0.78, "#b8561c"), (1.0, "#4a2010")],
    )
    paint(img, glow, mouth_mask)

    # Gözler: hafif parıltı + açık renkli göz.
    eyes = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    halo = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    de, dh = ImageDraw.Draw(eyes), ImageDraw.Draw(halo)
    for e in EYES:
        x, y = cv.pt(e)
        rx, ry = EYE_R[0] * cv.k, EYE_R[1] * cv.k
        dh.ellipse((x - rx * 2, y - ry * 1.7, x + rx * 2, y + ry * 1.7), fill=(255, 244, 214, 110))
        de.ellipse((x - rx, y - ry, x + rx, y + ry), fill=(255, 248, 228, 255))
    img.alpha_composite(halo.filter(ImageFilter.GaussianBlur(2.2 * cv.k)))
    img.alpha_composite(eyes)

    # Zemin.
    ground = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    x0, y0 = cv.pt((3, 56))
    x1, y1 = cv.pt((61, 59))
    ImageDraw.Draw(ground).rounded_rectangle((x0, y0, x1, y1), radius=1.5 * cv.k, fill=hex_rgb("#0a0d1c") + (255,))
    img.alpha_composite(ground)


def app_icon() -> Image.Image:
    """Uygulama ikonu: yumuşak köşeli gece karosu üzerinde mağara."""
    size = 64 * SS
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    tile = Image.new("L", (size, size), 0)
    pad = 2 * SS
    ImageDraw.Draw(tile).rounded_rectangle((pad, pad, size - pad, size - pad), radius=14 * SS, fill=255)
    paint(img, vertical_gradient(size, "#3d4c94", "#141935"), tile)
    # Karonun tepesinde yumuşak ışık.
    sheen = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    ImageDraw.Draw(sheen).ellipse((-8 * SS, -26 * SS, 72 * SS, 22 * SS), fill=(255, 255, 255, 34))
    sheen = sheen.filter(ImageFilter.GaussianBlur(6 * SS))
    sheen.putalpha(ImageChops.multiply(sheen.getchannel("A"), tile))
    img.alpha_composite(sheen)
    # Mağarayı karonun içine yerleştir; zemin karonun alt kenarına yakın.
    cv = Canvas(scale=0.82, dx=32 - 32 * 0.82, dy=55.5 - 59 * 0.82)
    cave = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw_cave(cave, cv, rock_top="#1d2550", rock_bottom="#0b0f20", rim=True)
    cave.putalpha(ImageChops.multiply(cave.getchannel("A"), tile))
    img.alpha_composite(cave)
    return img


def tray_icon() -> Image.Image:
    """Tepsi ikonu: açık ve koyu görev çubuğunda okunur, yüksek kontrastlı."""
    size = 64 * SS
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    cv = Canvas(scale=1.08, dx=32 - 32 * 1.08, dy=60.5 - 57 * 1.08)
    outline = cv.mask()
    ImageDraw.Draw(outline).polygon(cv.poly(ROCK), fill=255)
    outline = outline.filter(ImageFilter.MaxFilter(2 * (round(2.4 * SS) // 2) + 1))
    paint(img, Image.new("RGBA", (size, size), hex_rgb("#0d1124") + (255,)), outline)
    rock = cv.mask()
    ImageDraw.Draw(rock).polygon(cv.poly(ROCK), fill=255)
    paint(img, Image.new("RGBA", (size, size), hex_rgb("#f2efe6") + (255,)), rock)
    mouth = cv.mask()
    ImageDraw.Draw(mouth).polygon(cv.poly(MOUTH), fill=255)
    paint(img, Image.new("RGBA", (size, size), hex_rgb("#ffa928") + (255,)), mouth)
    d = ImageDraw.Draw(img)
    for e in EYES:
        x, y = cv.pt(e)
        rx, ry = EYE_R[0] * cv.k * 1.25, EYE_R[1] * cv.k * 1.15
        d.ellipse((x - rx, y - ry, x + rx, y + ry), fill=hex_rgb("#141935") + (255,))
    return img


def save_png(img: Image.Image, path: Path, px: int) -> None:
    img.resize((px, px), Image.LANCZOS).save(path, optimize=True)
    print(f"  {path.relative_to(ROOT)} ({px}x{px})")


def main() -> None:
    TAURI_ICONS.mkdir(parents=True, exist_ok=True)
    EXT_ICONS.mkdir(parents=True, exist_ok=True)
    print("Uygulama ikonu çiziliyor...")
    app = app_icon()
    for name, px in [
        ("icon.png", 512),
        ("32x32.png", 32),
        ("64x64.png", 64),
        ("128x128.png", 128),
        ("128x128@2x.png", 256),
        ("Square30x30Logo.png", 30),
        ("Square44x44Logo.png", 44),
        ("Square71x71Logo.png", 71),
        ("Square89x89Logo.png", 89),
        ("Square107x107Logo.png", 107),
        ("Square142x142Logo.png", 142),
        ("Square150x150Logo.png", 150),
        ("Square284x284Logo.png", 284),
        ("Square310x310Logo.png", 310),
        ("StoreLogo.png", 50),
    ]:
        save_png(app, TAURI_ICONS / name, px)
    ico_sizes = [16, 24, 32, 48, 64, 256]
    app.resize((256, 256), Image.LANCZOS).save(
        TAURI_ICONS / "icon.ico", sizes=[(s, s) for s in ico_sizes]
    )
    print(f"  src-tauri/icons/icon.ico ({', '.join(map(str, ico_sizes))})")

    print("Tepsi ikonu çiziliyor...")
    save_png(tray_icon(), TAURI_ICONS / "tray.png", 64)

    print("Uzantı ikonları...")
    for px in (16, 32, 48, 128):
        save_png(app, EXT_ICONS / f"icon-{px}.png", px)


if __name__ == "__main__":
    main()
