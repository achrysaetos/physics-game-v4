in vec3 position;
in vec3 aPos;
in vec4 aQuat;
in vec4 aBox;     // centre in the pane, half size, with a margin of one die
in vec4 aDice;    // strike u, v, pitch, seed
in vec4 aShape;   // half thickness, first outline texel, corners, 0
out vec3 vWorld;
out vec3 vLocal;
flat out vec4 vQuat;
flat out vec3 vEye;
flat out vec4 vBox;
flat out vec4 vDice;
flat out vec4 vShape;
#ifdef SUN_MAP
uniform mat4 uShadowViewProj;
uniform vec3 uSunDir;
#endif
void main() {
  vBox = aBox; vDice = aDice; vShape = aShape; vQuat = vec4(-aQuat.xyz, aQuat.w);
  vLocal = position * 2.0 * vec3(aBox.zw, aShape.x);
  vWorld = qrot(aQuat, vLocal) + aPos;
#ifdef SUN_MAP
  vEye = qrot(vQuat, uSunDir);
  gl_Position = uShadowViewProj * vec4(vWorld, 1.0);
#else
  vEye = qrot(vQuat, uCam - aPos);
  gl_Position = uViewProj * vec4(vWorld, 1.0);
#endif
}
