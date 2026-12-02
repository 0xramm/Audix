"""Builds the Audix "Lens" logo set: SVG sources (wordmark outlined from Onest 680) + PNG exports."""
import os, subprocess
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

FONT = r"D:\Audix\node_modules\@fontsource-variable\onest\files\onest-latin-wght-normal.woff2"
OUT = r"D:\Audix\branding\logo"
SVG, PNG = os.path.join(OUT, "svg"), os.path.join(OUT, "png")
os.makedirs(SVG, exist_ok=True); os.makedirs(PNG, exist_ok=True)

GRAPE, DEEP, INK, LILAC, WHITE = "#7a3fe0", "#2a1650", "#1a1230", "#cdb6fb", "#ffffff"
GRAD = '<linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#9a68f3"/><stop offset="1" stop-color="#5a28b8"/></linearGradient>'

# ---- the mark, in a 64-unit box: two rings (the two PCs), the shared lens filled (the call) ----
def mark(ring, lens, sw=4.0, r=15.0, d=8.0):
    """d = half the distance between centres. Lens corners at x=32, y=32 +- h."""
    h = (r * r - d * d) ** 0.5
    return (f'<path d="M32 {32-h:.2f} A{r} {r} 0 0 1 32 {32+h:.2f} A{r} {r} 0 0 1 32 {32-h:.2f} Z" fill="{lens}"/>'
            f'<circle cx="{32-d}" cy="32" r="{r}" fill="none" stroke="{ring}" stroke-width="{sw}"/>'
            f'<circle cx="{32+d}" cy="32" r="{r}" fill="none" stroke="{ring}" stroke-width="{sw}"/>')

def svg(w, h, body, defs=""):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">' + (f"<defs>{defs}</defs>" if defs else "") + body + "</svg>\n"

def icon(small=False):
    # 112-unit tile like the app's panels; heavier strokes for 16-32 px so the rings survive downscaling.
    m = mark(WHITE, LILAC, sw=6.0, r=14.5, d=7.5) if small else mark(WHITE, LILAC)
    scale = 96 / 64 if small else 88 / 64
    off = (112 - 64 * scale) / 2
    return svg(112, 112,
        '<rect width="112" height="112" rx="28" fill="url(#g)"/>'
        '<rect x=".75" y=".75" width="110.5" height="110.5" rx="27.25" fill="none" stroke="#ffffff" stroke-opacity=".28" stroke-width="1.5"/>'
        f'<g transform="translate({off:.2f} {off:.2f}) scale({scale:.4f})">{m}</g>', GRAD)

# ---- wordmark: "Audix" outlined from Onest at weight 680, tracking -0.035em ----
font = instantiateVariableFont(TTFont(FONT), {"wght": 680})
upm = font["head"].unitsPerEm
cmap, gs, hmtx = font.getBestCmap(), font.getGlyphSet(), font["hmtx"]

def wordmark(size, x0, baseline, fill):
    k = size / upm
    track = -0.035 * upm
    x, paths = 0.0, []
    for ch in "Audix":
        name = cmap[ord(ch)]
        pen = SVGPathPen(gs)
        gs[name].draw(TransformPen(pen, (k, 0, 0, -k, x0 + x * k, baseline)))
        paths.append(pen.getCommands())
        x += hmtx[name][0] + track
    return f'<path d="{" ".join(paths)}" fill="{fill}"/>', x0 + (x - track) * k

def lockup(ring, lens, text):
    w_body, end = wordmark(42, 76, 46.5, text)
    width = round(end + 6)
    return svg(width, 64, f"<g>{mark(ring, lens)}</g>{w_body}"), width

files = {
    "audix-mark.svg": svg(64, 64, mark(GRAPE, DEEP)),
    "audix-mark-white.svg": svg(64, 64, mark(WHITE, LILAC)),
    "audix-mark-ink.svg": svg(64, 64, mark(INK, INK)),
    "audix-icon.svg": icon(),
    "audix-icon-small.svg": icon(small=True),
}
for name, (ring, lens, text) in {
    "audix-lockup.svg": (GRAPE, DEEP, INK),
    "audix-lockup-white.svg": (WHITE, LILAC, WHITE),
    "audix-lockup-ink.svg": (INK, INK, INK),
}.items():
    files[name], lw = lockup(ring, lens, text)
for name, body in files.items():
    open(os.path.join(SVG, name), "w", encoding="utf-8").write(body)

# ---- PNG exports (librsvg via ImageMagick, transparent) ----
def png(src, out, w, h=None):
    h = h or w
    subprocess.run(["magick", "-background", "none", "-density", "1200", os.path.join(SVG, src),
                    "-resize", f"{w}x{h}", os.path.join(PNG, out)], check=True)

for s in (16, 20, 24, 32):
    png("audix-icon-small.svg", f"audix-icon-{s}.png", s)
for s in (48, 64, 128, 256, 512, 1024):
    png("audix-icon.svg", f"audix-icon-{s}.png", s)
for n in ("audix-mark", "audix-mark-white", "audix-mark-ink"):
    png(n + ".svg", n + "-512.png", 512)
for n in ("audix-lockup", "audix-lockup-white", "audix-lockup-ink"):
    png(n + ".svg", n + "@4x.png", lw * 4, 256)

# Windows .ico: small sizes from the heavy-stroke drawing, larger from the regular one.
subprocess.run(["magick"] + [os.path.join(PNG, f"audix-icon-{s}.png") for s in (16, 20, 24, 32, 48, 64, 128, 256)]
               + [os.path.join(OUT, "audix.ico")], check=True)
print("lockup width", lw, "files", len(os.listdir(SVG)), len(os.listdir(PNG)))
