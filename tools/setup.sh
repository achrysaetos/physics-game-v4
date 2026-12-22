#!/bin/bash
# Prepares a fresh machine. setup.sh [people] [room] [pistol] [mocap] [render] [sound-ref]: also unpacks those shared caches into /tmp.
cd "$(dirname "$0")/.."
( rustup target add wasm32-unknown-unknown ) &
( [ -x /opt/tr/bin/python ] || { python3 -m venv /opt/tr && /opt/tr/bin/pip install -q torch --index-url https://download.pytorch.org/whl/cpu && /opt/tr/bin/pip install -q numpy scipy pillow matplotlib; } ) &
( [ -x /opt/bl/bin/python ] || { python3 -m venv /opt/bl && /opt/bl/bin/pip install -q bpy numpy scipy pillow scikit-image manifold3d shapely; } ) &
( cd web && npm install --no-audit --no-fund --silent ) &
wait
for c in "$@"; do cat /mnt/project-files/cache/$c.tar.* | tar xf - -C /tmp && echo "unpacked $c"; done
