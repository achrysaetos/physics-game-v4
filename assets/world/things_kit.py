"""What the things in the street are made with: shapes in contract axes, worn surfaces as node trees, and the bake that puts both on one small mesh.

A thing is drawn twice. What the game gets is coarse, and its picture is baked from the fine one: the same faces with rounded edges, welds, bolts,
rust and dirt on them. Every chart of a thing is a rectangle in its own square tile; things_export.py lays the tiles out on the shared sheets.
"""
import math, os, sys
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [HERE, os.path.join(HERE, '..', 'room')]
from layout import quat, qmat, qmul, align_y
from meshlib import norm, pack, rbox, tube, lathe

TMP = '/tmp/world/things'; ST, RM = '/tmp/dl/street', '/tmp/dl/room'
FONT = os.path.join(HERE, '..', 'guns', 'common', 'roboto-condensed-bold.ttf')
QUICK = int(os.environ.get('QUICK', 1))          # a rough bake at 1/QUICK of the size, to look at shapes
A = np.asarray


def turn(P, N, q=None, at=(0, 0, 0)):
    M = np.eye(3) if q is None else qmat(q); return P @ M.T + A(at, float), N @ M.T


class Thing:
    """Chunks of one thing. `where` says which of the two meshes a chunk is in: 'both', 'low' (the game's) or 'high' (what is baked)."""

    def __init__(self, name, px=1024): self.name, self.px, self.parts, self.n = name, px // QUICK, [], 0

    def add(self, look, P, N, T, UV=None, chart=None, part='', same=None, weight=1.0, where='both', tint=1.0, q=None, at=(0, 0, 0), flip=False, src=None):
        """`UV` is flat, in metres, `chart` numbers its pieces. Chunks with the same `same` share one place in the picture, painted for the first; `flip` marks a mirrored one. `src` are the coordinates a found model came with, for Look.found()."""
        P, N = turn(A(P, float), A(N, float), q, at); T = A(T, int)
        if where != 'high' and UV is None: UV, chart = flat(P, N), np.zeros(len(P), int)
        if flip: UV = UV * [-1, 1]
        chart = np.zeros(len(P), int) if chart is None else A(chart, int); weight = np.broadcast_to(weight, (chart.max() + 1,)) if np.ndim(weight) == 0 else A(weight)
        self.parts.append(dict(look=look, P=P, N=N, T=T, UV=UV, chart=chart, part=part, same=same, weight=weight, where=where, tint=np.broadcast_to(A(tint, float), (3,)), src=src)); return self

    def box(self, look, size, at=(0, 0, 0), q=None, bevel=0, skip=(), weight=1.0, fw=None, **kw):
        """A box; `skip` leaves out faces nobody sees, `fw` gives a face its own share of the picture."""
        P, N, T, U, C, W = [], [], [], [], [], []; n = 0
        for i, (ax, sg, p, nr, t, _) in enumerate(rbox(size, bevel, skip=skip)):
            o = [k for k in range(3) if k != ax]; P.append(p); N.append(nr); T.append(t + n); C.append(np.full(len(p), i)); W.append(weight * (fw or {}).get((ax, sg), 1.0)); n += len(p); U.append(p[:, o])
        return self.add(look, np.concatenate(P), np.concatenate(N), np.concatenate(T), np.concatenate(U), np.concatenate(C), weight=W, q=q, at=at, **kw)

    def tube(self, look, path, r, n=8, caps=True, weight=1.0, **kw):
        P, N, _, T, L, C = tube(path, r, n, caps); return self.add(look, P, N, T, L, C, weight=weight, **kw)

    def lathe(self, look, profile, n=16, smooth=40, weight=1.0, **kw):
        P, N, _, T, L, C = lathe(profile, n, smooth); return self.add(look, P, N, T, L, C, weight=weight, **kw)

    def poly(self, look, pts, n=None, **kw):
        """A flat convex face, its corners counter-clockwise seen from the front."""
        p = A(pts, float); nr = norm(np.cross(p[1] - p[0], p[2] - p[0])) if n is None else norm(A(n, float)); t = [[0, i, i + 1] for i in range(1, len(p) - 1)]
        if np.cross(p - p[0], np.roll(p, -1, 0) - p[0]).sum(0) @ nr < 0: t = [f[::-1] for f in t]
        return self.add(look, p, np.broadcast_to(nr, p.shape).copy(), t, flat(p, np.broadcast_to(nr, p.shape)), **kw)

    def slab(self, look, pts, thick, edge=True, back=True, fw=(1.0, 1.0, .5), **kw):
        """A plate with a convex outline: `pts` on its front, `thick` goes in behind."""
        p = A(pts, float); nr = norm(np.cross(p[1] - p[0], p[2] - p[0])); P, N, T, U, C, W = [p], [np.broadcast_to(nr, p.shape)], [A([[0, i, i + 1] for i in range(1, len(p) - 1)])], [flat(p, np.broadcast_to(nr, p.shape))], [np.zeros(len(p), int)], [fw[0]]; n = len(p); b = p - nr * thick
        if back: P.append(b); N.append(np.broadcast_to(-nr, p.shape)); T.append(T[0][:, ::-1] + n); U.append(flat(b, -N[0])); C.append(np.full(len(p), len(W))); W.append(fw[1]); n += len(p)
        if edge:
            for i in range(len(p)):
                j = (i + 1) % len(p); e = np.stack([p[i], b[i], b[j], p[j]]); m = norm(np.cross(p[j] - p[i], nr)); P.append(e); N.append(np.broadcast_to(m, e.shape)); T.append(A([[0, 1, 2], [0, 2, 3]]) + n); L = np.linalg.norm(p[j] - p[i]); U.append(A([[0, 0], [0, thick], [L, thick], [L, 0]])); C.append(np.full(4, len(W))); W.append(fw[2]); n += 4
        return self.add(look, np.concatenate(P), np.concatenate(N), np.concatenate(T), np.concatenate(U), np.concatenate(C), weight=W, **kw)


    def beam(self, look, path, w, h, up=(0, 1, 0), caps=True, faces=(0, 1, 2, 3), weight=1.0, fw=None, **kw):
        """A square section `w` across and `h` high swept along a path. Faces: 0 top, 1 right of the way it runs, 2 bottom, 3 left."""
        p = A(path, float); t = norm(np.gradient(p, axis=0)); s = norm(np.cross(t, A(up, float))); u = np.cross(s, t); L = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]); m = len(p); P, N, T, U, C, W = [], [], [], [], [], []; n = 0
        c = [p + s * w / 2 * a + u * h / 2 * b for a, b in ((-1, 1), (1, 1), (1, -1), (-1, -1))]
        for f in faces:
            a, b = c[f], c[(f + 1) % 4]; nr = [u, s, -u, -s][f]; i = np.arange(m - 1); P.append(np.concatenate([a, b])); N.append(np.concatenate([nr, nr])); T.append(np.concatenate([np.stack([i, i + m, i + m + 1], 1), np.stack([i, i + m + 1, i + 1], 1)]) + n); U.append(np.concatenate([np.stack([L, 0 * L], 1), np.stack([L, 0 * L + (h if f % 2 else w)], 1)])); C.append(np.full(2 * m, len(W))); W.append(weight * (fw or {}).get(f, 1.0)); n += 2 * m
        for k, sg in ((0, -1), (m - 1, 1)):
            if not caps: break
            q = np.stack([x[k] for x in c]); P.append(q); N.append(np.broadcast_to(t[k] * sg, q.shape)); f = A([[0, 1, 2], [0, 2, 3]]); T.append((f if sg < 0 else f[:, ::-1]) + n); U.append(A([[0, 0], [w, 0], [w, h], [0, h]])); C.append(np.full(4, len(W))); W.append(weight * .5); n += 4
        P, N, T = np.concatenate(P), np.concatenate(N), np.concatenate(T); bad = (np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]) * N[T[:, 0]]).sum(1) < 0; T[bad] = T[bad][:, ::-1]
        return self.add(look, P, N, T, np.concatenate(U), np.concatenate(C), weight=W, **kw)


