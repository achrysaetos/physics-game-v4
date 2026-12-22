// Out of the temporal filter's range, with the blur circle of a real lens in alpha (output pixels, negative in front).
in vec2 vUv;
layout(location = 0) out vec4 o;
uniform sampler2D uHistory, gDepth;
uniform float uLens, uFocus;
void main() {
  float d = textureLod(gDepth, vUv, 0.0).r;
  float z = d < 1.0 ? linearDepth(d) : uProjInfo.w;
  o = vec4(unsquash(texelFetch(uHistory, ivec2(gl_FragCoord.xy), 0).rgb), clamp(uLens * (1.0 - uFocus / z), -40.0, 40.0));
}
