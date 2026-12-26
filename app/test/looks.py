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

for scale in ("1", "1.5", "2"):
    web = "looks/web" + scale
    subprocess.run([sys.executable, "app/test/ref.py", ui, looks, web, scale, "msedge"], check=True)
    for ink in (["1,0", "1.2,0.2", "1.4,0", "1.4,0.5", "1.8,0.5", "2.2,0", "2.2,0.5"] if scale != "2" else ["1.4,0.5"]):
        own = "looks/own%s-%s" % (scale, ink); os.makedirs(own, exist_ok=True)
        said = subprocess.run([exe, looks, own, scale], env=dict(os.environ, INK=ink), capture_output=True, text=True); assert said.returncode == 0, said.stderr
        rows = compare(web, own, "looks/side%s" % scale if ink == "1.4,0.5" else None)
        for kind in "ps":
            k = [r for r in rows if r[0].startswith(kind)]
            print("scale %s ink %-8s %s  mean %.3f  far %.2f%%  lighter by %+.3f" % (scale, ink, kind, sum(r[1] for r in k) / len(k), sum(r[2] for r in k) / len(k), sum(r[3] for r in k) / len(k)))
        if ink == "1.4,0.5":
            print(said.stdout.strip()); [print("   %-18s mean %.2f far %.2f%% %+.2f %s" % r) for r in rows]
