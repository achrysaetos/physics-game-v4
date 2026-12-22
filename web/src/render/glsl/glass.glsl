// The film of dirt on a pane: its colour, and how much of the glass it covers. Painted over the whole shop
// front, and over the glass partition.
uniform sampler2D uFilmFront, uFilmInner;
vec4 paneFilm(vec3 p, float front) {
  return front > 0.5 ? texture(uFilmFront, vec2((3.75 - p.z) / 7.5, (2.95 - p.y) / 2.95)) : texture(uFilmInner, vec2((p.z - 1.70) / 2.06, (2.45 - p.y) / 2.45));
}
