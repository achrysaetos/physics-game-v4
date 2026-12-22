// A Gaussian blob as the lens sees it. Depth of field, the camera's own movement and the size of a pixel only widen it.
in vec3 position;       // corner, -1 to 1
in vec4 aAt;            // middle; the rest is up to who draws
in vec3 aVar, aCov;     // covariance xx yy zz, xy xz yz, m2
uniform vec2 uSize;     // pixels of the target
uniform vec2 uOutSize;
uniform float uLens;    // circle of confusion, output px per unit of |1 - focus / z|
uniform float uFocus;
uniform float uOpen;    // share of the frame the shutter is open
out vec2 vD;            // pixels from the middle
flat out vec3 vInv;     // inverse of the covariance on screen: xx, yy, xy
flat out vec4 vDepth;   // depth of the middle, how it changes per pixel, 1 / depth of the blob
/** Sets the corner. Returns how many blobs' worth a square metre of picture would hold at the middle, or 0 when it is out of sight.
    `thin` is the half-width in pixels of its narrow side before anything widens it. */
float splat(out float thin) {
  gl_Position = vec4(2.0, 2.0, 2.0, 1.0); vD = vec2(0.0); vInv = vec3(0.0); vDepth = vec4(0.0); thin = 0.0;
  vec3 R = vec3(uView[0].x, uView[1].x, uView[2].x), U = vec3(uView[0].y, uView[1].y, uView[2].y), F = -vec3(uView[0].z, uView[1].z, uView[2].z);
  vec3 to = aAt.xyz - uCam; float z = dot(to, F);
  mat3 M = mat3(aVar.x, aCov.x, aCov.y, aCov.x, aVar.y, aCov.z, aCov.y, aCov.z, aVar.z);
  float deep = dot(F, M * F);
  if (z < 0.05 + 2.0 * sqrt(max(deep, 0.0))) return 0.0;
  vec2 c = vec2(dot(to, R), dot(to, U)) / z;
  float k = uSize.y / (2.0 * uProjInfo.y), per = k / z;
  vec3 a = (R - F * c.x) * per, b = (U - F * c.y) * per, Ma = M * a, Mb = M * b;
  float xx = dot(a, Ma), yy = dot(b, Mb), xy = dot(a, Mb);
  float half0 = 0.5 * (xx - yy); thin = sqrt(max(0.5 * (xx + yy) - sqrt(half0 * half0 + xy * xy), 0.0));
  vec4 was = uPrevViewProjNJ * vec4(aAt.xyz, 1.0);
  vec2 moved = (c / uProjInfo.xy - was.xy / max(was.w, 1e-3)) * 0.5 * uSize * uOpen;
  float round_ = sq(uLens * abs(1.0 - uFocus / z) * uSize.y / uOutSize.y) / 16.0 + 0.3;
  xx += round_ + moved.x * moved.x / 12.0; yy += round_ + moved.y * moved.y / 12.0; xy += moved.x * moved.y / 12.0;
  float det = max(xx * yy - xy * xy, 1e-6);
  vInv = vec3(yy, xx, -xy) / det;
  vec2 q = vec2(dot(F, Ma), dot(F, Mb)), slope = vec2(vInv.x * q.x + vInv.z * q.y, vInv.z * q.x + vInv.y * q.y);
  vDepth = vec4(z, slope, 1.0 / sqrt(max(deep - dot(q, slope), 1e-8)));
  float h = 0.5 * (xx - yy), d = sqrt(h * h + xy * xy), m = 0.5 * (xx + yy);
  vec2 e = d < 1e-5 ? vec2(1.0, 0.0) : h > 0.0 ? normalize(vec2(h + d, xy)) : normalize(vec2(xy, d - h));
  vD = 3.0 * (e * position.x * sqrt(m + d) + vec2(-e.y, e.x) * position.y * sqrt(max(m - d, 1e-6)));
  vec2 at = c + vD / k;
  gl_Position = vec4(at / uProjInfo.xy, 0.0, 1.0);
  vec2 off = abs(c / uProjInfo.xy) - 3.0 * sqrt(m + d) / (0.5 * uSize);
  if (max(off.x, off.y) > 1.0) { gl_Position = vec4(2.0, 2.0, 2.0, 1.0); return 0.0; }
  return per * per / (2.0 * PI * sqrt(det));
}
