"""On Windows: paints every situation in the web version (in Edge) and natively, and says how far apart they are."""
import os, pathlib, subprocess, sys
from PIL import Image, ImageChops, ImageStat
ui, exe = sys.argv[1:3]
p = pathlib.Path(ui, "settings.html"); p.write_text(p.read_text("utf-8").replace(" A choice in the game's box comes first.", ""), "utf-8")
looks = "app/test/looks.json"

def compare(a, b, out=None):
    rows = []
    for f in sorted(pathlib.Path(a).glob("*.png")):
        x, y = Image.open(f).convert("RGB"), Image.open(pathlib.Path(b, f.name)).convert("RGB")
        if x.size != y.size: rows.append((f.stem, 99, 99, 0, x.size)); continue
        d = ImageChops.difference(x, y).convert("L"); far = d.point(lambda v: 255 if v > 48 else 0)
        light = ImageStat.Stat(y.convert("L")).mean[0] - ImageStat.Stat(x.convert("L")).mean[0]
        rows.append((f.stem, ImageStat.Stat(d).mean[0], 100 * far.histogram()[255] / (x.width * x.height), light, far.getbbox()))
        if out:
            os.makedirs(out, exist_ok=True); s = Image.new("RGB", (x.width * 3, x.height)); s.paste(x, (0, 0)); s.paste(y, (x.width, 0)); s.paste(d.point(lambda v: min(255, v * 3)), (2 * x.width, 0)); s.save("%s/%s.png" % (out, f.stem))
    return rows


def shifts(a, b, name):
    """Where a strip of the picture would fit better a pixel higher, lower or to the side."""
    x, y = Image.open("%s/%s.png" % (a, name)).convert("L"), Image.open("%s/%s.png" % (b, name)).convert("L")
    found = []
    for top in range(0, x.height - 20, 20):
        for left in range(20, x.width - 60, 60):
            part = (left, top, left + 60, top + 20); p = x.crop(part)
            score = {}
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    score[dx, dy] = ImageStat.Stat(ImageChops.difference(p, y.crop((left + dx, top + dy, left + dx + 60, top + dy + 20)))).mean[0]
            best = min(score, key=score.get)
            if best != (0, 0) and score[best] < 0.6 * score[0, 0] and score[0, 0] > 1.5: found.append((left, top, best, round(score[0, 0], 1), round(score[best], 1)))
    print("   shifted in", name, found)

for scale in ("1", "1.5", "2"):
    web, own = "looks/web" + scale, "looks/own" + scale; os.makedirs(own, exist_ok=True)
    subprocess.run([sys.executable, "app/test/ref.py", ui, looks, web, scale, "msedge"], check=True)
    said = subprocess.run([exe, looks, own, scale], env=dict(os.environ, LCD="1"), capture_output=True, text=True); assert said.returncode == 0, said.stderr
    print("scale", scale, said.stdout.strip()); [print("   %-18s mean %.2f far %.2f%% %+.2f %s" % r) for r in compare(web, own, "looks/side" + scale)]
    if scale == "1":
        for name in ("p-hover close", "p-verdicts", "p-in use", "p-quest", "p-menu again", "p-typed", "s-usual", "s-problems", "s-signed out", "s-small"): shifts(web, own, name)
        for side in (web, own):
            x = Image.open(side + "/p-letters.png").convert("RGB"); print("   yellow of the smileys in", side, sum(p[0] > 200 and p[1] > 140 and p[2] < 110 for p in x.getdata()))
