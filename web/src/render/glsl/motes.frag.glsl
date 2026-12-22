in vec2 vQ;
flat in vec3 vL;
layout(location = 0) out vec4 o;
void main() { float d = dot(vQ, vQ); o = vec4(eased(vL, 1.0, 2.5) * exp(-3.5 * d) * smoothstep(1.0, 0.7, d), 0.0); }
