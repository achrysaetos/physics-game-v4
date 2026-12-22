/** Someone shot twice in the chest, left where they fall: blood on cloth and floor, and how a body lies. */
export default ({ yaw = -0.72, tilt = 0.62, tall = 2.6, x = -0.6, y = 0.3, z = 1.2, on = 'p01', to = 6 } = {}) => ({
  people: [{ id: on, at: [-0.6, 0, 1.2], yaw: 0.6 }],
  acts: [
    { t: 0.3, do: 'shot', at: { who: 0, seg: 3, off: [-1.5, 0.05, 0.06] }, args: [1, 0, 0] },
    { t: 0.6, do: 'shot', at: { who: 0, seg: 3, off: [-1.5, -0.03, 0.02] }, args: [1, 0, 0] },
  ],
  camera: [{ t: 0, at: [+x, +y, +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
  from: 0, to: +to, every: 1 / 30,
});