def flat(P, N):
    """Coordinates in metres on the plane a chunk mostly lies in, turned so that they fill the smallest rectangle."""
    n = norm(A(N).mean(0)); up = A([0, 1, 0]) if abs(n[1]) < .9 else A([0, 0, -1.0]); r = norm(np.cross(up, n)); u = np.cross(n, r); q = np.stack([P @ r, -(P @ u)], 1)
    if len(q) > 40: return q
    e = np.roll(q, -1, 0) - q; e = e[np.linalg.norm(e, axis=1) > 1e-6]; best = min((np.ptp(q @ R.T, 0).prod() + 1e-9 * i, i, R) for i, R in enumerate([np.eye(2)] + [A([[c, d], [-d, c]]) for c, d in norm(e)])); return q @ best[2].T


def nest(s, px):
    """Skyline packing: every rectangle goes where its top ends lowest. Returns offsets and the height used."""
    at = np.zeros_like(s); X, Y = np.zeros(1, int), np.zeros(1, int)         # where each step of the skyline begins, and how high it is
    for i in np.lexsort((-s[:, 1], -s[:, 0])):
        w, h = s[i]; best = None; E = np.append(X[1:], px)
        for k in range(len(X)):
            if X[k] + w > px: break
            y = Y[(E > X[k]) & (X < X[k] + w)].max()
            if best is None or y < best[0]: best = (y, X[k])
        y, x = best; at[i] = (x, y); e = x + w; j = np.searchsorted(X, e, 'right') - 1; tail = Y[j]; keep = (X < x) | (X >= e); X2, Y2 = list(X[keep]) + [x], list(Y[keep]) + [y + h]
        if e < px and e not in X[keep]: X2.append(e); Y2.append(tail)
        o = np.argsort(X2); X, Y = A(X2)[o], A(Y2)[o]
    return at, int(Y.max())


