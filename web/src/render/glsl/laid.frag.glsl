uniform sampler2D uStill;
layout(location = 0) out vec4 o;
void main() { o = vec4(0.0); gl_FragDepth = texelFetch(uStill, ivec2(gl_FragCoord.xy), 0).r; }
