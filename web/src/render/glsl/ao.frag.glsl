// Ground-truth ambient occlusion (Jimenez 2016) at half resolution, two slices a frame.
in vec2 vUv;
layout(location = 0) out vec4 oAo;   // visibility, linear depth
uniform sampler2D gDepth, gNormal;
uniform float uRadius;
vec3 viewPos(vec2 uv) {
  float z = linearDepth(textureLod(gDepth, uv, 0.0).r);
  return vec3((uv * 2.0 - 1.0) * uProjInfo.xy * z, -z);
}
float acosFast(float x) { float r = -0.156583 * abs(x) + 1.5707963; r *= sqrt(1.0 - abs(x)); return x >= 0.0 ? r : PI - r; }
void main() {
  vec2 uv = (floor(vUv * uRes.xy) + 0.5) * uRes.zw;
  float d = textureLod(gDepth, uv, 0.0).r;
  if (d >= 1.0) { oAo = vec4(1.0, 1e4, 0.0, 0.0); return; }
  vec3 p = viewPos(uv), v = normalize(-p);
  vec3 n = mat3(uView) * octDecode(textureLod(gNormal, uv, 0.0).xy);
  p += n * 0.002;
  float rpx = uRadius / (-p.z * uProjInfo.y) * 0.5 * uRes.y;
  if (rpx < 1.5) { oAo = vec4(1.0, -p.z, 0.0, 0.0); return; }
  rpx = min(rpx, 160.0);
  float n1 = ign(gl_FragCoord.xy, uFrame), n2 = ign(gl_FragCoord.yx + 31.7, uFrame);
  float vis = 0.0;
  const int SLICES = 2, STEPS = 6;
  for (int s = 0; s < SLICES; s++) {
    float phi = (float(s) + n1) * PI / float(SLICES);
    vec2 w = vec2(cos(phi), sin(phi));
    vec3 dir = vec3(w, 0.0), ortho = dir - dot(dir, v) * v, axis = normalize(cross(ortho, v));
    vec3 pn = n - axis * dot(n, axis);
    float pl = length(pn), sgn = sign(dot(ortho, pn)), cosN = saturate(dot(pn, v) / max(pl, 1e-5));
    float gamma = sgn * acosFast(cosN);
    float h[2]; h[0] = cos(gamma + 0.5 * PI); h[1] = cos(gamma - 0.5 * PI);
    float low[2] = float[2](h[0], h[1]);
    for (int k = 0; k < 2; k++) {
      float side = k == 0 ? 1.0 : -1.0;
      // k = 0 walks along +w, whose horizon is bounded by gamma + 90 degrees.
      for (int i = 0; i < STEPS; i++) {
        float t = (float(i) + n2) / float(STEPS); t = t * t + 0.8 / rpx;
        vec2 at = uv + side * w * t * rpx * uRes.zw;
        if (any(lessThan(at, vec2(0.0))) || any(greaterThan(at, vec2(1.0)))) break;
        vec3 q = viewPos((floor(at * uRes.xy) + 0.5) * uRes.zw) - p;
        float len = length(q), c = dot(q, v) / max(len, 1e-5);
        float fade = saturate(1.6 - 1.6 * len / uRadius);
        // Thin things must not cast the shade of a wall.
        c = mix(low[k], c, fade);
        h[k] = max(h[k], c);
      }
    }
    float h1 = acosFast(clamp(h[0], -1.0, 1.0)), h2 = -acosFast(clamp(h[1], -1.0, 1.0));
    h1 = gamma + min(h1 - gamma, 0.5 * PI); h2 = gamma + max(h2 - gamma, -0.5 * PI);
    float sg = sin(gamma);
    vis += pl * 0.25 * ((cosN + 2.0 * h1 * sg - cos(2.0 * h1 - gamma)) + (cosN + 2.0 * h2 * sg - cos(2.0 * h2 - gamma)));
  }
  oAo = vec4(saturate(vis / float(SLICES)), -p.z, 0.0, 0.0);
}