def atlas(parts, px, pad=5):
    """Gives every chart a rectangle in a square of `px`. Returns the uv of each part, v down, and pixels per metre."""
    keys, ext, lo = [], [], []; where = {}
    for i, p in enumerate(parts):
        for c in np.unique(p['chart']):
            k = (p['same'], int(c)) if p['same'] else (i, int(c)); m = p['chart'] == c; a, b = p['UV'][m].min(0), p['UV'][m].max(0)
            if k not in where: where[k] = len(keys); keys.append(k); ext.append((b - a) * p['weight'][c]); lo.append(a)
    ext = np.maximum(A(ext), 1e-4); tall = ext[:, 1] > ext[:, 0]; e = np.where(tall[:, None], ext[:, ::-1], ext); a, b = 5.0, 6000.0
    def lay(d): s = np.maximum(np.ceil(e * d), 2).astype(int) + 2 * pad; return (*nest(s, px), s) if s[:, 0].max() <= px else (None, 1 << 30, s)
    for _ in range(18): d = math.sqrt(a * b); _, h, _ = lay(d); a, b = (d, b) if h <= px else (a, d)
    at, h, s = lay(a); out = []
    for i, p in enumerate(parts):
        uv = np.zeros((len(p['P']), 2))
        for c in np.unique(p['chart']):
            j = where[(p['same'], int(c)) if p['same'] else (i, int(c))]; m = p['chart'] == c; u = (p['UV'][m] - p['UV'][m].min(0)) * p['weight'][c] * a; u = u[:, ::-1] if tall[j] else u; uv[m] = (at[j] + pad + np.minimum(u, s[j] - 2 * pad)) / px
        out.append(uv)
    return out, a


# ---- Blender from here on. It is only loaded when something is baked.

