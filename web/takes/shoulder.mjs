/**
 * The moment every body and hand is judged by (docs/briefs/shoulder.md): a man backs away from the gun between the bench and
 * the wall and is hit in the left shoulder. `t` shifts the shot against his step, `dx dy dz` shift the point aimed at (metres, room axes),
 * `back` is how fast he backs off, `side=1` watches along the bench instead of across it. `at=2.1,2.6` draws clean single pictures.
 * The shooter still misses by up to a degree, 15 cm out here, so the bullet leaves his muzzle on a line that is known to be true. `sure=0` leaves
 * it to his hands.
 */
const MUZZLE = [-3.84, 1.6, 0.16];

export default ({ id = 'p01', x = 4.15, z = 0.62, back = 0.7, slant = 0.12, start = 0.6, t = 1.9, on = 6, dx = 0, dy = 0.0, dz = 0, sure = 1, shots = 1, gap = 0.22, side = 0, view, tilt = 0.2, tall = 2.5, seg = 1, before = 0.4, after = 6, slow = 1, fps = 30, at, overlay = 0 } = {}) => {
  const face = -Math.PI / 2, pose = { at: { who: 1, seg: +seg, off: [0.25, -0.15, 0.15] }, yaw: face + +(view ?? (+side ? -0.1 : -0.5)), tilt: +tilt, tall: +tall };
  const fire = +t, end = fire + +after;
  const gone = Math.max(0, fire - +start - 0.5) * +back, line = [+x + gone - MUZZLE[0], 1.45 + +dy - MUZZLE[1], +z + 0.12 + +dz + +slant * gone - MUZZLE[2]];
  return {
    people: [{ id: 'shooter', at: [-4.6, 0, 0.1], yaw: Math.PI / 2, armed: 15 }, { id, at: [+x, 0, +z], yaw: face }],
    acts: [
      { t: +start, do: 'walk', who: 1, args: [+back, +slant * +back, face, 0] },
      { t: 0, to: fire + 0.02, do: 'aim', who: 0, at: { who: 1, seg: +on, off: [+dx, +dy, +dz] }, args: [1] },
      ...Array.from({ length: +shots }, (_, k) => fire + k * +gap).flatMap((s) => +sure
        ? [{ t: s, do: 'shot', at: { who: 1, seg: +on, off: [+dx - line[0], +dy - 0.03 - line[1], 0.02 + +dz - line[2]] }, args: line }]
        : [{ t: s, do: 'trigger', who: 0, args: [1] }, { t: s + 0.1, do: 'trigger', who: 0, args: [0] }]),
      { t: fire + +shots * +gap + 0.6, do: 'aim', who: 0, at: [2, 0.4, 0.4], args: [0.4] },
    ],
    camera: [{ t: 0, ...pose }], ...(at ? { stills: String(at).split(',').map((s) => ({ t: +s, ...pose })), samples: 4 } : {}),
    from: fire - +before, to: end, every: +slow / +fps, overlay: !!+overlay,
  };
};
