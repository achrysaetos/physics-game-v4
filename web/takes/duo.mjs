/** The shooter, the man he hits, and both in one picture. `aim` picks the segment, `after` how long the aim settles. */
export default ({ on = 3, dx = 0, dy = 0, after = 1.5, slow = 1, fps = 30, from = 1.4, to = 4, x = 0, y = 1, z = 0, yaw = 0, tilt = 0.4, tall = 5.4, who = '', seg = 0, limp = '', hit = 'p02' } = {}) => ({
  people: [{ id: 'p01', at: [-4.6, 0, 0.1], yaw: Math.PI / 2, armed: 15 }, { id: hit, at: [4.8, 0, 0.1], yaw: -Math.PI / 2 }],
  acts: [
    { t: 0, to: +to, do: 'aim', who: 0, at: { who: 1, seg: +on, off: [0, +dy, +dx] }, args: [1] },
    { t: +after, do: 'trigger', who: 0, args: [1] }, { t: +after + 0.12, do: 'trigger', who: 0, args: [0] },
  ],
  camera: [{ t: 0, at: who !== '' ? { who: +who, seg: +seg, off: [+x, +y - 1, +z] } : [+x, +y, +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
  from: +from, to: +to, every: +slow / +fps,
});
