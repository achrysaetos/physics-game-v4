flat in vec4 vLight;
layout(location = 0) out vec4 o;     // premultiplied light, opacity
void main() { float a = 1.0 - exp(-vLight.a * splat()); o = vec4(vLight.rgb * a, a); }
