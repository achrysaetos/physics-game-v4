"""Numbers of a gun's spec in millimetres."""
import json
from pathlib import Path


def read(gun):
    return json.loads((Path(__file__).resolve().parents[3] / f"spec/{gun}.json").read_text())


class Mm:
    """Lengths in mm. Keys that are angles or counts are read from the spec directly."""

    def __init__(self, d):
        for k, v in d.items():
            if isinstance(v, list) and all(isinstance(x, (int, float)) for x in v):
                setattr(self, k, [x * 1000 for x in v])
            elif isinstance(v, (int, float)):
                setattr(self, k, v * 1000)
