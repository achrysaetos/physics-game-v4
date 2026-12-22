/**
 * The pump gun on a stand that shoulders it, until somebody in the game can: `n` aimed shots down the shop, each
 * pumped by an arm of 140 N, then the shells that go back in. `back` and `forward` are the seconds of a stroke,
 * `depth` how far it goes (0.106 bears on the stop, 0.07 is too short to throw the hull out or bring a shell), `fine`
 * the seconds between pictures from the squeeze to the end of the stroke.
 */
export default ({ n = 3, load = 0, gap = 1.1, first = 0.3, back = 0.12, dwell = 0.03, forward = 0.13, depth = 0.106, arm = 140, wait = 0.11, fine = 0.02, coarse = 0.033, after = 1.2,
  x = -1.9, y = 1.5, z = 0.1, up = 0, along = 0.05, yaw = 2.75, tilt = 0.25, tall = 0.42 } = {}) => {
  const shots = Array.from({ length: +n }, (_, k) => +first + k * gap), done = +first + (n - 1) * gap + (+after), feeds = Array.from({ length: +load }, (_, k) => done + k * 0.9), end = done + load * 0.9;
  return {
    people: [],
    stands: [{ rounds: Math.max(0, n - 1), at: [+x, +y, +z], yaw: Math.PI / 2 }],
    acts: [
      ...shots.flatMap((t) => [{ t, do: 'squeeze', who: 0, args: [0.07] }, { t: t + +wait, do: 'pump', who: 0, args: [+back, +dwell, +forward, +depth, +arm] }]),
      ...feeds.map((t) => ({ t, do: 'feed', who: 0 })),
    ],
    camera: [{ t: 0, at: [+x + +along, +y + +up, +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
    from: shots[0], to: end, every: [...shots.flatMap((t) => [[t, +fine], [t + +wait + +back + +dwell + +forward + 0.05, +coarse]]), ...(load > 0 ? [[done, +coarse]] : [])],
  };
};
