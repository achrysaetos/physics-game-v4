in vec2 vD;
flat in vec3 vInv;
flat in vec4 vDepth;
uniform sampler2D gDepth;
uniform vec2 uSize;
/** Share of the blob's middle that this pixel gets: less toward the rim, and only what floats in front of the room. */
float splat() {
  float e = vInv.x * vD.x * vD.x + vInv.y * vD.y * vD.y + 2.0 * vInv.z * vD.x * vD.y;
  if (e > 9.0) discard;
  float z = linearDepth(textureLod(gDepth, gl_FragCoord.xy / uSize, 0.0).r);
  return (exp(-0.5 * e) - 0.0111) / (1.0 + exp(-1.7 * (z - vDepth.x - dot(vDepth.yz, vD)) * vDepth.w));
}
