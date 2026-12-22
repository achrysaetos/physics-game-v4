/** The street: the shooter outside the shop, people across the road, on both footways and by the skip. A shot at the brick opposite.
 * `at=marks`: at the brick, tiles and window of the shop next door, at the road, at a man in the road and at the walls of the side street. */
const SHOTS = {
  far: [[0.4, -9.0, 1.35, 7.8, -1, 0.02, 0.1], [0.7, -9.0, 1.35, -6.0, -1, 0.02, -0.1]],
  marks: [[0.2, -9.5, 1.4, 6.0, 1, 0.03, 0.18], [0.3, -9.5, 1.3, 6.3, 1, -0.05, 0.12], [0.4, -9.5, 1.4, 7.0, 1, -0.3, 0.2], [0.5, -9.5, 1.4, 9.0, 1, 0.05, 0.3], [0.6, -9.5, 1.4, 3.0, -0.4, -0.7, 0.4], [0.7, -10.0, 1.4, 0.8, -1, -0.05, 0.17], [0.8, -10.0, 1.4, 0.9, -1, -0.02, 0.15], [0.9, -14.0, 1.4, 3.5, -0.8, 0, -0.7], [1.0, -14.0, 1.4, 3.5, -0.8, 0.05, 0.6]],
};
export default ({ at = 'far', x = -10.5, z = 1.0, y = 1.0, yaw = 0.7, tilt = 0.5, tall = 6 } = {}) => ({
  areas: ['street'],
  acts: SHOTS[at].map(([t, ...args]) => ({ t, do: 'shot', args })),
  camera: [{ t: 0, at: [+x, +y, +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
  from: 0, to: 3, every: 1 / 30,
});
