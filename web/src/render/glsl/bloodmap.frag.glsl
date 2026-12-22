in vec3 vRest; in vec3 vN; in vec2 vAt; flat in int vBone; flat in int vSeg;
out vec4 o;                  // bone, 1 for cloth and 2 for skin
uniform int uPerson, uWhich;
uniform float uSkin;
void main() {
  Wound w = woundAt(uPerson, uWhich);
  // Triangles across the seam at the back of a limb would cover the whole patch.
  if (!reaches(w, vSeg) || distance(unroll(w, vRest), vAt) > 0.01 || (w.limb == 0.0 && dot(vN, w.out_) < -0.05)) discard;
  o = vec4(float(vBone), 1.0 + uSkin, 0.0, 1.0);
}
