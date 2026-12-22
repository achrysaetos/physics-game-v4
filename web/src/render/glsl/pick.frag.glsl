in vec2 vUv;
layout(location = 0) out vec4 o;   // texel 0: point, kind; texel 1: normal, index
uniform sampler2D gDepth, gNormal, gMotion;
uniform vec2 uAt;
void main() {
  ivec2 px = ivec2(uAt * uRes.xy);
  float d = texelFetch(gDepth, px, 0).r;
  vec4 m = texelFetch(gMotion, px, 0);
  if (gl_FragCoord.x < 1.0) o = d < 1.0 ? vec4(worldAt((vec2(px) + 0.5) * uRes.zw, d), mod(m.z, 16.0)) : vec4(0.0, 0.0, 0.0, -1.0);
  else o = vec4(octDecode(texelFetch(gNormal, px, 0).xy), m.w + floor(m.z / 16.0) * 2048.0);
}
