in vec3 position;
in vec3 normal;
#ifdef HAS_UV
in vec2 uv;
#endif
#ifdef LIGHTMAP
in vec2 uv1;
#ifdef LAYERED
in vec3 farLight;            // where the face round the corner has its baked light, and its share
out vec3 vFarLight;
#endif
#endif
#ifdef HAS_COLOR
in vec4 color;
out vec4 vColor;
#endif
#ifdef LAYERED
in vec2 aLayer;              // LAYER, coverage
in vec4 aSky;                // the way light gets in, as long as the share that does; depth below the face, 51 mm at 1
out vec4 vSky;
flat out int vLayer;
flat out vec4 vTurn;         // local to world
out float vAmount;
#endif
#ifdef PANE_LIGHT
in vec3 home;                // where this point of a shard was in its pane, room space
out vec3 vHome;
#endif
uniform mat4 modelMatrix;
#ifdef CAP
in vec2 aSpan;               // bottom and top of the sliced solid
uniform vec4 uCut, uCutWith;
#endif

#ifdef INSTANCED
uniform sampler2D uPoses;    // 4 texels: pos id | quat | prev pos, extra | prev quat
uniform int uBase;
#ifdef SLOTTED
in float aSlot;
#endif
#ifdef SPRING
in vec3 aSqueeze;            // to the fully squeezed shape
#endif
vec4 poseTexel(int i) { return texelFetch(uPoses, ivec2(i & 1023, i >> 10), 0); }
#endif
#ifdef SKINNED
in vec4 skinIndex;
in vec4 skinWeight;
uniform sampler2D uBones;    // one row a person: quat, offset for now, then for the last frame
uniform int uPerson;
// Contract segment of every bone past the 22: fingers, eyes, then the helper joints.
const int HELPS[8] = int[8](7, 8, 14, 15, 11, 12, 18, 19);
int segmentOf(int b) { return b < 22 ? b : b < 37 ? 9 : b < 52 ? 13 : b < 54 ? 5 : HELPS[b - 54]; }
vec3 bonePoint(int b, vec3 p, bool prev) {
  int x = b * 2 + (prev ? 128 : 0);
  vec4 o = texelFetch(uBones, ivec2(x + 1, uPerson), 0);
  // Breath swells the front of the trunk and a little of its sides. The back lies on the spine.
  if (o.w != 0.0) p += o.w * vec3(1.5 * p.x, 0.0, smoothstep(-0.06, 0.10, p.z));
  return qrot(texelFetch(uBones, ivec2(x, uPerson), 0), p) + o.xyz;
}
#ifdef MORPH
uniform sampler2D uMorph;    // rows: target, offsets and how far skin creases, then normal offsets; columns wrap at 2048
uniform float uMorphWeight[8];
uniform int uMorphRows;
#endif
#ifdef FOLDS
uniform sampler2D uFolds;    // like uMorph: offsets of eight targets, then their normal offsets
uniform float uFoldWeight[16];
uniform int uFoldRows;
#endif
#ifdef OVER
const float INNER = 0.025;   // m that the inner side of cloth gives way to an outer one
uniform vec3 uOver[2];     // m that it is drawn nearer to the eye, and between which places at rest that sets in
uniform vec3 uAlong;       // the way those places are counted, on both sides of the body alike
#endif
#ifdef SOFT
uniform sampler2D uSoft, uSoftTurn, uSoftWas;    // where the simulated cloth or flesh has carried every vertex, in rest space
uniform int uSoftRow;
uniform float uSoftOn;
#ifndef SHADOW
out vec2 vCrease;            // how much the cloth is pushed together, times cosine and sine of twice the way it is
#endif
// The direction in a surface that creases are counted from, the same rule as `along` in sim/src/soft/cage.rs.
vec3 along(vec3 n) { return normalize(vec3(0.0, 1.0, 0.0) - n * n.y + vec3(1e-5)); }
#endif
#endif
uniform int uKind;           // object kind for picking
uniform int uIndex;

