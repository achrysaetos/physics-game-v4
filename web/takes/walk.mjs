/** Two people walk the length of the room, turn about, come back, sidestep, sink into a crouch, walk on in it and rise. */
const HALF = Math.PI / 2;
const WAY = [
  // From when, velocity along the room and across it, facing, crouch.
  [0.8, 1.3, 0, HALF, 0], [4.0, 0, 0, HALF, 0], [4.6, 0, 0, -HALF, 0], [6.0, -1.3, 0, -HALF, 0], [8.4, 0, 0.7, -HALF, 0], [9.6, 0, 0, -HALF, 0],
  [10.4, 0, 0, -HALF, 0.5], [11.2, -0.8, 0, -HALF, 0.5], [12.6, 0, 0, -HALF, 0], [13.8, 0, 0, 0.2, 0],
];
export default ({ a = 'p03', b = 'p05', gun = 0, late = 0.35, fps = 30, from = 0.4, to = 15, yaw = -2.35, tilt = 0.2, tall = 2.9 } = {}) => ({
  people: [{ id: a, at: [-3.6, 0, -0.35], yaw: HALF, ...(+gun ? { armed: 15 } : {}) }, { id: b, at: [-4.1, 0, 0.75], yaw: HALF }],
  acts: [0, 1].flatMap((who) => WAY.map(([t, ...args]) => ({ t: t + who * late, do: 'walk', who, args }))),
  camera: [{ t: 0, at: { who: 0, seg: 0, off: [0, -0.05, 0.5] }, yaw: +yaw, tilt: +tilt, tall: +tall }, { t: +to, at: { who: 0, seg: 0, off: [0, -0.05, 0.5] }, yaw: +yaw - 0.5, tilt: +tilt, tall: +tall }],
  from: +from, to: +to, every: 1 / +fps,
});
