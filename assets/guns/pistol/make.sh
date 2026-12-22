#!/bin/bash
# From spec/pistol.json to the two GLBs: tools/heavy.sh assets/guns/pistol/make.sh [work dir] [gun texture] [round texture]
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
work=${1:-/tmp/pistol}
py=/opt/bl/bin/python
out=$root/web/public/assets/guns
(cd "$root/sim/crates/gunmech" && for s in cycle last limp; do cargo run --release --quiet --example poses -- $s "$work/$s.json" 1; done)
cd "$here"
for job in "pistol ${2:-4096}" "round9 ${3:-2048}"; do
  set -- $job
  mkdir -p "$work/$1"
  $py build.py "$1" "$2" "$work/$1"
  $py paint.py "$work/$1"
  $py export.py "$1" "$work/$1" "$out/$1.glb"
done
