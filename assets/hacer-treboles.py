"""Dibuja el tema de tréboles y monedas de oro: menú, cámara apagada, conexión y paisaje."""
import importlib.util, math, os, random, sys
from concurrent.futures import ThreadPoolExecutor

e = importlib.util.spec_from_file_location("fondos", os.path.join(os.path.dirname(os.path.abspath(__file__)), "hacer-fondos.py"))
f = importlib.util.module_from_spec(e)
e.loader.exec_module(f)
a = f.a
g, trebol = a.g, a.trebol
VERDES = [("#6fb83a", "#a4e062", "#3f7f22"), ("#58a336", "#8fd058", "#33701f"), ("#83c94a", "#b9ec7c", "#4c8f2a")]


def hoja(x, y, s, giro=0, hojas=4, v=0, tallo=True):
    c, l, o = VERDES[v % 3]
    return trebol(x, y, s, c=c, luz=l, osc=o, giro=giro, hojas=hojas, tallo=tallo)


def moneda(x, y, s, giro=0, plana=1.0):
    """Moneda de frente, o de canto si `plana` es menor que 1."""
    canto = "" if plana > 0.98 else f'<ellipse cy="{7 * (1 - plana) + 3:.1f}" rx="30" ry="{30 * plana:.1f}" fill="#8a5a10"/><rect x="-30" y="0" width="60" height="{7 * (1 - plana) + 3:.1f}" fill="#a8721a"/>'
    cara = (
        '<circle r="30" fill="#d99a22"/><circle r="29" fill="#f3bf3c"/><circle r="23.500" fill="#d8961f"/><circle r="22" fill="#f8d058"/>'
        + trebol(0, 1, 0.56, c="#d08f1c", luz="#e9b23a", osc="#a86f12", tallo=False)
        + '<path fill="none" stroke="#fff3bf" stroke-width="3.400" stroke-linecap="round" opacity=".9" d="M-25.500 -7A26.500 26.500 0 0 1 -9 -25"/><path fill="none" stroke="#a8721a" stroke-width="2.400" stroke-linecap="round" opacity=".6" d="M25.500 8A26.500 26.500 0 0 1 10 24.500"/>'
    )
    return g(x, y, s, canto + f'<g transform="scale(1 {plana})">{cara}</g>', giro)


def brillo(x, y, s, c="#fff6cf"):
    return f.destello(x, y, s, c)


def monton(x, y, s, sem, filas=5):
    """Montaña de monedas acostadas."""
    r, o = random.Random(sem), ""
    for k in range(filas, 0, -1):
        n = k * 2 - 1
        for i in range(n):
            o += moneda((i - (n - 1) / 2) * 34 + r.uniform(-6, 6), -(filas - k) * 15 + r.uniform(-3, 3), 0.72, 0, 0.42)
    return g(x, y, s, o)


def olla(x, y, s, sem=1):
    r = random.Random(sem)
    oro = "".join(moneda(px, py, 0.62, r.uniform(-18, 18), pl) for px, py, pl in ((-46, -104, 0.6), (44, -106, 0.6), (-24, -118, 0.8), (22, -120, 0.75), (0, -130, 0.95), (-54, -94, 0.45), (54, -94, 0.45), (-14, -102, 0.6), (16, -100, 0.55), (0, -92, 0.5)))
    cuerpo = '<path fill="#1d2a25" d="M-66 -86C-92 -66 -94 -22 -62 -2C-40 8 40 8 62 -2C94 -22 92 -66 66 -86Z"/><path fill="#2f4239" d="M-60 -82C-82 -62 -82 -24 -56 -8C-50 -30 -52 -62 -40 -82Z"/><path fill="#0f1814" d="M40 -84C70 -60 70 -20 44 2C54 2 60 0 62 -2C94 -22 92 -66 66 -86Z"/>'
    borde = '<rect x="-76" y="-98" width="152" height="18" rx="9" fill="#2b3c34"/><rect x="-70" y="-95" width="96" height="5" rx="2.500" fill="#4d6759"/><path fill="#1d2a25" d="M-52 0L-58 14H-42L-38 4ZM52 0L58 14H42L38 4Z"/>'
    return g(x, y, s, oro + cuerpo + borde + hoja(0, -34, 1.15, 0, 4, 0, False))


def campo(y0, y1, n, s0, s1, sem, w=1280):
    """Tréboles por el pasto: los de más adelante, más grandes."""
    r = random.Random(sem)
    l = sorted((r.uniform(y0, y1), r.uniform(-10, w + 10)) for _ in range(n))
    return "".join(hoja(x, y, s0 + (s1 - s0) * (y - y0) / (y1 - y0), r.uniform(-22, 22), r.choice([3, 3, 4]), r.randrange(3)) for y, x in l)


def arco(x, y, r, ancho, o):
    return "".join(f'<path fill="none" stroke="{c}" stroke-width="{ancho + 1}" opacity="{o}" d="M{x - r + ancho * i} {y}A{r - ancho * i} {r - ancho * i} 0 0 1 {x + r - ancho * i} {y}"/>' for i, c in enumerate(("#e8615a", "#f2934a", "#f7d558", "#7cc95a", "#58a8e0", "#9a7ad8")))


def lluvia(l):
    return "".join(moneda(x, y, s, r, p) + brillo(x + 34 * s, y - 30 * s, 0.9 * s) for x, y, s, r, p in l)


