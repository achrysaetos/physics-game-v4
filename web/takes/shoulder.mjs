/**
 * The moment of the brief: a man at the workbench is hit in the left shoulder from the far end of the room. `dz` and `dy` say where in the room
 * the bullet is sent, so that a hair's breadth makes another fall. Seen from the open side of the room; `at=1.1,1.4` draws single pictures.
 */
export default ({ id = 'p01', z = 0.1, dz = 0.29, dy = 1.39, x0 = 5.2, y0 = 0.75, z0 = 0.2, yaw = 4.3, tilt = 0.13, tall = 2.2, begin = 0.7, to = 10, fps = 30, slow = 1, ev = '', at = '' } = {}) => {
  const from = [-4, 1.45, +z], aim = [4.72, +dy, +z - 0.1 + +dz], d = aim.map((v, k) => v - from[k]);
  const pose = { at: [+x0, +y0, +z0], yaw: +yaw, tilt: +tilt, tall: +tall };
  return {
    settle: 1, people: [{ id, at: [4.8, 0, +z], yaw: -Math.PI / 2 }], acts: [{ t: 1, do: 'shot', at: from, args: d }],
    camera: [{ t: 0, ...pose }], ...(at ? { stills: String(at).split(',').map((t) => ({ t: +t, ...pose })), samples: 4 } : {}),
    options: ev !== '' ? { ev: +ev } : {}, from: +begin, to: +to, every: +slow / +fps,
  };
};