def blender():
    import bpy
    bpy.ops.wm.read_factory_settings(use_empty=True); s = bpy.context.scene; s.render.engine = 'CYCLES'; s.cycles.device = 'CPU'; s.render.threads_mode = 'FIXED'; s.render.threads = int(os.environ.get('THREADS', 4)); s.cycles.use_denoising = False; s.cycles.use_adaptive_sampling = False
    w = bpy.data.worlds.new('w'); s.world = w; return bpy


def mesh(name, parts, mats, uv=None):
    """One Blender object from chunks. Contract axes turn into Blender's here and nowhere else."""
    import bpy
    o = np.cumsum([0] + [len(p['P']) for p in parts]); P = np.concatenate([p['P'] for p in parts]); N = np.concatenate([p['N'] for p in parts]); T = np.concatenate([p['T'] + k for p, k in zip(parts, o)]); looks = sorted({p['look'] for p in parts}); mi = np.concatenate([np.full(len(p['T']), looks.index(p['look'])) for p in parts])
    me = bpy.data.meshes.new(name); z = lambda V: np.stack([V[:, 0], -V[:, 2], V[:, 1]], 1).astype(np.float32); me.vertices.add(len(P)); me.vertices.foreach_set('co', z(P).ravel()); me.loops.add(T.size); me.loops.foreach_set('vertex_index', T.ravel().astype(np.int32)); me.polygons.add(len(T)); me.polygons.foreach_set('loop_start', np.arange(0, T.size, 3, dtype=np.int32))
    if uv is not None: l = me.uv_layers.new(name='UV0'); w = np.concatenate(uv)[T.ravel()].astype(np.float32); w[:, 1] = 1 - w[:, 1]; l.data.foreach_set('uv', w.ravel())
    if any(p.get('src') is not None for p in parts): l = me.uv_layers.new(name='SRC'); l.data.foreach_set('uv', np.concatenate([p['src'] if p.get('src') is not None else np.zeros((len(p['P']), 2)) for p in parts])[T.ravel()].astype(np.float32).ravel())
    t = me.color_attributes.new('Tint', 'FLOAT_COLOR', 'POINT'); t.data.foreach_set('color', np.concatenate([np.hstack([np.broadcast_to(p['tint'], (len(p['P']), 3)), np.ones((len(p['P']), 1))]) for p in parts]).astype(np.float32).ravel()); me.polygons.foreach_set('use_smooth', np.ones(len(T), bool)); me.polygons.foreach_set('material_index', mi.astype(np.int32)); me.update()
    for k in looks: me.materials.append(mats[k] if isinstance(mats, dict) else mats)
    me.normals_split_custom_set_from_vertices(z(norm(N))); ob = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(ob); return ob


