"""Dibuja la hoja de trébol de la entrada. La punta del tallo queda abajo, al medio."""
from pathlib import Path
from PIL import Image, ImageDraw

U, S = 8, 4  # píxeles por unidad y sobremuestreo
K = U * S


def curva(a, b, c, d, n=60):
    for i in range(n + 1):
        t, s = i / n, 1 - i / n
        yield tuple(s**3 * a[j] + 3 * s * s * t * b[j] + 3 * s * t * t * c[j] + t**3 * d[j] for j in (0, 1))


tramos = [((0, -3), (-13, -14), (-27, -24), (-21, -37)), ((-21, -37), (-16, -47), (-4, -44), (0, -35)),
          ((0, -35), (4, -44), (16, -47), (21, -37)), ((21, -37), (27, -24), (13, -14), (0, -3))]
borde = [((x + 25) * K, (y + 47) * K) for t in tramos for x, y in curva(*t)]
im = Image.new("RGBA", (50 * K, 47 * K), (0x2F, 0x6B, 0x1E, 0))
d = ImageDraw.Draw(im)


def trazo(puntos, ancho, color):
    r = ancho * K / 2
    d.line(puntos, color, round(2 * r))
    for x, y in puntos:
        d.ellipse((x - r, y - r, x + r, y + r), color)


d.polygon(borde, (0x8F, 0xD6, 0x36))
trazo(borde, 1.6, (0x2F, 0x6B, 0x1E))
trazo([(25 * K, 39 * K), (25 * K, 20 * K)], 1.8, (0xC9, 0xF5, 0x8A))
im.resize((50 * U, 47 * U), Image.LANCZOS).save(Path(__file__).parent / "lucky" / "hoja.png", optimize=True)
