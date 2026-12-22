in vec2 vUv; layout(location = 0) out vec4 o;
uniform sampler2D uSource;
void main() { o = vec4(log2(max(luma(textureLod(uSource, vUv, 0.0).rgb), 1e-4))); }