class Look:
    """A surface being painted. Channels are node sockets or numbers: `col`, `rough`, `metal`, `high` (metres of relief)."""

    def __init__(self, name):
        import bpy
        from scene import Nodes
        self.m = bpy.data.materials.new(name); self.N = N = Nodes(self.m); self.co = N('ShaderNodeTexCoord', out=None).outputs['Object']; self.g = N('ShaderNodeNewGeometry', out=None); self.tint = N('ShaderNodeVertexColor', layer_name='Tint'); self.col, self.rough, self.metal, self.high = (.5, .5, .5, 1), .5, 0.0, 0.0; self.round = .004; self.base = None

    # numbers
    def m2(self, op, a, b=None): return self.N.math(op, a, b)
    def ramp(self, v, a, b, c=0.0, d=1.0, smooth=True):
        n = self.N('ShaderNodeMapRange', v, a, b, c, d, out=None); n.interpolation_type = 'SMOOTHSTEP' if smooth else 'LINEAR'; n.clamp = True; return n.outputs[0]
    def mul(self, *v):
        r = v[0]
        for x in v[1:]: r = self.m2('MULTIPLY', r, x)
        return r
    def max(self, a, b): return self.m2('MAXIMUM', a, b)
    def inv(self, a): return self.m2('SUBTRACT', 1.0, a)

    # patterns
    def noise(self, size, detail=6, rough=.6, squash=(1, 1, 1), warp=0.0, seed=0.0):
        """Fractal noise with features about `size` metres across; `squash` stretches it, in contract axes."""
        v = self.N.vec('MULTIPLY', self.N.vec('ADD', self.co, (seed * 7.3, seed * 3.1, seed * 5.7)), (squash[0] / size, squash[2] / size, squash[1] / size)); n = self.N('ShaderNodeTexNoise', v, out=None); n.inputs['Detail'].default_value = detail; n.inputs['Roughness'].default_value = rough; n.inputs['Distortion'].default_value = warp; return n.outputs[0]
    def scan(self, path, metres, data=True, box=True, blend=.12, seed=0.0):
        import bpy
        im = bpy.data.images.load(path, check_existing=True); im.colorspace_settings.name = 'Non-Color' if data else 'sRGB'; v = self.N.vec('MULTIPLY', self.N.vec('ADD', self.co, (seed * 1.7, seed * 2.3, seed * .9)), (1 / metres,) * 3); return self.N('ShaderNodeTexImage', v, image=im, projection='BOX', projection_blend=blend, out=0)
    def ph(self, id, metres, kind='diff', **kw):
        p = next(q for q in (f'{ST}/tex/{id}/{kind}.jpg', f'{RM}/tex/{id}/{kind}.jpg') if os.path.exists(q)); return self.scan(p, metres, data=kind != 'diff', **kw)
    def ac(self, id, metres, kind='Color', **kw):
        import glob
        p = next(q for r in (ST, RM) for q in sorted(glob.glob(f'{r}/ac/{id}/{id}*_{kind}.*'))); return self.scan(p, metres, data=kind != 'Color', **kw)
    def found(self, path, data=False):
        """A picture that came with a found model, on its own coordinates."""
        import bpy
        im = bpy.data.images.load(path, check_existing=True); im.colorspace_settings.name = 'Non-Color' if data else 'sRGB'; return self.N('ShaderNodeTexImage', self.N('ShaderNodeUVMap', uv_map='SRC'), image=im, interpolation='Cubic', out=0)
    def grey(self, c): return self.N('ShaderNodeRGBToBW', c)
    def up(self, a=.2, b=.9):
        """How far a face looks up."""
        return self.ramp(self.N('ShaderNodeSeparateXYZ', self.g.outputs['Normal'], out=2), a, b)
    def height(self, a, b): return self.ramp(self.N('ShaderNodeSeparateXYZ', self.co, out=2), a, b)
    def axis(self, k): return self.N('ShaderNodeSeparateXYZ', self.co, out={'x': 0, 'y': 2, 'z': 1}[k])
    def edge(self, r=.006, lo=.03, hi=.35):
        """1 at outer edges and corners."""
        b = self.N('ShaderNodeBevel', r, samples=4); d = self.N.vec('DOT_PRODUCT', b, self.g.outputs['True Normal'], out=1); return self.ramp(self.inv(d), lo, hi)
    def cavity(self, dist=.08, inside=False):
        """1 where little light gets in."""
        n = self.N('ShaderNodeAmbientOcclusion', (1, 1, 1, 1), dist, out=None, samples=6, inside=inside); return self.inv(n.outputs['AO'])

    # layers
    def mix(self, a, b, f, blend='MIX'):
        n = self.N.t.nodes.new('ShaderNodeMix'); n.data_type = 'RGBA'; n.blend_type = blend; n.clamp_factor = True
        for i, v in ((0, f), (6, a), (7, b)):
            if hasattr(v, 'is_output'): self.N.t.links.new(v, n.inputs[i])
            else: n.inputs[i].default_value = v if i == 0 or len(v) == 4 else (*v, 1)
        return n.outputs[2]
    def lerp(self, a, b, f): return self.m2('ADD', self.mul(a, self.inv(f)), self.mul(b, f))
    def tone(self, c, gain=(1, 1, 1), flat=0.0, mean=(.3, .3, .3)):
        """A scan's colour, pulled towards its mean by `flat` and multiplied."""
        c = self.mix(c, mean, flat) if flat else c; return self.mix(c, gain, 1.0, 'MULTIPLY')
    def over(self, f, col=None, rough=None, metal=None, high=None):
        """Lays something over what is there, `f` of it. `high` is added, not mixed."""
        if col is not None: self.col = self.mix(self.col, col, f)
        if rough is not None: self.rough = self.lerp(self.rough, rough, f)
        if metal is not None: self.metal = self.lerp(self.metal, metal, f)
        if high is not None: self.high = self.m2('ADD', self.high, self.mul(f, high))
        return self
    def grime(self, amount=.5, col=(.055, .048, .040), dist=.10, foot=None):
        """Dirt in corners, in streaks down the sides, and splashed up from the ground to `foot` metres."""
        c = self.ramp(self.m2('ADD', self.cavity(dist), self.mul(self.noise(.25, 9, .68), .42)), .42, .95); s = self.mul(self.ramp(self.noise(.05, 6, .6, (1, .07, 1), seed=2), .52, .78), self.ramp(self.noise(.6, 4), .42, .62)); f = self.max(c, self.mul(s, .55))
        if foot: f = self.max(f, self.mul(self.inv(self.height(0.0, foot)), self.ramp(self.noise(.06, 8, .7), .30, .62)))
        return self.over(self.mul(f, amount), col, .86, 0.0)
    def dust(self, amount=.4, col=(.30, .27, .23)): return self.over(self.mul(self.up(), self.ramp(self.noise(.12, 9, .7), .30, .70), amount), col, .92, 0.0)
    def rust(self, f, deep=.0006, seed=0.0):
        """Rust where `f` is 1: scale, stain, and the pits it eats."""
        c = self.mix((.050, .021, .011), (.215, .075, .024), self.ramp(self.noise(.022, 9, .72, seed=seed + 21), .34, .68)); c = self.mix(c, (.30, .13, .05), self.ramp(self.noise(.006, 6, .7, seed=seed + 23), .60, .80)); self.over(f, c, self.lerp(.72, .95, self.noise(.01, 5)), 0.0, 0.0); self.high = self.m2('ADD', self.high, self.mul(f, self.m2('SUBTRACT', self.mul(self.noise(.006, 6, .7), deep * 2), deep * 1.6))); return self
    def chipped(self, col, rough=.35, wear=.5, base='rust', edge=.007, coat=.00025, seed=0.0, fade=.25):
        """Paint on steel: faded, scuffed, chipped along the edges, with rust or bare metal in the chips and rust run down from them."""
        big, fine = self.noise(.55, 8, .62, seed=seed + 1), self.noise(.035, 9, .72, seed=seed + 3); chip = self.ramp(self.m2('ADD', self.mul(self.edge(edge), .30 + .22 * wear), self.m2('ADD', self.mul(big, .55), self.mul(fine, .60))), .92 - .22 * wear, .95 - .22 * wear); self.chip = chip
        var = self.lerp(1.0 - fade, 1.0 + fade * .6, self.noise(.9, 7, .6, seed=seed + 5)); c = self.N.vec('SCALE', col if hasattr(col, 'is_output') else (0, 0, 0));
        if not hasattr(col, 'is_output'): c.node.inputs[0].default_value = col[:3]
        self.N.t.links.new(var, c.node.inputs['Scale']); self.col, self.metal, self.high = c, 0.0, coat; self.rough = self.lerp(rough, rough + .25, self.noise(.18, 8, .7, seed=seed + 6)); orange = self.mul(self.noise(.0035, 2), .00002); self.high = self.m2('ADD', self.high, orange)
        if base == 'rust':
            run = self.mul(self.ramp(self.noise(.05, 7, .62, (1, .055, 1), seed=seed + 8), .50, .74), self.ramp(self.noise(.45, 6, .6, seed=seed + 1), .50, .66)); self.over(self.mul(run, .55 * wear + .1), (.20, .075, .028), .80); self.high = self.mul(self.high, self.inv(chip)); self.rust(chip)
        else: self.high = self.mul(self.high, self.inv(chip)); self.over(chip, base, .38, .9)
        return self
    def scuffs(self, amount=.4, size=1.0, light=(.5, .5, .5)):
        s = self.ac('Scratches004', size, 'Opacity'); return self.over(self.mul(self.ramp(s, .08, .5), self.ramp(self.noise(.4, 5, .6, seed=9), .45, .7), amount), light, .55)

    def finish(self):
        """The three outputs that get baked: colour, and occlusion, roughness and metal together; normals come from relief and rounded edges."""
        N = self.N; self.colour = self.mix(self.col, self.tint, 1.0, 'MULTIPLY'); ao = N('ShaderNodeAmbientOcclusion', (1, 1, 1, 1), .35, out=None, samples=8); self.orm = N('ShaderNodeCombineColor', ao.outputs['AO'], self.rough, self.metal)
        bump = N('ShaderNodeBump', out=None); bump.inputs['Strength'].default_value = 1; bump.inputs['Distance'].default_value = 1
        if hasattr(self.high, 'is_output'): N.t.links.new(self.high, bump.inputs['Height'])
        N.t.links.new(self.base or N('ShaderNodeBevel', self.round, samples=6), bump.inputs['Normal']); b = N('ShaderNodeBsdfPrincipled', out=None); L = N.t.links.new; L(bump.outputs[0], b.inputs['Normal']); L(self.colour, b.inputs['Base Color'])
        for v, k in ((self.rough, 'Roughness'), (self.metal, 'Metallic')): L(v, b.inputs[k]) if hasattr(v, 'is_output') else setattr(b.inputs[k], 'default_value', v)
        e = N('ShaderNodeEmission', self.colour, 1.0, out=None); f = N('ShaderNodeEmission', self.orm, 1.0, out=None); self.o = N('ShaderNodeOutputMaterial', b.outputs[0], out=None); self.ways = dict(n=b.outputs[0], d=e.outputs[0], o=f.outputs[0]); return self


