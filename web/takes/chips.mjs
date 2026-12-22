/** One shot each into the glass partition, the brick, the column and a stud: what flies off and what is left on the floor. */
export default ({ yaw = -0.72, tilt = 0.62, tall = 4.6, x = -0.5, z = 0.5, y = 1.0 } = {}) => ({
  acts: [
    { t: 0.2, do: 'shot', args: [-4.6, 1.35, 2.6, 1, 0, 0.02] },
    { t: 0.3, do: 'shot', args: [-1.0, 1.2, 0.0, 0.1, 0, -1] },
    { t: 0.4, do: 'shot', args: [0.2, 1.1, 2.3, 1, 0, 0] },
    { t: 0.5, do: 'shot', args: [-1.6, 1.2, 1.2, 0, -1, -0.4] },
  ],
  camera: [{ t: 0, at: [+x, +y, +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
  from: 0, to: 4, every: 1 / 30,
});
