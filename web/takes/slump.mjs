/** A limp man with his back to the plaster wall beside the workbench: he slides down it and ends on the dusty floor. `push` drives him into the wall (N s), `aside` along it. `drag` (N) pulls him away over the floor afterwards. */
export default ({ id = 'p01', x = 5.74, z = 0.2, turn = 0, push = 25, aside = 0, drag = 0, after = 3, yaw = -1.2, tilt = 0.3, tall = 2.2, cx = 5.5, cy = 0.7, cz = 0.3, slow = 1, fps = 30, at } = {}) => {
  const pose = { at: [+cx, +cy, +cz], yaw: +yaw, tilt: +tilt, tall: +tall };
  return {
    people: [{ id: 'shooter', at: [-4.6, 0, 0.1], yaw: Math.PI / 2 }, { id, at: [+x, 0, +z], yaw: -Math.PI / 2 + +turn, limp: true }], settle: 0.02,
    acts: Array.from({ length: 6 }, (_, i) => ({ t: 0.02 + i / 60, do: 'shove', at: { who: 1, seg: 3, off: [0, 0.05, 0] }, args: [push / 6, 0, aside / 6] }))
      .concat(+drag ? [{ t: 1.6, to: 2.4, do: 'shove', at: { who: 1, seg: 3, off: [0, 0.05, 0] }, args: [-drag / 60, drag / 240, 0] }] : []),
    camera: [{ t: 0, ...pose }], ...(at ? { stills: String(at).split(',').map((s) => ({ t: +s, ...pose })), samples: 4 } : {}),
    from: 0.02, to: +after, every: +slow / +fps,
  };
};
