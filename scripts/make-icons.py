#!/usr/bin/env python3
"""
Cova "kenardan bakan yaratık" logosunu çizer ve tüm ikon dosyalarını yeniden üretir.

Çizim `src/components/ui/CovaLogo.tsx` ile aynı geometriyi kullanır (64 birimlik
tuval): görev çubuğu çizgisinde koyu organik bir kemer, üst kenarına tutunan iki
minik pati ve karanlıktan bakan iki parlak, çekik göz.
Her boyut 16 kat büyük çizilip küçültülür; böylece 16 px'te bile kenarlar temiz
kalır.

Kullanım (depo kökünden):  python3 scripts/make-icons.py   (Windows: py scripts/make-icons.py)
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


def quad(p0: Point, c: Point, p1: Point, n: int = 32) -> list[Point]:
    out = []
    for i in range(n + 1):
        t = i / n
        u = 1 - t
        out.append((u * u * p0[0] + 2 * u * t * c[0] + t * t * p1[0], u * u * p0[1] + 2 * u * t * c[1] + t * t * p1[1]))
    return out


def quad_shape(a: Point, c_top: Point, b: Point, c_bottom: Point) -> list[Point]:
    """SVG'deki `M a Q c_top b Q c_bottom a Z` (göz) biçimi."""
    return quad(a, c_top, b) + quad(b, c_bottom, a)[1:]


def dome(left: float, right: float, top: float, base: float, shoulder: float) -> list[Point]:
    """Kemerli tepe, düz taban: CovaLogo.tsx'teki iki kübik eğri."""
    mid = (left + right) / 2
    pts = bezier((left, base), (left, shoulder), (mid - (right - left) * 0.27, top), (mid, top))
    pts += bezier((mid, top), (mid + (right - left) * 0.27, top), (right, shoulder), (right, base))[1:]
    return pts


# Logonun 64 birimlik geometrisi (CovaLogo.tsx ile aynı: LOGO_ARCH, LOGO_EYES, LOGO_PAWS).
ARCH = dome(6, 58, 12, 56, 26)
EYES = [
    quad_shape((20.5, 36.5), (24.5, 32.5), (29.0, 39.5), (25.5, 43.0)),
    quad_shape((43.5, 36.5), (39.5, 32.5), (35.0, 39.5), (38.5, 43.0)),
]
PUPILS = [(25.2, 38.2), (38.8, 38.2)]
PUPIL_R = (0.95, 2.3)
PAWS = [((19.0, 17.2), -35.0), ((45.0, 17.2), 35.0)]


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


def rotated(points: list[Point], center: Point, degrees: float) -> list[Point]:
    a = math.radians(degrees)
    ca, sa = math.cos(a), math.sin(a)
    cx, cy = center
    return [(cx + (x - cx) * ca - (y - cy) * sa, cy + (x - cx) * sa + (y - cy) * ca) for x, y in points]


def ellipse_pts(c: Point, rx: float, ry: float, n: int = 48) -> list[Point]:
    return [(c[0] + rx * math.cos(2 * math.pi * i / n), c[1] + ry * math.sin(2 * math.pi * i / n)) for i in range(n)]


