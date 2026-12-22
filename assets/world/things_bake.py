"""Paints things: things_bake.py name... (all of them with no name). QUICK=2 paints at half size, to look at; THREADS is how many cores it takes.

A thing takes about a minute at full size. The results lie in /tmp/world/things and are gone with the machine; what the game loads is in the repo.
"""
import sys
import things, things_kit as K

if __name__ == '__main__':
    for n in sys.argv[1:] or [n for m in things.modules() for n in m.MAKE]:
        m = things.thing(n); K.blender(); K.bake(m.shape(), m.looks, **m.bake)
