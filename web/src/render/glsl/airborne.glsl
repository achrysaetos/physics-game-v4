uniform sampler2D uVeil; uniform float uVeiled;
/** Smoke, dust and flame that lie over the picture here: their light, and how much of the room they hide. */
vec4 airborne(vec2 uv) { return uVeiled > 0.5 ? textureLod(uVeil, uv, 0.0) : vec4(0.0); }
/** Brightness of what lies behind them. */
float behind(float y, vec4 air) { return max(y - luma(air.rgb), 0.02 * y) / max(1.0 - air.a, 0.02); }