#if !defined(SHADOW) || defined(MARKS_BODY)
out vec3 vLocal;
out vec3 vNormalLocal;
#endif
#ifndef SHADOW
out vec3 vPos;
out vec3 vNormal;
out vec2 vUv;
out vec2 vUv1;
out vec4 vClip;
out vec4 vPrevClip;
flat out ivec2 vId;
flat out vec4 vExtra;
#ifdef MORPH
out float vWrinkle;
#endif
#ifdef BLOOD
out vec3 vRest;
out vec3 vNormalRest;
#endif
#else
out vec2 vUv;
out vec3 vPos;
out vec3 vNormal;
uniform mat4 uShadowViewProj;
uniform float uShadowBias;
uniform vec3 uShadowDir;
flat out vec4 vExtra;
#endif

void main() {
  vec3 p = position, n = normal;
#ifdef CAP
  bool upright = normal.y < 0.5; float top = min(uCut.w, uCutWith.w);
  p.y = upright ? mix(aSpan.x, min(top, aSpan.y), position.y) : top;
  if (top <= aSpan.x || (!upright && top >= aSpan.y)) { gl_Position = vec4(2.0, 2.0, 2.0, 1.0); return; }
#endif
  vec3 world, prev, wn;
  ivec2 id = ivec2(uKind, uIndex);
  vec4 extra = vec4(0.0);
#if defined(INSTANCED)
  #ifdef SLOTTED
  int i = (uBase + int(aSlot)) * 4;
  #else
  int i = (uBase + gl_InstanceID) * 4;
  #endif
  vec4 a = poseTexel(i), q = poseTexel(i + 1), c = poseTexel(i + 2), d = poseTexel(i + 3);
  id.y = int(a.w); extra.x = c.w;
  #ifdef SPRING
  p += aSqueeze * c.w;
  #endif
  world = qrot(q, p) + a.xyz; wn = qrot(q, n); prev = qrot(d, p) + c.xyz;
  #ifdef LAYERED
  vLayer = int(aLayer.x + 0.5); vAmount = aLayer.y; vTurn = q; vSky = vec4(aSky.xyz * (255.0 / 127.0) - 1.0, aSky.w * 0.051);
  #ifndef SHADOW
  // Cracks and smears lie a hair above the face. Far away that hair is finer than the depth buffer.
  vec3 lift = (uCam - world) * 3e-5; world += lift; prev += lift;
  #endif
  #endif
#elif defined(SKINNED)
  #ifdef MORPH
  float wrinkle = 0.0;
  for (int k = 0; k < 8; k++) if (uMorphWeight[k] != 0.0) {
    ivec2 at = ivec2(gl_VertexID & 2047, (gl_VertexID >> 11) + k * uMorphRows);
    vec4 move = texelFetch(uMorph, at, 0);
    p += uMorphWeight[k] * move.xyz; wrinkle = max(wrinkle, uMorphWeight[k] * move.w);
    n += uMorphWeight[k] * texelFetch(uMorph, at + ivec2(0, 8 * uMorphRows), 0).xyz;
  }
  #ifndef SHADOW
  vWrinkle = min(wrinkle, 1.2);
  #endif
  #endif
  #ifdef FOLDS
  float left = smoothstep(-0.03, 0.03, position.x);
  for (int k = 0; k < 8; k++) {
    float w = mix(uFoldWeight[k + 8], uFoldWeight[k], left);
    if (w == 0.0) continue;
    ivec2 at = ivec2(gl_VertexID & 2047, (gl_VertexID >> 11) + k * uFoldRows);
    p += w * texelFetch(uFolds, at, 0).xyz;
    n += w * texelFetch(uFolds, at + ivec2(0, 8 * uFoldRows), 0).xyz;
  }
  #endif
  vec3 before = p;
  #ifdef SOFT
  if (uSoftOn > 0.0) {
    ivec2 at = ivec2(gl_VertexID & 2047, (gl_VertexID >> 11) + uSoftRow);
    vec4 soft = texelFetch(uSoft, at, 0), turning = texelFetch(uSoftTurn, at, 0);
    vec3 turn = turning.xyz, lay = n;
    p += soft.xyz;
    before += texelFetch(uSoftWas, at, 0).xyz;
    vec4 q = vec4(turn, sqrt(max(1.0 - dot(turn, turn), 0.0)));
    n = qrot(q, n);
  #ifndef SHADOW
    // The way is told against the cloth as it lay and has to be told against it as it lies.
    float way = 0.5 * atan(turning.w, soft.w + 1e-9);
    lay = normalize(lay);
    vec3 from = along(lay), across = qrot(q, cos(way) * from + sin(way) * cross(lay, from)), to = along(normalize(n));
    way = 2.0 * atan(dot(across, cross(normalize(n), to)), dot(across, to));
    vCrease = length(vec2(soft.w, turning.w)) * vec2(cos(way), sin(way));
  } else {
    vCrease = vec2(0.0);
  #endif
  }
  #endif
  world = vec3(0.0); wn = vec3(0.0); prev = vec3(0.0);
  float best = -1.0; int seg = 0;
  for (int k = 0; k < 4; k++) {
    float w = skinWeight[k]; if (w <= 0.0) continue;
    int b = int(skinIndex[k] + 0.5);
    world += w * bonePoint(b, p, false);
    prev += w * bonePoint(b, before, true);
    wn += w * qrot(texelFetch(uBones, ivec2(b * 2, uPerson), 0), n);
    if (w > best) { best = w; seg = b; }
  }
  id = ivec2(2, uPerson * 32 + segmentOf(seg));
  extra.x = float(seg); extra.y = float(segmentOf(seg));
#else
  world = (modelMatrix * vec4(p, 1.0)).xyz; wn = mat3(modelMatrix) * n; prev = world;
#endif

#ifdef HAS_COLOR
  vColor = color;
#endif
#ifdef HAS_UV
  vUv = uv;
#else
  vUv = vec2(0.0);
#endif
  vExtra = extra;
#ifdef PANE_LIGHT
  vHome = home;
#endif
#if defined(BLOOD) && !defined(SHADOW)
  vRest = position; vNormalRest = normal;
#endif
  vPos = world;
  vNormal = wn;
#if !defined(SHADOW) || defined(MARKS_BODY)
  vLocal = p; vNormalLocal = n;
#endif
#ifdef SHADOW
  #if defined(OVER) && defined(TWO_SIDED) && !defined(CUBE)
  // Where cloth is folded through itself, its inner side casts no shadow on the outer one close behind.
  vec3 sun = -normalize(vec3(uShadowViewProj[0][2], uShadowViewProj[1][2], uShadowViewProj[2][2]));
  world -= sun * INNER * (1.0 - smoothstep(-0.3, 0.0, dot(normalize(wn), sun)));
  #endif
  gl_Position = uShadowViewProj * vec4(world, 1.0);
#else
  #ifdef LIGHTMAP
  vUv1 = uv1;
  #ifdef LAYERED
  vFarLight = farLight;
  #endif
  #else
  vUv1 = vec2(0.0);
  #endif
  vId = id;
  vClip = uViewProjNJ * vec4(world, 1.0);
  vPrevClip = uPrevViewProjNJ * vec4(prev, 1.0);
  gl_Position = uViewProj * vec4(world, 1.0);
  #ifdef OVER
  // Cloth stays in front of what it is worn over, also where their coarse cages let the two meet. Its inner side gives way to an
  // outer one close behind: where a sharp bend folds cloth through itself, no slit shows.
  vec3 eye = normalize(uCam - world);
  float over = 0.0, at = dot(vec3(abs(position.x), position.yz), uAlong);
  #ifdef TWO_SIDED
  over = -INNER * (1.0 - smoothstep(-0.3, 0.0, dot(normalize(wn), eye)));
  #endif
  for (int k = 0; k < 2; k++) over += uOver[k].x * clamp((at - uOver[k].y) / (uOver[k].z - uOver[k].y), 0.0, 1.0);
  vec4 nearer = uViewProj * vec4(world + eye * over, 1.0);
  gl_Position.z = nearer.z / nearer.w * gl_Position.w;
  #endif
#endif
}
