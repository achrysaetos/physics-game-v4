// Wounds of each person, and the patch of body round each one, unrolled flat so that blood can spread and run over it.
#define PATCH_HALF 0.24      // m
#define PATCH_GRID 4
#define PATCH_TEXELS 192
#define WOUNDS_MOST 12
uniform sampler2D uWounds;   // a row a person: how many, then for each: centre, hole radius | up, radius of the limb or 0 | way out, stretch | patch, seed, kind, segment
struct Wound { vec3 c, up, out_; float hole, limb, stretch; int patch_; float seed; int kind, seg; };
int woundCount(int person) { return int(texelFetch(uWounds, ivec2(0, person), 0).x); }
Wound woundAt(int person, int i) {
  vec4 a = texelFetch(uWounds, ivec2(1 + i * 4, person), 0), b = texelFetch(uWounds, ivec2(2 + i * 4, person), 0), c = texelFetch(uWounds, ivec2(3 + i * 4, person), 0), d = texelFetch(uWounds, ivec2(4 + i * 4, person), 0);
  return Wound(a.xyz, b.xyz, c.xyz, a.w, b.w, c.w, int(d.x), d.y, int(d.z), int(d.w));
}
int limbOf(int seg) { return seg < 7 || seg == 10 ? 0 : seg < 10 ? 1 : seg < 14 ? 2 : seg < 18 ? 3 : 4; }
/** Whether blood from this wound can get onto that segment. In rest pose other limbs may lie in the same place of the patch. */
bool reaches(Wound w, int seg) {
  int a = limbOf(w.seg), b = limbOf(seg);
  if (a == b) return true;
  // From the shoulders over into the sleeves and back, and from the belly down the legs and back.
  if (a == 0) return b < 3 ? seg == (b == 1 ? 7 : 11) && w.seg > 1 : true;
  return b == 0 && (a < 3 ? w.seg == (a == 1 ? 7 : 11) && (seg == 2 || seg == 3 || seg == (a == 1 ? 6 : 10)) : seg < 2);
}
/** Metres along the surface from the wound: round the limb, and up it. */
vec2 unroll(Wound w, vec3 p) {
  vec3 d = p - w.c, side = cross(w.up, w.out_);
  float x = dot(d, side);
  return vec2(w.limb > 0.0 ? atan(x, dot(d, w.out_) + w.limb) * w.limb * w.stretch : x, dot(d, w.up));
}