def draw_creature(
    img: Image.Image,
    cv: Canvas,
    *,
    body_top: str,
    body_bottom: str,
    rim: tuple[int, int, int, int],
    rim_width: float,
    eye: str,
    paw: str,
    toe: tuple[int, int, int, int],
    glow: bool,
    line: tuple[int, int, int, int] | None,
) -> None:
    size = cv.size
    d = ImageDraw.Draw(img)
    # Görev çubuğu çizgisi.
    if line is not None:
        x0, y0 = cv.pt((2, 55))
        x1, y1 = cv.pt((62, 58))
        d.rounded_rectangle((x0, y0, x1, y1), radius=1.5 * cv.k, fill=line)

    # Kenar (dış çizgi) önce, gövde üstüne: gövdeyi kalınlaştırılmış maskeyle çevreler.
    body = cv.mask()
    ImageDraw.Draw(body).polygon(cv.poly(ARCH), fill=255)
    if rim_width > 0:
        grow = 2 * (round(rim_width * cv.k) // 2) + 1
        ring = body.filter(ImageFilter.MaxFilter(grow))
        paint(img, Image.new("RGBA", (size, size), rim), ring)
    paint(img, vertical_gradient(size, body_top, body_bottom), body)

    # Gözlerin arkasındaki sıcak ışık (gövdenin içinde kalır).
    if glow:
        halo = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        cx, cy = cv.pt((32, 38.5))
        ImageDraw.Draw(halo).ellipse(
            (cx - 15 * cv.k, cy - 8 * cv.k, cx + 15 * cv.k, cy + 8 * cv.k),
            fill=hex_rgb("#ffb547") + (110,),
        )
        halo = halo.filter(ImageFilter.GaussianBlur(4 * cv.k))
        halo.putalpha(ImageChops.multiply(halo.getchannel("A"), body))
        img.alpha_composite(halo)

    # Gözler ve dikey göz bebekleri.
    for shape, pupil in zip(EYES, PUPILS):
        d.polygon(cv.poly(shape), fill=hex_rgb(eye) + (255,))
        d.polygon(cv.poly(ellipse_pts(pupil, *PUPIL_R)), fill=hex_rgb("#120c06") + (255,))

    # Kemerin kenarına tutunan patiler.
    for center, angle in PAWS:
        d.polygon(cv.poly(rotated(ellipse_pts(center, 5, 3.3), center, angle)), fill=hex_rgb(paw) + (255,))
        for dx in (-2.4, 0.0, 2.4):
            toe_c = rotated([(center[0] + dx, center[1] - (2.3 if dx == 0 else 1.6))], center, angle)[0]
            d.polygon(cv.poly(ellipse_pts(toe_c, 0.85, 0.85, 16)), fill=toe)


def app_icon() -> Image.Image:
    """Uygulama ikonu: yumuşak köşeli gece karosu üzerinde kenardan bakan yaratık."""
    size = 64 * SS
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    tile = Image.new("L", (size, size), 0)
    pad = 2 * SS
    ImageDraw.Draw(tile).rounded_rectangle((pad, pad, size - pad, size - pad), radius=14 * SS, fill=255)
    paint(img, vertical_gradient(size, "#39407a", "#12142a"), tile)
    sheen = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    ImageDraw.Draw(sheen).ellipse((-8 * SS, -26 * SS, 72 * SS, 22 * SS), fill=(255, 255, 255, 30))
    sheen = sheen.filter(ImageFilter.GaussianBlur(6 * SS))
    sheen.putalpha(ImageChops.multiply(sheen.getchannel("A"), tile))
    img.alpha_composite(sheen)
    cv = Canvas(scale=0.86, dx=32 - 32 * 0.86, dy=56.5 - 58 * 0.86)
    art = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw_creature(
        art,
        cv,
        body_top="#1c1d28",
        body_bottom="#030305",
        rim=(255, 255, 255, 46),
        rim_width=1.2,
        eye="#ffe7b0",
        paw="#2a2b38",
        toe=(200, 203, 230, 180),
        glow=True,
        line=(154, 160, 200, 150),
    )
    art.putalpha(ImageChops.multiply(art.getchannel("A"), tile))
    img.alpha_composite(art)
    return img


def tray_icon() -> Image.Image:
    """Tepsi ikonu: koyu gövde, açık kontur ve parlak gözler; açık ve koyu görev
    çubuğunda okunur."""
    size = 64 * SS
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    cv = Canvas(scale=1.06, dx=32 - 32 * 1.06, dy=61 - 56 * 1.06)
    draw_creature(
        img,
        cv,
        body_top="#15151d",
        body_bottom="#050507",
        rim=hex_rgb("#f2efe6") + (255,),
        rim_width=3.2,
        eye="#ffb547",
        paw="#f2efe6",
        toe=hex_rgb("#15151d") + (255,),
        glow=False,
        line=None,
    )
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
