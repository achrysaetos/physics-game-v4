in vec2 vUv;
in vec3 vPos;
in vec3 vNormal;
flat in vec4 vExtra;
#ifdef MARKS_BODY
in vec3 vLocal;
in vec3 vNormalLocal;
#endif
#ifdef MAP
uniform sampler2D uMap;
#endif
uniform vec4 uColor;
#ifdef CUBE
uniform vec3 uLightPos;
#endif
layout(location = 0) out vec4 oDistance;
void main() {
#if defined(OUTSIDE) && defined(STATIC) && !defined(AREA)
  if (vPos.x < -0.5 * uRoom.x - 0.335) discard;
#endif
#ifdef ALPHA
  float alpha = uColor.a;
  #ifdef MAP
  alpha *= texture(uMap, vUv).a;
  #endif
  if (alpha < 0.5) discard;
#endif
#ifdef MARKS_WORLD
  uint run = worldMarkRun(vPos);
  if (run != 0u && inHole(run, vPos, normalize(vNormal))) discard;
#endif
#ifdef MARKS_BODY
  if (vExtra.x > 0.0 && inHole(bodyMarkRun(vExtra.x), vLocal, normalize(vNormalLocal))) discard;
#endif
#ifdef CUBE
  oDistance = vec4(length(vPos - uLightPos), 0.0, 0.0, 1.0);
#else
  oDistance = vec4(0.0);
#endif
}
