/** Through the plasterboard into the man behind it. `free=1` leaves the wall out of the way for comparison: he stands in the open. */
export default ({ free = 0, on = 3, dy = 0.05, dx = 0, slow = 1, fps = 30, from = 1.2, to = 4, x = 1.6, y = 1.05, z = 2.0, yaw = Math.PI, tilt = 0.3, tall = 2.6, ev = '', overlay = 0, cut = 0 } = {}) => {
  const z0 = +free ? 0.2 : 2.02;
  return {
    people: [{ id: 'p01', at: [-1.1, 0, z0], yaw: Math.PI / 2, armed: 15 }, { id: 'p02', at: [2.35, 0, z0], yaw: -Math.PI / 2 }],
    acts: [
      { t: 0, to: +to, do: 'aim', who: 0, at: { who: 1, seg: +on, off: [0, +dy, +dx] }, args: [1] },
      { t: 1.3, do: 'trigger', who: 0, args: [1] }, { t: 1.42, do: 'trigger', who: 0, args: [0] },
    ],
    camera: [{ t: 0, at: [+x, +y, +free ? 0.2 : +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
    options: { cut: { partition: +cut }, ...(ev !== '' ? { ev: +ev } : {}) }, overlay: !!+overlay,
    from: +from, to: +to, every: +slow / +fps,
  };
};
