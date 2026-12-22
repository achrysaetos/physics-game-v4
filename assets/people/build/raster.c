// Attribute rasteriser in texture space, gutter fill and value noise. Built by atlas.py.
#include <math.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

// uv in pixels, texel centres at +0.5. The first triangle to cover a texel keeps it.
void raster(int nt, const float *uv, const float *at, int k, int w, int h, float *out, uint8_t *mask) {
  for (int t = 0; t < nt; t++) {
    const float *a = uv + 6 * t, *b = a + 2, *c = a + 4;
    float d = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if (fabsf(d) < 1e-9f) continue;
    int x0 = (int)floorf(fminf(a[0], fminf(b[0], c[0])) - 0.5f), x1 = (int)ceilf(fmaxf(a[0], fmaxf(b[0], c[0])) - 0.5f);
    int y0 = (int)floorf(fminf(a[1], fminf(b[1], c[1])) - 0.5f), y1 = (int)ceilf(fmaxf(a[1], fmaxf(b[1], c[1])) - 0.5f);
    if (x0 < 0) x0 = 0; if (y0 < 0) y0 = 0; if (x1 > w - 1) x1 = w - 1; if (y1 > h - 1) y1 = h - 1;
    const float *A = at + 3 * k * t, *B = A + k, *C = B + k;
    for (int y = y0; y <= y1; y++) for (int x = x0; x <= x1; x++) {
      long i = (long)y * w + x;
      if (mask[i]) continue;
      float px = x + 0.5f, py = y + 0.5f;
      float v = ((px - a[0]) * (c[1] - a[1]) - (py - a[1]) * (c[0] - a[0])) / d;
      float q = ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / d, u = 1 - v - q;
      if (u < -1e-4f || v < -1e-4f || q < -1e-4f) continue;
      mask[i] = 1;
      for (int j = 0; j < k; j++) out[i * k + j] = u * A[j] + v * B[j] + q * C[j];
    }
  }
}

// Grows filled texels outward, `steps` times, so mip levels and filtering never read empty texture.
void dilate(int w, int h, int k, float *img, uint8_t *mask, int steps) {
  long n = (long)w * h;
  uint8_t *next = malloc(n);
  for (int s = 0; s < steps; s++) {
    memcpy(next, mask, n);
    for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
      long i = (long)y * w + x;
      if (mask[i]) continue;
      int c = 0;
      float *o = img + i * k;
      for (int dy = -1; dy <= 1; dy++) for (int dx = -1; dx <= 1; dx++) {
        int X = x + dx, Y = y + dy;
        if (X < 0 || Y < 0 || X >= w || Y >= h) continue;
        long j = (long)Y * w + X;
        if (!mask[j]) continue;
        if (!c) memset(o, 0, k * sizeof(float));
        for (int q = 0; q < k; q++) o[q] += img[j * k + q];
        c++;
      }
      if (c) { for (int q = 0; q < k; q++) o[q] /= c; next[i] = 1; }
    }
    memcpy(mask, next, n);
  }
  free(next);
}

static inline uint32_t hash3(int x, int y, int z, uint32_t s) {
  uint32_t h = s ^ (uint32_t)x * 0x8da6b343u ^ (uint32_t)y * 0xd8163841u ^ (uint32_t)z * 0xcb1ab31fu;
  h ^= h >> 13; h *= 0x5bd1e995u; h ^= h >> 15; h *= 0x27d4eb2du; h ^= h >> 13;
  return h;
}
static inline float rnd(int x, int y, int z, uint32_t s) { return (hash3(x, y, z, s) & 0xffffff) / 16777215.f; }

// Smooth value noise, -1..1, at n points.
void noise3(long n, const float *p, float freq, uint32_t seed, float *out) {
  for (long i = 0; i < n; i++) {
    float x = p[3 * i] * freq, y = p[3 * i + 1] * freq, z = p[3 * i + 2] * freq;
    int X = (int)floorf(x), Y = (int)floorf(y), Z = (int)floorf(z);
    float f = x - X, g = y - Y, h = z - Z;
    f = f * f * f * (f * (f * 6 - 15) + 10); g = g * g * g * (g * (g * 6 - 15) + 10); h = h * h * h * (h * (h * 6 - 15) + 10);
    float r = 0;
    for (int c = 0; c < 8; c++) {
      int a = c & 1, b = c >> 1 & 1, d = c >> 2;
      r += (a ? f : 1 - f) * (b ? g : 1 - g) * (d ? h : 1 - h) * rnd(X + a, Y + b, Z + d, seed);
    }
    out[i] = 2 * r - 1;
  }
}

// Cellular noise: distance to the nearest and second nearest random point, in cells, and that cell's random number.
void cells3(long n, const float *p, float freq, uint32_t seed, float jitter, float *out) {
  for (long i = 0; i < n; i++) {
    float x = p[3 * i] * freq, y = p[3 * i + 1] * freq, z = p[3 * i + 2] * freq;
    int X = (int)floorf(x), Y = (int)floorf(y), Z = (int)floorf(z);
    float d1 = 9, d2 = 9, id = 0;
    for (int a = -1; a <= 1; a++) for (int b = -1; b <= 1; b++) for (int c = -1; c <= 1; c++) {
      int I = X + a, J = Y + b, K = Z + c;
      float u = I + 0.5f + jitter * (rnd(I, J, K, seed) - 0.5f) - x, v = J + 0.5f + jitter * (rnd(I, J, K, seed + 1) - 0.5f) - y;
      float w = K + 0.5f + jitter * (rnd(I, J, K, seed + 2) - 0.5f) - z, d = u * u + v * v + w * w;
      if (d < d1) { d2 = d1; d1 = d; id = rnd(I, J, K, seed + 3); } else if (d < d2) d2 = d;
    }
    out[3 * i] = sqrtf(d1); out[3 * i + 1] = sqrtf(d2); out[3 * i + 2] = id;
  }
}
