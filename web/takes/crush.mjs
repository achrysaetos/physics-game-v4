/** The box of screws is taken off the workbench and set on the floor, and a limp man comes down on it. `bx`, `bz`: where it is set. */
export default ({ id = 'p01', x = 4.62, z = 0.05, bx = 4.62, bz = 0.5, push = 25, back = 20, after = 3, cx = 4.65, cy = 0.35, cz = 0.5, yaw = -2.3, tilt = 0.4, tall = 1.7, slow = 1, fps = 30, at } = {}) => {
  const from = [4.76, 0.94, 1.265], pose = { at: [+cx, +cy, +cz], yaw: +yaw, tilt: +tilt, tall: +tall }, blow = (seg, by) => Array.from({ length: 4 }, (_, i) => ({ t: 0.1 + i / 60, do: 'shove', at: { who: 1, seg, off: [0, 0.1, 0] }, args: [0, 0, by / 4] }));
  return {
    people: [{ id: 'shooter', at: [-4.6, 0, 0.1], yaw: Math.PI / 2 }, { id, at: [+x, 0, +z], yaw: 0, limp: true }], settle: 0.02,
    acts: [
      { t: 0.02, do: 'grab', who: 2, at: from, args: [120] },
      ...Array.from({ length: 24 }, (_, k) => (k + 1) / 24).map((u) => ({ t: 0.02 + u * 0.4, do: 'haul', who: from[0] + u * (bx - from[0]), args: [from[1] - 0.87 * u ** 3, from[2] + Math.min(1, 1.6 * u) * (bz - from[2])] })),
      { t: 0.46, do: 'release' }, ...blow(3, +push), ...blow(0, -back),
    ].sort((a, b) => a.t - b.t),
    camera: [{ t: 0, ...pose }], ...(at ? { stills: String(at).split(',').map((s) => ({ t: +s, ...pose })), samples: 4 } : {}),
    from: 0.02, to: +after, every: +slow / +fps,
  };
};
