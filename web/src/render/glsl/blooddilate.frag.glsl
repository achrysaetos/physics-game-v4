in vec2 vUv;
layout(location = 0) out vec4 oPos; layout(location = 1) out vec4 oNormal;
uniform sampler2D uPos, uNrm;
void main() {
  ivec2 c = ivec2(gl_FragCoord.xy), hi = textureSize(uPos, 0) - 1;
  oPos = texelFetch(uPos, c, 0); oNormal = texelFetch(uNrm, c, 0);
  for (int r = 1; r <= 2 && oPos.a < 0.5; r++) for (int k = 0; k < 8 && oPos.a < 0.5; k++) {
    ivec2 o = ivec2[8](ivec2(1,0), ivec2(-1,0), ivec2(0,1), ivec2(0,-1), ivec2(1,1), ivec2(-1,1), ivec2(1,-1), ivec2(-1,-1))[k] * r, q = clamp(c + o, ivec2(0), hi);
    vec4 p = texelFetch(uPos, q, 0); if (p.a > 0.5) { oPos = p; oNormal = texelFetch(uNrm, q, 0); }
  }
}
