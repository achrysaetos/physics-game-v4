flat in int vRow;
layout(location = 0) out vec4 o;
uniform sampler2D uCapsules, gDepth, gNormal, gMotion;
void main() {
  vec2 uv = gl_FragCoord.xy * 2.0 * uRes.zw;
  float d = textureLod(gDepth, uv, 0.0).r;
  if (d >= 1.0) discard;
  vec4 c0 = texelFetch(uCapsules, ivec2(0, vRow), 0), c1 = texelFetch(uCapsules, ivec2(1, vRow), 0);
  vec3 p = worldAt(uv, d);
  vec3 far = abs(p - c0.xyz) / c0.w;
  if (max(far.x, max(far.y, far.z)) > 1.0) discard;
  vec2 id = textureLod(gMotion, uv, 0.0).zw;
  float kind = mod(id.x, 16.0), index = id.y + floor(id.x / 16.0) * 2048.0;
  if (kind == c1.y && (kind == 2.0 ? floor(index / 32.0) : index) == c1.z) discard;
  vec3 n = octDecode(textureLod(gNormal, uv, 0.0).xy);
  vec4 key = giDirection(uGi, p + n * 0.1);
  // The bright side of the room, but never from below the surface.
  vec3 l = normalize(key.xyz + n * 0.35);
  float open = 1.0, keyed = 1.0;
  int count = int(c1.x);
  for (int i = 0; i < count; i++) {
    vec4 a = texelFetch(uCapsules, ivec2(2 + i * 2, vRow), 0), b = texelFetch(uCapsules, ivec2(3 + i * 2, vRow), 0);
    vec3 ab = b.xyz - a.xyz, ap = p - a.xyz; float L2 = max(dot(ab, ab), 1e-6);
    float t = saturate(dot(ap, ab) / L2);
    vec3 to = a.xyz + ab * t - p; float r = mix(a.w, b.w, t), D = length(to), h = max(D / r, 1.0);
    // Sphere against the hemisphere, stretched along the capsule.
    float stretch = 1.0 + 0.6 * saturate(sqrt(L2) / (D + r) - 0.2);
    open *= 1.0 - saturate(saturate(dot(n, to / D) + 0.25 / h) / (h * h) * stretch) * 0.9;
    // Cone toward the light against the capsule.
    float lab = dot(l, ab), lap = dot(l, ap), aab = dot(ab, ap), den = L2 - lab * lab;
    float s = den > 1e-6 ? saturate((aab - lap * lab) / den) : 0.0;
    float along = max(dot(a.xyz + ab * s - p, l), 0.0);
    vec3 q = a.xyz + ab * s; float rs = mix(a.w, b.w, s), miss = length(q - (p + l * along)), dist = max(length(q - p), rs);
    float cone = 0.62 * dist;       // tangent of the soft light's half-angle
    float cover = smoothstep(cone + rs, abs(cone - rs) * 0.6, miss) * min(1.0, sq(rs / cone) * 1.5);
    keyed *= 1.0 - cover * step(0.001, along) * 0.85;
  }
  float fade = smoothstep(1.0, 0.7, max(far.x, max(far.y, far.z)));
  float v = mix(open, open * keyed, key.w);
#ifdef OUTSIDE
  // Under an open sky light comes in from every side, and limbs that lie over one another do not shade twice.
  if (outdoors(p)) v = pow(v, 0.65);
#endif
  o = vec4(mix(1.0, max(v, 0.06), fade));
}
