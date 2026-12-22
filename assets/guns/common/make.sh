#!/bin/bash
# From spec/<gun>.json to its two GLBs: assets/guns/common/make.sh <gun> [work dir] [gun texture] [round texture]
# Work dir keeps the poses, the bakes and the painted maps. PART=gun or PART=rounds makes only one of the two.
set -e
here=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$here/../.." && pwd)
gun=$1
work=${2:-/tmp/$gun}
py=/opt/bl/bin/python
out=$root/web/public/assets/guns
export PYTHONPATH=$here/common:$here/$gun
mkdir -p "$work" "$out"
scenes=$($py -c 'import parts; print(*sorted({s for s, _ in parts.SEEN} | {"cycle", "last"}))' | tail -1)
(cd "$root/sim/crates/gunmech" && cargo build --release --quiet --example poses && for s in $scenes; do ./target/release/examples/poses "$gun" $s "$work/$s.json" 1; done)
job() {
  mkdir -p "$work/$1"
  $py "$here/common/build.py" "$1" "$2" "$work/$1"
  $py "$here/common/paint.py" "$work/$1"
  $py "$here/common/export.py" "$1" "$work/$1" "$out/$3.glb"
  # To the nearest micrometre, a quarter of a milliradian and a sixteenth of a texel.
  node "$here/../people/build/pack.mjs" "$out/$3.glb" POSITION=19 NORMAL=12 TEXCOORD_0=16
}
[ "$PART" = rounds ] || job gun "${3:-4096}" "$gun"
[ "$PART" = gun ] || job rounds "${4:-2048}" "$($py -c 'import parts; print(parts.ROUNDS_FILE)' | tail -1)"
