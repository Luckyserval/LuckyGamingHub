"""Resume las tabletas que describe OpenTabletDriver (LGPL-3.0) en `tabletas.json`.

Uso: python hacer-tabletas.py <carpeta del código de OpenTabletDriver>
"""
import base64, json, re, sys
from pathlib import Path

base = Path(sys.argv[1]) / "OpenTabletDriver.Configurations" / "Configurations"
MARCAS = {"XenceLabs": "Xencelabs", "KENTING": "Kenting"}


def patrones(e):
    """Expresión regular → textos simples: # es una cifra, ^ y $ son los bordes, ! al principio niega."""
    if m := re.fullmatch(r"\^\(\?!(.*)\)", e):
        return ["!^" + p for p in patrones(m[1])]
    e = re.sub(r"\\x00\*?", "", e)
    e = re.sub(r"\\d\{(\d+)\}", lambda m: "#" * int(m[1]), e).replace("\\d", "#")
    if m := re.search(r"\((?:\?:)?([^()]*)\)", e):
        return [p for o in m[1].split("|") for p in patrones(e[: m.start()] + o + e[m.end():])]
    e = e.replace("\\.", ".")
    assert not re.search(r"[\\()\[\]|?*+{}]", e), e
    return [e]


def aparato(d, attr):
    f = d["ReportParser"].rsplit(".", 1)[1].removesuffix("ReportParser")
    r = {"v": d["VendorID"], "p": d["ProductID"], "l": d.get("InputReportLength") or 0, "s": d.get("OutputReportLength") or 0}
    if f.startswith("WacomDriver") or f == "SkipByteTablet":
        f, r["salta"] = f.removeprefix("WacomDriver").removeprefix("SkipByte"), True
    r["f"] = f
    if c := d.get("DeviceStrings"):
        r["c"] = [[int(k), patrones(v)] for k, v in c.items()]
    if a := d.get("InitializationStrings"):
        r["a"] = a
    for k, n in (("FeatureInitReport", "g"), ("OutputInitReport", "o")):
        if l := [list(base64.b64decode(x)) for x in d.get(k) or [] if x]:
            r[n] = l
    if (i := (d.get("Attributes") or {}).get("Interface", attr.get("Interface"))) is not None:
        r["i"] = int(i)
    assert "WinUsage" not in attr and "WinUsage" not in (d.get("Attributes") or {})
    return r


lista = []
for f in sorted(base.rglob("*.json")):
    j = json.loads(f.read_text(encoding="utf-8-sig"))
    s, attr = j["Specifications"], j.get("Attributes") or {}
    d = s["Digitizer"]
    t = {"n": j["Name"], "m": MARCAS.get(f.parent.name, f.parent.name), "w": d["Width"], "h": d["Height"], "x": d["MaxX"], "y": d["MaxY"],
         "p": s["Pen"]["MaxPressure"], "b": s["Pen"].get("ButtonCount") or 0, "t": (s.get("AuxiliaryButtons") or {}).get("ButtonCount") or 0}
    if r := s.get("Wheels"):
        t["r"] = [w.get("AbsoluteWheelMax") or 0 for w in r]
    if e := attr.get("FeatureInitDelayMs"):
        t["e"] = int(e)
    t["i"] = [aparato(x, attr) for x in j["DigitizerIdentifiers"]]
    if k := j.get("AuxiliaryDeviceIdentifiers") or j.get("AuxilaryDeviceIdentifiers"):
        t["k"] = [aparato(x, attr) for x in k]
    lista.append(t)
# Las que se distinguen por su texto van antes que las que solo miran el número.
lista.sort(key=lambda t: not all("c" in i for i in t["i"]))
sale = Path(__file__).with_name("tabletas.json")
sale.write_text("[\n" + ",\n".join(json.dumps(t, ensure_ascii=False, separators=(",", ":")) for t in lista) + "\n]\n", encoding="utf-8", newline="\n")
print(len(lista), sale.stat().st_size, sorted({i["f"] for t in lista for i in t["i"] + t.get("k", [])}))
