uniform sampler2D uVeil; uniform float uVeiled;
/** Share of the light seen here that comes from smoke, dust or flame and not from the room behind. */
float airborne(vec2 uv, float light) { return uVeiled > 0.5 ? saturate(luma(textureLod(uVeil, uv, 0.0).rgb) / max(light, 1e-4)) : 0.0; }
