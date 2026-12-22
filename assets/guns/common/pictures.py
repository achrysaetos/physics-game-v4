"""Pictures of a gun in the game's own renderer, posed by the mechanism.

pictures.py <gun> <out dir> [view ...]        the views named in the gun's views.py, or all of them
pictures.py <gun> <out.png> strip [name]      a run of moments side by side, by the gun's views.py
Starts `web/tools/shot.mjs --serve` when nothing answers on its port, and leaves it running
(curl localhost:5990/stop). The first picture after a new export or a code change needs a fresh page, so every run asks for one."""
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

from PIL import Image

import views

ROOT = Path(__file__).resolve().parents[3]
HOST = "http://localhost:5990"
# File of poses, what `examples/poses` calls the scene, and the ms between two frames.
SCENES = {"cycle": ("cycle", "1"), "last": ("last", "1"), "limp": ("limp", "1"), "load": ("load", "1"), "short": ("short", "1"), "fine": ("cycle", "0.1667")}


def serve():
    try:
        urllib.request.urlopen(HOST + "/shot?out=/tmp/render/hello.png&q=view=none&w=8&h=8", timeout=1)
    except urllib.error.URLError:
        subprocess.Popen(["node", "tools/shot.mjs", "--serve"], cwd=ROOT / "web", stdout=subprocess.DEVNULL, start_new_session=True)
        time.sleep(4)
    except TimeoutError:
        pass


def poses(gun, scenes):
    mech, out = ROOT / "sim/crates/gunmech", Path("/tmp/render/guns") / gun
    out.mkdir(parents=True, exist_ok=True)
    subprocess.run(["cargo", "build", "--release", "--quiet", "--example", "poses"], cwd=mech, check=True)
    for s in scenes:
        scene, every = SCENES[s]
        subprocess.run(["./target/release/examples/poses", gun, scene, out / f"{s}.json", every], cwd=mech, check=True)


def shoot(out, gun, scene, frame, turn, view, size, samples, fresh):
    q = {"out": Path(out).resolve(), "q": f"gun={gun}:{scene}:{frame}:{turn}&samples={samples}&view=gun/{view}", "w": size[0], "h": size[1]}
    if fresh:
        q["fresh"] = 1
    said = urllib.request.urlopen(f"{HOST}/shot?{urllib.parse.urlencode(q)}", timeout=600).read().decode()
    if "FAILED" in said or "[error]" in said:
        sys.exit(said)


def sheet(files, columns, out):
    ims = [Image.open(f).convert("RGB") for f in files]
    w, h = ims[0].size
    big = Image.new("RGB", (w * columns, h * -(-len(ims) // columns)))
    for k, im in enumerate(ims):
        big.paste(im, (k % columns * w, k // columns * h))
    big.save(out)


def main():
    gun, out, *names = sys.argv[1:]
    out = Path(out)
    serve()
    if names[:1] == ["strip"]:
        for name in names[1:] or views.STRIPS:
            scene, first, last, turn, view, size = views.STRIPS[name]
            poses(gun, [scene])
            tmp = out.parent / f"{out.stem}_{name}"
            tmp.mkdir(parents=True, exist_ok=True)
            files = [tmp / f"{i:04}.png" for i in range(first, last + 1)]
            for i, f in enumerate(files):
                shoot(f, gun, scene, first + i, turn, view, size, 4, i == 0)
            sheet(files, 10, out.with_name(f"{out.stem}_{name}.png"))
        return
    chosen = {k: v for k, v in views.VIEWS.items() if not names or k in names}
    poses(gun, sorted({v[0] for v in chosen.values()}))
    out.mkdir(parents=True, exist_ok=True)
    for i, (name, (scene, frame, turn, view, size)) in enumerate(chosen.items()):
        shoot(out / f"{name}.png", gun, scene, frame, turn, view, size, 4, i == 0)
        print(name, flush=True)


if __name__ == "__main__":
    main()
