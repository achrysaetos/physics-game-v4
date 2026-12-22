/**
 * Through a sheet of plasterboard with the sun on it, into someone in the dark behind. `free=1` is the same shot in the
 * open for comparison; `both=1` goes through both faces of the wall and the wool between them.
 */
export default ({ free = 0, both = 0, on = 3, dy = 0.02, dx = 0, slow = 1, fps = 30, from = 1.2, to = 4, x = 1.6, y = 1.05, z = 1.62, yaw = Math.PI, tilt = 0.3, tall = 2.6, ev = '', overlay = 0, cut = 0 } = {}) => {
  const [a, b] = +free ? [0.2, 0.2] : +both ? [1.3, 2.35] : [1.3, 1.75], turn = Math.atan2(2.95, b - a);
  return {
    people: [{ id: 'p01', at: [-0.6, 0, a], yaw: turn, armed: 15 }, { id: 'p02', at: [2.35, 0, b], yaw: turn - Math.PI }],
    acts: [
      { t: 0, to: +to, do: 'aim', who: 0, at: { who: 1, seg: +on, off: [0, +dy, +dx] }, args: [1] },
      { t: 1.3, do: 'trigger', who: 0, args: [1] }, { t: 1.42, do: 'trigger', who: 0, args: [0] },
    ],
    camera: [{ t: 0, at: [+x, +y, +free ? 0.2 : +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
    options: { cut: { partition: +cut }, ...(ev !== '' ? { ev: +ev } : {}) }, overlay: !!+overlay,
    from: +from, to: +to, every: +slow / +fps,
  };
};
