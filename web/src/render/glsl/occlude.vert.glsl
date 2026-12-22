// One box a body: every pixel it covers asks how much of the soft light the body takes away.
in vec3 position;
uniform sampler2D uCapsules;   // row a body: centre, reach | count, object kind, index | then a.xyz ra, b.xyz rb
flat out int vRow;
void main() {
  vRow = gl_InstanceID;
  vec4 c = texelFetch(uCapsules, ivec2(0, vRow), 0);
  gl_Position = uViewProj * vec4(c.xyz + position * c.w, 1.0);
}
