// How much of the sun's disc each pixel sees, before its noise is filtered away.
layout(location = 0) out vec4 oSun;       // visibility, width of the soft edge in pixels / 16
uniform sampler2D gAlbedo, gNormal;
float contactShadow(vec3 p, vec3 n, float jitter) {
  // The last few centimetres that the shadow map's bias loses.
  float dist = 0.045, nv = max(dot(n, normalize(uCam - p)), 0.08);
  float px = length(uCam - p) * 2.0 * uProjInfo.y * uRes.w;
  float slack = 0.0006 + px * sqrt(1.0 - nv * nv) / nv;   // depth the face itself gains across a pixel
  if (slack > 0.02) return 1.0;
  vec4 a = uViewProj * vec4(p + n * 0.0015, 1.0), b = uViewProj * vec4(p + n * 0.0015 + uSunDir * dist, 1.0);
  vec3 A = a.xyz / a.w, B = b.xyz / b.w;
  for (int i = 0; i < 8; i++) {
    vec3 c = mix(A, B, (float(i) + jitter) / 8.0);
    float z = textureLod(gDepth, c.xy * 0.5 + 0.5, 0.0).r;
    float gap = linearDepth(c.z * 0.5 + 0.5) - linearDepth(z);
    if (gap > slack && gap < 0.03) return 0.0;
  }
  return 1.0;
}

void main() {
  ivec2 px = ivec2(gl_FragCoord.xy);
  float depth = texelFetch(gDepth, px, 0).r;
  oSun = vec4(0.0);
  if (depth >= 1.0) return;
  int cls = int(texelFetch(gAlbedo, px, 0).a * 255.0 + 0.5);
  vec3 p = worldAt(vUv, depth), n = octDecode(texelFetch(gNormal, px, 0).xy);
  float nl = dot(n, uSunDir);
  bool wraps = cls == CLASS_SKIN || cls == CLASS_HAIR;
  if (nl <= (wraps ? -0.4 : cls == CLASS_CLOTH ? -3.0 * CLOTH_WRAP : 0.0)) return;
  vec3 face = faceNormal(p, depth, n);
  // People are smooth shapes made of flat pieces: near the edge of the light the pieces must not shade each other.
  bool person = wraps || cls == CLASS_CLOTH; float graze = 1.0 - smoothstep(0.10, 0.60, nl);
  // A piece lies up to 3 mm inside the curve it stands for, and turns from the light well before the curve does.
  if (person) p += (n * (uSunScale.w * 1.5 + 0.003) + uSunDir * 0.004) * graze;
  // Light sinks a finger deep into hair, so one strip does not cut the light off the next.
  bool hair = cls == CLASS_HAIR;
  if (hair) p += (n + uSunDir) * 0.013;
  // Skin blurs an edge by itself, red the most.
  vec2 s = sunSoft(p, person ? normalize(n + uSunDir * (wraps ? 1.0 : graze)) : face, gl_FragCoord.xy, uEffort.z, cls == CLASS_SKIN ? SKIN_BLUR : 0.0);
  if (s.x > 0.0) s.x *= mix(contactShadow(p, face, ign(gl_FragCoord.xy, uFrame)), 1.0, hair ? 1.0 : person ? graze : 0.0);
  float perM = uRes.y / (2.0 * uProjInfo.y * dot(p - uCam, uCamFwd));
  oSun = vec4(s.x, saturate(max(s.y, 0.003) * perM / 16.0), 0.0, 1.0);
}
