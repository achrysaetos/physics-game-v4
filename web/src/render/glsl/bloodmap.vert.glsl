in vec3 position; in vec3 normal; in vec4 skinIndex; in vec4 skinWeight;
uniform int uPerson, uWhich;
out vec3 vRest; out vec3 vN; out vec2 vAt; flat out int vBone; flat out int vSeg;
const int HELPS[8] = int[8](7, 8, 14, 15, 11, 12, 18, 19);
void main() {
  Wound w = woundAt(uPerson, uWhich);
  int k = 0; for (int i = 1; i < 4; i++) if (skinWeight[i] > skinWeight[k]) k = i;
  int b = int(skinIndex[k] + 0.5);
  vBone = b; vSeg = b < 22 ? b : b < 37 ? 9 : b < 52 ? 13 : b < 54 ? 5 : HELPS[b - 54];
  vRest = position; vN = normal; vAt = unroll(w, position);
  // What lies outermost is what the blood is on.
  vec3 d = position - w.c; d -= w.up * dot(d, w.up);
  float far = w.limb > 0.0 ? length(d + w.out_ * w.limb) : dot(d, w.out_) + 0.25;
  gl_Position = vec4(vAt / PATCH_HALF, 1.0 - 4.0 * clamp(far, 0.0, 0.5), 1.0);
}
