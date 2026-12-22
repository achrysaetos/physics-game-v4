/** The street: the shooter outside the shop, people across the road, on both footways and by the skip. A shot at the brick opposite. */
export default ({ x = -10.5, z = 1.0, y = 1.0, yaw = 0.7, tilt = 0.5, tall = 6 } = {}) => ({
  areas: ['street'],
  acts: [{ t: 0.4, do: 'shot', args: [-9.0, 1.35, 7.8, -1, 0.02, 0.1] }, { t: 0.7, do: 'shot', args: [-9.0, 1.35, -6.0, -1, 0.02, -0.1] }],
  camera: [{ t: 0, at: [+x, +y, +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
  from: 0, to: 3, every: 1 / 30,
});
