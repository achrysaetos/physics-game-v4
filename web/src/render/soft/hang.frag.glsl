// One texel a drawn vertex: how the soft thing it belongs to carries it, from the nodes it hangs on.
uniform highp usampler2D uHang;    // two texels a vertex: eight times node | weight << 16
uniform highp usampler2D uNodes;   // one texel a node, 2048 a row: eight 16-bit fractions
uniform highp isampler2D uRows;    // one texel a row of the result: row in uHang, person or -1, first node, vertices in the row
layout(location = 0) out vec4 oOffset;
layout(location = 1) out vec4 oTurn;
const float REACH = 0.5;

void main() {
  ivec2 at = ivec2(gl_FragCoord.xy);
  ivec4 row = texelFetch(uRows, ivec2(at.y, 0), 0);
  if (row.y < 0 || at.x >= row.w) discard;
  vec4 a = vec4(0.0), b = vec4(0.0);
  for (int k = 0; k < 2; k++) {
    uvec4 hang = texelFetch(uHang, ivec2((at.x & 1023) * 2 + k, row.x + (at.x >> 10)), 0);
    for (int i = 0; i < 4; i++) {
      float w = float(hang[i] >> 16) / 255.0;
      if (w == 0.0) continue;
      int node = row.z + int(hang[i] & 0xffffu);
      uvec4 n = texelFetch(uNodes, ivec2(node & 2047, node >> 11), 0);
      a += w * vec4(unpackSnorm2x16(n.x), unpackSnorm2x16(n.y));
      b += w * vec4(unpackSnorm2x16(n.z), unpackSnorm2x16(n.w));
    }
  }
  oOffset = vec4(a.xyz * REACH, a.w);
  oTurn = b;
}
