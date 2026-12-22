flat in vec3 vLight;
layout(location = 0) out vec4 o;
void main() { o = vec4(vLight * splat(), 0.0); }
