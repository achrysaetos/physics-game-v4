layout(location = 0) out vec4 o;
uniform sampler2D uSource;
void main() { o = texelFetch(uSource, ivec2(gl_FragCoord.xy), 0); }
