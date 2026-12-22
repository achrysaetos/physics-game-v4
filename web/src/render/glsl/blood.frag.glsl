// One step of blood on one person: it wells up, runs downhill in the pose of the moment, soaks into cloth and dries.
in vec2 vUv;
layout(location = 0) out vec4 o;    // film (1 = 0.3 mm), stain, dryness, torn
uniform sampler2D uState, uPos, uNrm, uBones;
uniform int uPerson, uWoundCount;
uniform vec4 uWoundA[12];           // rest position, radius
uniform vec4 uWoundB[12];           // mL this step, seed
uniform float uStep;
vec4 at(ivec2 c) { return texelFetch(uState, clamp(c, ivec2(0), textureSize(uState, 0) - 1), 0); }
vec4 posAt(ivec2 c) { return texelFetch(uPos, clamp(c, ivec2(0), textureSize(uPos, 0) - 1), 0); }
void main() {
  ivec2 c = ivec2(gl_FragCoord.xy);
  vec4 P = posAt(c), N = texelFetch(uNrm, c, 0);
  if (P.a < 0.5) { o = vec4(0.0); return; }
  vec4 s = at(c);
  bool skin = N.a > 0.5;
  vec4 r = posAt(c + ivec2(1, 0)), l = posAt(c - ivec2(1, 0)), u = posAt(c + ivec2(0, 1)), d = posAt(c - ivec2(0, 1));
  bool okX = r.a > 0.5 && l.a > 0.5 && distance(r.xyz, l.xyz) < 0.03, okY = u.a > 0.5 && d.a > 0.5 && distance(u.xyz, d.xyz) < 0.03;
  vec3 du = okX ? (r.xyz - l.xyz) * 0.5 : vec3(0.0), dv = okY ? (u.xyz - d.xyz) * 0.5 : vec3(0.0);
  vec4 q = texelFetch(uBones, ivec2(int(P.a - 0.5) * 2, uPerson), 0);
  vec3 down = qrot(vec4(-q.xyz, q.w), vec3(0.0, -1.0, 0.0));
  down -= N.xyz * dot(down, N.xyz);
  float grain = vnoise(P.xyz * 140.0), hold = skin ? 0.10 + 0.14 * grain : 0.45 + 0.35 * grain;
  float film = s.r, texel = 0.5 * (length(du) + length(dv)) + 1e-5, slope = length(down);
  if (okX && okY && slope > 0.05) {
    // Downhill in texels; rivulets wander a little with the skin's grain.
    float a = dot(du, du), b = dot(du, dv), g = dot(dv, dv), det = max(a * g - b * b, 1e-14);
    vec2 t = vec2(dot(down, du), dot(down, dv)), dir = vec2(g * t.x - b * t.y, a * t.y - b * t.x) / det;
    dir = normalize(dir + 1e-9);
    float turn = (vnoise(P.xyz * 60.0 + 9.0) - 0.5) * 1.3; dir = mat2(cos(turn), sin(turn), -sin(turn), cos(turn)) * dir;
    vec4 up = texture(uState, (vec2(c) + 0.5 - dir) / vec2(textureSize(uState, 0)));
    float speed = (skin ? 0.055 : 0.012) * slope, k = min(speed * uStep / texel, 0.5);
    film += k * (max(up.r - hold, 0.0) - max(s.r - hold, 0.0));
  }
  // Surface tension pulls the film together.
  vec4 e = at(c + ivec2(1, 0)), w = at(c - ivec2(1, 0)), n = at(c + ivec2(0, 1)), z = at(c - ivec2(0, 1));
  float around = 0.25 * (e.r * float(okX) + w.r * float(okX) + n.r * float(okY) + z.r * float(okY));
  film += (skin ? 0.04 : 0.10) * (around - film) * step(0.05, around);
  float stain = s.g, torn = s.a;
  for (int i = 0; i < uWoundCount; i++) {
    vec3 at3 = P.xyz - uWoundA[i].xyz; float R = uWoundA[i].w, dist = length(at3);
    float spread = R * 0.9 + 0.003;
    film += uWoundB[i].x * 1e-6 / 3e-4 / (PI * spread * spread) * exp(-sq(dist / spread));
    float edge = R * (0.8 + 0.5 * vnoise(P.xyz * 900.0 + uWoundB[i].y * 40.0));
    torn = max(torn, 1.0 - smoothstep(edge * 0.8, edge, dist));
  }
  if (!skin) {
    float take = min(film * 0.9 * uStep, film);
    stain += take * 0.8; film -= take * 0.55;
    float near = 0.25 * (e.g + w.g + n.g + z.g);
    stain += saturate(near - stain) * smoothstep(0.22 + 0.4 * grain, 0.75, near) * min(uStep * 5.0, 0.7);
  } else stain = max(stain, min(film * 1.4, 0.75));
  float wet = step(0.02, film + stain);
  float dry = s.b + wet * uStep / (60.0 + 260.0 * saturate(film)) * (1.0 - s.b);
  if (film > s.r + 0.002) dry *= 0.9;
  o = vec4(clamp(film, 0.0, 6.0), saturate(stain), saturate(dry), torn);
}
