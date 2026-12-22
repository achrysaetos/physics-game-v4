/** Test 3: one person pushed again and again, harder each time. `side` is where the push comes from, against the way he faces: 0 from behind, 1.57 from his right, 3.14 from in front. */
export default ({ id = 'p01', n = '15,30,50,75,110', gap = 3.6, side = 3.14, fps = 30, yaw = -0.5, tilt = 0.42, tall = 3.1, x = -1.4, z = 0.2, face = -Math.PI / 2, from = 0.6, overlay = 0 } = {}) => {
  const list = String(n).split(',').map(Number), way = +face + +side, push = (j) => [Math.sin(way) * j, 0.05 * j, Math.cos(way) * j];
  return {
    people: [{ id, at: [+x, 0, +z], yaw: +face }],
    // A hand on the breastbone for an eighth of a second.
    acts: list.flatMap((j, k) => Array.from({ length: 8 }, (_, i) => ({ t: 1.2 + k * gap + i / 60, do: 'shove', at: { who: 0, seg: 3, off: [0, 0.05, 0] }, args: push(j / 8) }))),
    camera: [{ t: 0, at: { who: 0, seg: 0, off: [0, -0.05, 0] }, yaw: +yaw, tilt: +tilt, tall: +tall }],
    from: +from, to: 1.2 + list.length * gap + 1, every: 1 / +fps, overlay: !!+overlay,
  };
};