def valle():
    return (
        f.cielo([(0, "#1d5a4c"), (0.4, "#58a878"), (0.72, "#f4e08a")])
        + a.sol(930, 360, 90, "#fff3bd")
        + arco(560, 600, 430, 15, 0.55)
        + f.nube(240, 170, 1.1, "#e9fbe6", 0.55)
        + f.nube(1120, 190, 0.9, "#e9fbe6", 0.5)
        + f.suelo([("#7fbf62", "M0 520Q220 430 470 505T920 470T1280 505V720H0Z")])
        + f.suelo([("#5fa84e", "M0 580Q300 500 640 570T1280 540V720H0Z")])
        + campo(560, 640, 46, 0.35, 0.6, 3)
        + monton(990, 600, 0.9, 4)
        + olla(1000, 640, 1.05)
        + monton(1120, 652, 0.7, 8, 4)
        + f.suelo([("#3f8a42", "M0 660Q340 600 700 652T1280 630V720H0Z")])
        + campo(650, 760, 60, 0.75, 1.5, 6)
        + hoja(70, 640, 3.6, -14, 4, 1)
        + hoja(214, 720, 2.6, 10, 3, 2)
        + hoja(1236, 700, 3.0, 12, 4, 0)
        + lluvia([(330, 250, 1.0, -16, 1), (470, 120, 0.7, 20, 0.7), (690, 210, 0.85, 8, 0.85), (820, 90, 0.6, -24, 0.6), (1060, 300, 0.7, 14, 1), (120, 380, 0.75, 22, 0.8), (560, 360, 0.6, -10, 0.65), (1210, 420, 0.8, -18, 0.9)])
        + "".join(moneda(x, y, s, r, 0.5) for x, y, s, r in ((400, 716, 0.8, -6), (452, 728, 0.8, 4), (640, 748, 0.9, -3), (860, 736, 0.85, 5)))
    )


def noche():
    return (
        a.degradado([(0, "#0f2f33"), (0.5, "#2c6a55"), (0.85, "#a9bd62")])
        + a.estrellas(90, 1280, 330, 7)
        + a.sol(640, 250, 96, "#fdf0b4")
        + a.dunas([("#3a7a4a", "M0 500Q240 410 520 480T980 450T1280 480V720H0Z"), ("#2d6a3e", "M0 560Q320 500 640 548T1280 530V720H0Z")])
        + campo(540, 600, 40, 0.35, 0.6, 9)
        + monton(440, 604, 1.0, 5)
        + monton(850, 606, 1.0, 6)
        + olla(640, 622, 1.9, 2)
        + hoja(330, 540, 3.1, -10, 4, 0)
        + hoja(960, 540, 3.1, 12, 4, 2)
        + a.dunas([("#1f5230", "M0 624Q340 592 700 620T1280 606V720H0Z")])
        + campo(625, 700, 44, 0.7, 1.2, 11)
        + lluvia([(250, 220, 0.9, -14, 1), (420, 130, 0.65, 18, 0.7), (880, 140, 0.7, -20, 0.8), (1040, 240, 0.95, 12, 1), (140, 380, 0.6, 24, 0.65), (1160, 400, 0.65, -12, 0.75)])
    )


def menu():
    return (
        '<circle cx="86" cy="104" r="78" fill="#2f7a3c"/><circle cx="86" cy="104" r="62" fill="#4fa04a"/>'
        + hoja(36, 84, 1.15, -18, 4, 2)
        + hoja(136, 84, 1.15, 18, 4, 1)
        + olla(86, 176, 0.86)
        + "".join(moneda(x, y, 0.42, r, p) for x, y, r, p in ((26, 178, 0, 0.5), (48, 184, 0, 0.45), (128, 184, 0, 0.45), (148, 178, 0, 0.5)))
        + moneda(48, 44, 0.42, -14)
        + moneda(124, 38, 0.36, 16, 0.8)
        + brillo(66, 30, 0.6)
        + brillo(138, 58, 0.5)
        + a.treboles([(10, 172, 0.42, -12, 3), (162, 172, 0.42, 10, 3)])
    )


def pareja():
    return (
        '<circle cx="250" cy="124" r="112" fill="#2f7a3c"/><circle cx="250" cy="124" r="88" fill="#4fa04a"/>'
        + monton(120, 232, 0.86, 3, 4)
        + monton(382, 232, 0.86, 7, 4)
        + hoja(250, 142, 3.3, 0, 4, 0)
        + a.audifonos(134, "#c98f1e", 118, 88).replace("translate(0 ", "translate(250 ")
        + moneda(150, 70, 0.62, -14)
        + moneda(356, 62, 0.54, 18, 0.8)
        + brillo(178, 44, 0.8)
        + brillo(386, 92, 0.7)
        + a.treboles([(44, 218, 0.6, -10, 4), (76, 228, 0.44, 12, 3), (430, 228, 0.44, -12, 3), (460, 216, 0.6, 12, 4)])
        + '<path d="M20 243H480" stroke="#3f8a42" stroke-width="5" stroke-linecap="round"/>'
    )


if __name__ == "__main__":
    # Los colores del tema salen de src/tema.rs: tiene que existir antes de oscurecer el paisaje.
    f.fondo("treboles", valle())
    a.render("treboles", "menu", 172, 190, menu(), 3)
    a.render("treboles", "pareja", 500, 246, pareja())
    a.render("treboles", "noche", 1280, 720, noche(), 1.5)
