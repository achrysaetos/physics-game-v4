// Cloth draping: XPBD with small substeps against a signed distance grid of the body. Built by drape.py.
#include <math.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef float f32;
typedef struct { f32 x, y, z; } v3;
static inline v3 sub(v3 a, v3 b) { return (v3){a.x - b.x, a.y - b.y, a.z - b.z}; }
static inline v3 add(v3 a, v3 b) { return (v3){a.x + b.x, a.y + b.y, a.z + b.z}; }
static inline v3 mul(v3 a, f32 s) { return (v3){a.x * s, a.y * s, a.z * s}; }
static inline f32 dot(v3 a, v3 b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
static inline f32 len(v3 a) { return sqrtf(dot(a, a)); }

typedef struct { v3 o; f32 h; int n[3]; f32 *d; } Grid;

static v3 closest(v3 p, v3 a, v3 b, v3 c, f32 *bc) {
  v3 ab = sub(b, a), ac = sub(c, a), ap = sub(p, a);
  f32 d1 = dot(ab, ap), d2 = dot(ac, ap);
  if (d1 <= 0 && d2 <= 0) { bc[0] = 1; bc[1] = bc[2] = 0; return a; }
  v3 bp = sub(p, b);
  f32 d3 = dot(ab, bp), d4 = dot(ac, bp);
  if (d3 >= 0 && d4 <= d3) { bc[1] = 1; bc[0] = bc[2] = 0; return b; }
  f32 vc = d1 * d4 - d3 * d2;
  if (vc <= 0 && d1 >= 0 && d3 <= 0) { f32 v = d1 / (d1 - d3); bc[0] = 1 - v; bc[1] = v; bc[2] = 0; return add(a, mul(ab, v)); }
  v3 cp = sub(p, c);
  f32 d5 = dot(ab, cp), d6 = dot(ac, cp);
  if (d6 >= 0 && d5 <= d6) { bc[2] = 1; bc[0] = bc[1] = 0; return c; }
  f32 vb = d5 * d2 - d1 * d6;
  if (vb <= 0 && d2 >= 0 && d6 <= 0) { f32 w = d2 / (d2 - d6); bc[0] = 1 - w; bc[1] = 0; bc[2] = w; return add(a, mul(ac, w)); }
  f32 va = d3 * d6 - d5 * d4;
  if (va <= 0 && (d4 - d3) >= 0 && (d5 - d6) >= 0) {
    f32 w = (d4 - d3) / ((d4 - d3) + (d5 - d6)); bc[0] = 0; bc[1] = 1 - w; bc[2] = w; return add(b, mul(sub(c, b), w));
  }
  f32 dn = 1.f / (va + vb + vc), v = vb * dn, w = vc * dn;
  bc[0] = 1 - v - w; bc[1] = v; bc[2] = w;
  return add(a, add(mul(ab, v), mul(ac, w)));
}

// Merges min(distance) of one triangle mesh into d. Closed meshes get their sign from ray parity along z,
// open ones from the interpolated vertex normal, and only where the nearest point is not on the rim.
void sdf_merge(const f32 *v_, const f32 *n_, const uint8_t *rim, const int *t, int nt, int closed, f32 offset,
               const f32 *o, f32 h, const int *n, f32 band, f32 *out) {
  const v3 *v = (const v3 *)v_, *vn = (const v3 *)n_;
  long N = (long)n[0] * n[1] * n[2];
  f32 *d = malloc(N * sizeof(f32));
  uint8_t *in = calloc(N, 1);
  for (long i = 0; i < N; i++) d[i] = band;
  for (int k = 0; k < nt; k++) {
    v3 a = v[t[3 * k]], b = v[t[3 * k + 1]], c = v[t[3 * k + 2]];
    v3 na = vn[t[3 * k]], nb = vn[t[3 * k + 1]], nc = vn[t[3 * k + 2]];
    f32 lo[3] = {fminf(a.x, fminf(b.x, c.x)), fminf(a.y, fminf(b.y, c.y)), fminf(a.z, fminf(b.z, c.z))};
    f32 hi[3] = {fmaxf(a.x, fmaxf(b.x, c.x)), fmaxf(a.y, fmaxf(b.y, c.y)), fmaxf(a.z, fmaxf(b.z, c.z))};
    int i0[3], i1[3];
    for (int q = 0; q < 3; q++) {
      i0[q] = (int)ceilf((lo[q] - band - o[q]) / h); if (i0[q] < 0) i0[q] = 0;
      i1[q] = (int)floorf((hi[q] + band - o[q]) / h); if (i1[q] > n[q] - 1) i1[q] = n[q] - 1;
    }
    for (int x = i0[0]; x <= i1[0]; x++) for (int y = i0[1]; y <= i1[1]; y++) {
      long row = ((long)x * n[1] + y) * n[2];
      for (int z = i0[2]; z <= i1[2]; z++) {
        v3 p = {o[0] + x * h, o[1] + y * h, o[2] + z * h};
        f32 bc[3];
        v3 r = sub(p, closest(p, a, b, c, bc));
        f32 e = len(r);
        if (e < fabsf(d[row + z])) {
          if (closed) d[row + z] = e;
          else {
            int onrim = 0;
            for (int q = 0; q < 3; q++) if (bc[q] > 0.6f && rim[t[3 * k + q]]) onrim = 1;
            v3 nn = add(mul(na, bc[0]), add(mul(nb, bc[1]), mul(nc, bc[2])));
            d[row + z] = (dot(nn, r) < 0 && !onrim) ? -e : e;
          }
        }
      }
      if (closed) {
        // parity: every cell of the column behind the crossing flips
        f32 px = o[0] + x * h + 1.37e-5f, py = o[1] + y * h + 2.11e-5f;
        f32 e0 = (b.x - a.x) * (py - a.y) - (b.y - a.y) * (px - a.x);
        f32 e1 = (c.x - b.x) * (py - b.y) - (c.y - b.y) * (px - b.x);
        f32 e2 = (a.x - c.x) * (py - c.y) - (a.y - c.y) * (px - c.x);
        if ((e0 > 0 && e1 > 0 && e2 > 0) || (e0 < 0 && e1 < 0 && e2 < 0)) {
          f32 s = e0 + e1 + e2, zc = (e1 * a.z + e2 * b.z + e0 * c.z) / s;
          int z0 = (int)ceilf((zc - o[2]) / h); if (z0 < 0) z0 = 0;
          for (int z = z0; z < n[2]; z++) in[row + z] ^= 1;
        }
      }
    }
  }
  for (long i = 0; i < N; i++) {
    f32 e = (closed && in[i]) ? -d[i] : d[i];
    e -= offset;
    if (e < out[i]) out[i] = e;
  }
  free(d); free(in);
}

static f32 sample(const Grid *g, v3 p, v3 *grad) {
  f32 fx = (p.x - g->o.x) / g->h, fy = (p.y - g->o.y) / g->h, fz = (p.z - g->o.z) / g->h;
  int x = (int)floorf(fx), y = (int)floorf(fy), z = (int)floorf(fz);
  if (x < 0 || y < 0 || z < 0 || x >= g->n[0] - 1 || y >= g->n[1] - 1 || z >= g->n[2] - 1) { *grad = (v3){0, 0, 0}; return 1; }
  fx -= x; fy -= y; fz -= z;
  long sy = g->n[2], sx = (long)g->n[1] * g->n[2], i = x * sx + y * sy + z;
  const f32 *d = g->d;
  f32 a = d[i], b = d[i + 1], c = d[i + sy], e = d[i + sy + 1], f = d[i + sx], q = d[i + sx + 1], r = d[i + sx + sy], s = d[i + sx + sy + 1];
  f32 x0y0 = a + (b - a) * fz, x0y1 = c + (e - c) * fz, x1y0 = f + (q - f) * fz, x1y1 = r + (s - r) * fz;
  f32 x0 = x0y0 + (x0y1 - x0y0) * fy, x1 = x1y0 + (x1y1 - x1y0) * fy;
  grad->x = (x1 - x0) / g->h;
  grad->y = ((x0y1 - x0y0) * (1 - fx) + (x1y1 - x1y0) * fx) / g->h;
  f32 z00 = b - a, z01 = e - c, z10 = q - f, z11 = s - r;
  grad->z = ((z00 * (1 - fy) + z01 * fy) * (1 - fx) + (z10 * (1 - fy) + z11 * fy) * fx) / g->h;
  return x0 + (x1 - x0) * fx;
}

// Edge constraints (i, j, rest, compliance), bend triples (a, b, c, wa, wc, rest, compliance).
double drape(int nv, f32 *x_, f32 *v_, const f32 *im, const f32 *target_, const f32 *pull,
             int ne, const int *ei, const f32 *er, const f32 *ec, int nb, const int *bi, const f32 *bw, const f32 *br, const f32 *bc,
             const f32 *go, f32 gh, const int *gn, f32 *gd, const f32 *skin, f32 swell0, int swell_frames,
             int frames, int substeps, f32 gravity, f32 damp, f32 mu, f32 thick, f32 vmax, const f32 *force_) {
  v3 *x = (v3 *)x_, *v = (v3 *)v_;
  const v3 *target = (const v3 *)target_, *force = (const v3 *)force_;
  Grid g = {{go[0], go[1], go[2]}, gh, {gn[0], gn[1], gn[2]}, gd};
  v3 *p = malloc(nv * sizeof(v3));
  const f32 dt = 1.f / 60 / substeps, idt2 = 1 / (dt * dt);
  enum { HB = 18 };
  int *head = malloc(sizeof(int) << HB), *next = malloc(nv * sizeof(int));
  int cap = 64 * nv, np = 0;
  int *pi = malloc(2 * cap * sizeof(int));
  f32 *pr = malloc(cap * sizeof(f32));
  double moved = 0;
  for (int fr = 0; fr < frames; fr++) {
    f32 sw = swell_frames > 0 ? fmaxf(0, 1 - (f32)fr / swell_frames) : 0;
    f32 level = -swell0 * sw * sw;
    for (int s = 0; s < substeps; s++) {
      if (thick > 0 && s % 5 == 0) {
        f32 cell = thick * 1.6f;
        memset(head, -1, sizeof(int) << HB);
        np = 0;
        #define HASH(a, b, c) ((((unsigned)(a) * 73856093u) ^ ((unsigned)(b) * 19349663u) ^ ((unsigned)(c) * 83492791u)) & ((1u << HB) - 1))
        for (int i = 0; i < nv; i++) {
          int cx = (int)floorf(x[i].x / cell), cy = (int)floorf(x[i].y / cell), cz = (int)floorf(x[i].z / cell);
          for (int a = -1; a <= 1; a++) for (int b = -1; b <= 1; b++) for (int c = -1; c <= 1; c++)
            for (int j = head[HASH(cx + a, cy + b, cz + c)]; j >= 0; j = next[j]) {
              v3 r = sub(x[i], x[j]);
              if (dot(r, r) < cell * cell && np < cap) {
                int dup = 0;
                for (int q = np - 1; q >= 0 && pi[2 * q] == i; q--) if (pi[2 * q + 1] == j) { dup = 1; break; }
                if (dup) continue;
                pi[2 * np] = i; pi[2 * np + 1] = j; np++;
              }
            }
          unsigned hsh = HASH(cx, cy, cz);
          next[i] = head[hsh]; head[hsh] = i;
        }
      }
      for (int i = 0; i < nv; i++) {
        if (im[i] > 0) {
          v[i].y -= gravity * dt;
          v[i] = add(v[i], mul(force[i], im[i] * dt));
          v[i] = mul(v[i], 1 - damp * dt);
          f32 sp = len(v[i]);
          if (sp > vmax) v[i] = mul(v[i], vmax / sp);
        }
        p[i] = x[i];
        x[i] = add(x[i], mul(v[i], dt));
        if (pull[i] > 0) x[i] = add(x[i], mul(sub(target[i], x[i]), pull[i]));
      }
      for (int k = 0; k < ne; k++) {
        int i = ei[2 * k], j = ei[2 * k + 1];
        f32 w = im[i] + im[j];
        if (w == 0) continue;
        v3 r = sub(x[i], x[j]);
        f32 l = len(r) + 1e-9f, C = l - er[k], al = ec[k] * idt2;
        if (C < 0) al *= 8;  // yarns buckle long before they shorten
        r = mul(r, -C / ((w + al) * l));
        x[i] = add(x[i], mul(r, im[i]));
        x[j] = sub(x[j], mul(r, im[j]));
      }
      for (int k = 0; k < nb; k++) {
        int a = bi[3 * k], b = bi[3 * k + 1], c = bi[3 * k + 2];
        f32 wa = bw[2 * k], wc = bw[2 * k + 1];
        v3 L = sub(add(mul(x[a], wa), mul(x[c], wc)), x[b]);
        f32 l = len(L), C = l - br[k];
        if (C <= 0) continue;
        f32 w = im[a] * wa * wa + im[c] * wc * wc + im[b] + bc[k] * idt2;
        L = mul(L, -C / (w * (l + 1e-9f)));
        x[a] = add(x[a], mul(L, im[a] * wa));
        x[c] = add(x[c], mul(L, im[c] * wc));
        x[b] = sub(x[b], mul(L, im[b]));
      }
      if (thick > 0) for (int k = 0; k < np; k++) {
        int i = pi[2 * k], j = pi[2 * k + 1];
        f32 w = im[i] + im[j];
        if (w == 0) continue;
        v3 r = sub(x[i], x[j]);
        f32 d = len(r), m = thick;
        if (d >= m || d < 1e-9f) continue;
        r = mul(r, 0.5f * (m - d) / (d * w));
        x[i] = add(x[i], mul(r, im[i]));
        x[j] = sub(x[j], mul(r, im[j]));
        v3 di = sub(x[i], p[i]), dj = sub(x[j], p[j]), rel = mul(sub(di, dj), 0.1f / w);
        x[i] = sub(x[i], mul(rel, im[i]));
        x[j] = add(x[j], mul(rel, im[j]));
      }
      for (int i = 0; i < nv; i++) {
        if (im[i] == 0) continue;
        v3 gr;
        f32 d = sample(&g, x[i], &gr) - skin[i] - level;
        if (d < 0) {
          f32 gl = len(gr);
          if (gl < 1e-3f) continue;
          v3 nrm = mul(gr, 1 / gl);
          f32 push = -d; if (push > 0.004f) push = 0.004f;
          x[i] = add(x[i], mul(nrm, push));
          v3 mv = sub(x[i], p[i]);
          v3 tg = sub(mv, mul(nrm, dot(mv, nrm)));
          f32 tl = len(tg);
          if (tl > 1e-9f) x[i] = sub(x[i], mul(tg, fminf(1, mu * push / tl)));
        }
      }
      for (int i = 0; i < nv; i++) if (im[i] > 0) v[i] = mul(sub(x[i], p[i]), 1 / dt);
    }
  }
  for (int i = 0; i < nv; i++) { f32 s = len(v[i]); if (s > moved) moved = s; }
  free(p); free(head); free(next); free(pi); free(pr);
  return moved;
}