def bake(th, looks, samples=6, near=.02, ground=None, others=(), pose=None, own=False):
    """Bakes a thing and stores its game mesh and three pictures in TMP. `looks` gives a painter for every look; `ground` is the height it stands on.
    `pose` may turn the baked parts into others that share their pictures, such as a heap from a few bricks.
    With `own` the game mesh is painted as it is, not from a finer one: for found models whose detail is in the pictures they came with."""
    import bpy
    s = bpy.context.scene; os.makedirs(TMP, exist_ok=True); L = {}
    for k in {p['look'] for p in th.parts}: l = Look(k); looks[k](l); L[k] = l.finish()
    mats = {k: l.m for k, l in L.items()}; th.parts = [p for p in th.parts if not own or p['where'] != 'high']; low = [p for p in th.parts if p['where'] != 'high']; uv, dens = atlas(low, th.px); first, seen = [], set()
    for i, p in enumerate(low):
        if p['same'] is None or p['same'] not in seen: first.append(i); seen.add(p['same'])
    many = [bpy.data.materials.new('target')] if not own else list(mats.values()); nodes = []
    for m in many: m.use_nodes = True; nodes.append(m.node_tree.nodes.new('ShaderNodeTexImage')); m.node_tree.nodes.active = nodes[-1]
    tgt = many[0]; lo = mesh('low', [low[i] for i in first], mats if own else tgt, [uv[i] for i in first])
    if not own and len(lo.data.materials) > 1:
        lo.data.materials.clear(); lo.data.materials.append(tgt)
    rest = [p for i, p in enumerate(low) if i not in first] if own else []
    if rest: mesh('rest', rest, mats)
    hi = None if own else mesh('high', [p for p in th.parts if p['where'] != 'low'], mats)
    for i, p in enumerate(others): mesh(f'near{i}', [p], mats)
    if ground is not None: g = bpy.data.meshes.new('g'); g.from_pydata([(-9, -9, ground), (9, -9, ground), (9, 9, ground), (-9, 9, ground)], [], [(0, 1, 2, 3)]); bpy.context.scene.collection.objects.link(bpy.data.objects.new('g', g))
    s.render.bake.use_selected_to_active = not own; s.render.bake.cage_extrusion = near; s.render.bake.max_ray_distance = near * 2.5; s.render.bake.margin = 8; s.render.bake.margin_type = 'EXTEND'; s.render.bake.normal_g = 'POS_Y'; bpy.ops.object.select_all(action='DESELECT'); hi and hi.select_set(True); lo.select_set(True); bpy.context.view_layer.objects.active = lo; out = {}
    for k, kind, n in (('d', 'EMIT', samples), ('o', 'EMIT', samples * 2), ('n', 'NORMAL', samples)):
        im = bpy.data.images.new('t_' + k, th.px, th.px, float_buffer=True, alpha=True); im.colorspace_settings.name = 'Non-Color'; s.cycles.samples = n
        for t in nodes: t.image = im
        for l in L.values(): l.N.t.links.new(l.ways[k], l.o.inputs[0])
        bpy.ops.object.bake(type=kind, use_clear=True); a = np.empty(th.px * th.px * 4, np.float32); im.pixels.foreach_get(a); out[k] = a.reshape(th.px, th.px, 4)[::-1, :, :3].copy()
    save(th.name, low, uv, out, dens, pose); return dens


