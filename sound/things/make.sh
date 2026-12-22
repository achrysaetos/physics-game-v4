#!/bin/bash
# make.sh [names…]: finds how things ring and writes them into sound/data/things.bin. Names are those of catalogue.py; none = all.
# GAME=folder takes specs and models from another copy of the game. Two at a time by default (JOBS=n). Meshes and results stay in $THINGS_CACHE (/tmp/things).
set -e
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "${GAME:-$here/../..}" && pwd)"
export GAME="$root"
py="${PYTHON:-/opt/tr/bin/python}"
export THINGS_CACHE="${THINGS_CACHE:-/tmp/things}" THINGS_MKL="${THINGS_MKL:-/opt/things-py/mkl}"
export KMP_BLOCKTIME=0 MKL_NUM_THREADS="${THREADS:-1}" OMP_NUM_THREADS="${THREADS:-1}" OPENBLAS_NUM_THREADS="${THREADS:-1}"
mkdir -p "$THINGS_CACHE/mesh"
THINGS_CACHE="$(cd "$THINGS_CACHE" && pwd)"

if ! ls "$THINGS_MKL"/libmkl_rt.so* >/dev/null 2>&1; then
  tmp="$(mktemp -d)"
  "$py" -m pip download -q --no-deps -d "$tmp" mkl intel-openmp
  "$py" - "$tmp" "$THINGS_MKL" <<'P'
import glob, os, re, sys, zipfile
want = re.compile(r"libmkl_(rt|core|intel_lp64|intel_thread|def|avx2|avx512)\.so|libiomp5\.so")
os.makedirs(sys.argv[2], exist_ok=True)
for w in glob.glob(sys.argv[1] + "/*.whl"):
    z = zipfile.ZipFile(w)
    for n in z.namelist():
        if want.search(n):
            open(f"{sys.argv[2]}/{os.path.basename(n)}", "wb").write(z.read(n))
P
  rm -rf "$tmp"
fi

decoder="$here/../../web/node_modules/three/examples/jsm/libs/meshopt_decoder.module.js"
for glb in "$root"/web/public/assets/guns/{pistol,carbine,shotgun}.glb "$root"/web/public/assets/room/props.glb; do
  stamp="$THINGS_CACHE/mesh/$(basename "$glb").done"
  [ -e "$glb" ] || continue
  if [ "$glb" -nt "$stamp" ]; then node "$here/dump.mjs" "$(realpath "$decoder")" "$THINGS_CACHE/mesh" "$glb" >/dev/null && touch "$stamp"; fi
done

# The mesher drops a surface file where it runs.
cd "$THINGS_CACHE"
if [ $# = 0 ]; then set -- $(PYTHONPATH="$here" "$py" -c "from catalogue import THINGS; print(*THINGS)"); fi
printf '%s\n' "$@" | xargs -P "${JOBS:-2}" -n 1 nice -n 10 "$py" "$here/bake.py"
