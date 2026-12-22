// The world round the shop. Only compiled in when a place beside the shop is open, right after globals.glsl.
uniform float uOut;             // 1 while the picture is about something outdoors, 0 while it is about the shop
uniform vec4 uHouseLo[10];      // box of each house, the shop with what stands on it first
uniform vec4 uHouseHi[10];      // w: up to what height it stands in this picture
uniform int uHouses;
uniform sampler2D uSkyline;     // the sky all round, the sun's azimuth in the middle: what is above SKY_SPLIT covers the most part of it, coarsely
uniform vec2 uSkylineBand;      // degrees of elevation of the finer part, the same twice where there is no picture
#define SKY_SPLIT 0.2
#define CLASS_FAR 8     // a picture of a house, with its light in it

/** Out of the shop's box, walls and glass left to whichever side is nearer. */
bool outdoors(vec3 p) { vec2 h = 0.5 * uRoom.xz + 0.12; return p.x < -h.x || p.x > h.x || abs(p.z) > h.y || p.y > uRoom.y + 0.1; }

/** What a rough surface throws back when light grazes it, against the smooth one that the formula has in mind: its bumps shade one another. After the
 * tables for dry roads, where a lamp as low as this sun looks some seven times as bright ahead as from above, not twenty. */
float grazed(vec3 p, float rough) { return outdoors(p) ? mix(1.0, 0.3, smoothstep(0.45, 0.85, rough)) : 1.0; }

/** While the picture is about the shop, the street is only there to be seen through its windows. */
bool behindWalls(vec3 p) {
  float x = -0.5 * uRoom.x, t = (x - uCam.x) / (p.x - uCam.x);
  vec3 q = mix(uCam, p, t);
  return t < 0.0 || t > 1.0 || abs(q.z) > 0.5 * uRoom.z || q.y < 0.0 || q.y > uRoom.y;
}
/** In a picture about the shop: not in it, not stuck to its front, and not to be seen through its windows either. */
bool astray(vec3 p) {
  vec2 h = 0.5 * uRoom.xz;
  return uOut < 0.5 && (p.x < -h.x - 0.7 || p.x > h.x + 0.35 || abs(p.z) > h.y + 0.35 || p.y > uRoom.y + 0.5) && behindWalls(p);
}
/** Stuck to a wall or a house that this picture leaves out. */
bool unwalled(vec3 p) {
  if (uOut > 0.5) {
    for (int i = 0; i < uHouses; i++) if (p.y > uHouseHi[i].w && all(greaterThan(p.xz, uHouseLo[i].xz - 0.03)) && all(lessThan(p.xz, uHouseHi[i].xz + 0.03))) return true;
    return false;
  }
  vec2 h = 0.5 * uRoom.xz;
  if (p.x < -h.x - 0.7 || p.x > h.x + 0.5 || abs(p.z) > h.y + 0.5) return astray(p);
  return shopUnwalled(p);
}
