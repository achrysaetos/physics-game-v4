"""MakeHuman's 163-bone weights lumped onto this project's segments."""
import numpy as np
import body as B


def segment_of_bone(n):
    side = {"L": "_l", "R": "_r"}.get(n.split(".")[-1], "") if "." in n else ""
    stem = n.split(".")[0]
    for keys, seg in ((("neck",), "neck"), (("clavicle", "shoulder"), "clav"), (("upperarm",), "uarm"),
                      (("lowerarm",), "farm"), (("wrist", "metacarpal", "finger"), "hand"), (("upperleg",), "thigh"),
                      (("lowerleg",), "shank"), (("foot",), "foot"), (("toe",), "toes"),
                      (("root", "spine", "pelvis", "breast"), "torso")):
        if stem.startswith(keys):
            return seg + (side if seg not in ("neck", "torso") else "")
    return "head"


def segment_weights():
    """{segment: weight per body vertex}; the four trunk segments are lumped as `torso`."""
    W = {}
    for n, pairs in B.rig_weights().items():
        w = W.setdefault(segment_of_bone(n), np.zeros(B.N_BODY))
        for i, x in pairs:
            if i < B.N_BODY:
                w[i] += x
    tot = sum(W.values())
    return {k: w / np.maximum(tot, 1e-9) for k, w in W.items()}
