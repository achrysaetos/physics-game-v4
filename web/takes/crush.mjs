/** The box of screws is swept off the workbench and a limp man comes down on it. `late` seconds after the sweep he is let go. */
export default ({ id = 'p01', x = 4.72, z = 0.02, late = 0.45, push = 22, after = 3, cx = 4.75, cy = 0.35, cz = 0.75, yaw = -2.3, tilt = 0.4, tall = 1.7, slow = 1, fps = 30, at } = {}) => {
  const from = [4.76, 0.94, 1.265], pose = { at: [+cx, +cy, +cz], yaw: +yaw, tilt: +tilt, tall: +tall }, go = 0.3 + +late;
  return {
    people: [{ id: 'shooter', at: [-4.6, 0, 0.1], yaw: Math.PI / 2 }, { id, at: [+x, 0, +z], yaw: 0, limp: true }], settle: 0.02,
    acts: [
      { t: 0.02, do: 'grab', who: 2, at: from, args: [60] },
      ...Array.from({ length: 18 }, (_, k) => (k + 1) / 18).map((u) => ({ t: 0.02 + u * 0.3, do: 'haul', who: from[0] + u * 0.05, args: [from[1] - 0.02 * u, from[2] - u * 0.36] })),
      { t: 0.34, do: 'release' },
      ...Array.from({ length: 4 }, (_, i) => ({ t: 0.1 + i / 60, do: 'shove', at: { who: 1, seg: 3, off: [0, 0.1, 0] }, args: [0, 0, +push / 4] })),
    ].sort((a, b) => a.t - b.t),
    camera: [{ t: 0, ...pose }], ...(at ? { stills: String(at).split(',').map((s) => ({ t: +s, ...pose })), samples: 4 } : {}),
    from: 0.02, to: +after, every: +slow / +fps,
  };
};
