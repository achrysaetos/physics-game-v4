/** A bullet through the glass partition, then one through a man's chest. For trying the tools out. */
export default ({ yaw = -0.72, tilt = 0.62, tall = 4.6, x = -0.5, z = 0.5, y = 1.0 } = {}) => ({
  acts: [
    { t: 0.3, do: 'shot', args: [-4.6, 1.35, 2.6, 1, 0, 0.02] },
    { t: 0.8, do: 'shot', at: { who: 1, seg: 3, off: [-1.5, 0.05, 0.06] }, args: [1, 0, 0] },
  ],
  camera: [{ t: 0, at: [+x, +y, +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
  from: 0, to: 2, every: 1 / 30,
});