def save(name, low, uv, pics, dens=0, pose=None):
    """Game mesh and pictures of a thing, parts kept apart by name. `C` multiplies the picture at each corner."""
    from collections import defaultdict
    g = defaultdict(list)
    for p, u in zip(low, uv): g[p['part']].append(dict(P=p['P'], N=p['N'], UV=u, T=p['T'], C=np.ones((len(p['P']), 3))))
    g = {k: join(v) for k, v in g.items()}; g = pose(g) if pose else g
    np.savez(f'{TMP}/{name}.npz', parts=list(g), **{f'{k}|{a}': v for k, c in g.items() for a, v in c.items()}, **{k: pics[k].astype(np.float16) for k in 'dno'}); print(name, sum(len(c['T']) for c in g.values()), 'triangles', round(float(dens)), 'pixels a metre', flush=True)


def join(cs):
    """One chunk from several."""
    o = np.cumsum([0] + [len(c['P']) for c in cs]); return {a: np.concatenate([c[a] + k if a == 'T' else c[a] for c, k in zip(cs, o)]) for a in ('P', 'N', 'UV', 'T', 'C')}


def moved(c, q=None, at=(0, 0, 0), tint=1.0): P, N = turn(c['P'], c['N'], q, at); return {**c, 'P': P, 'N': N, 'C': c['C'] * tint}


def load(name): z = np.load(f'{TMP}/{name}.npz'); return {str(k): {a: z[f'{k}|{a}'] for a in ('P', 'N', 'UV', 'T', 'C')} for k in z['parts']}, {k: z[k].astype(np.float32) for k in 'dno'}


def tree(polys):
    """What rays can hit, from a list of flat outlines."""
    from mathutils.bvhtree import BVHTree
    V, F = [], []
    for q in polys: F.append(list(range(len(V), len(V) + len(q)))); V += A(q).tolist()
    return BVHTree.FromPolygons(V, F)


def openness(P, N, T, rays=64, reach=1.5, seed=0):
    """How much of the sky's light reaches each point, 0 to 1."""
    from mathutils import Vector
    r = np.random.default_rng(seed); D = norm(r.standard_normal((rays, 3))); out = np.zeros(len(P))
    for i, (p, n) in enumerate(zip(P, N)):
        d = norm(D + n * 1.001); o = Vector(p + n * .004); out[i] = np.mean([T.ray_cast(o, Vector(v), reach)[0] is None for v in d])
    return out
