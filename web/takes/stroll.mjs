/** An ordinary minute in the street: people cross it and walk along it while the camera goes from the shop's front round to the low sun. */
const HALF = Math.PI / 2;
/** Who, from when, velocity across the street and along it, facing. */
const WALKS = [
  [1, 0.6, 0.0, 1.1, 0], [1, 4.4, 0, 0, 0],
  [2, 0.4, 0, 1.2, 0], [2, 8.5, 0, 0, 0],
  [3, 0.8, 0.0, -1.15, Math.PI], [3, 9.0, 0, 0, Math.PI],
  [4, 2.2, -1.1, 0, -HALF], [4, 5.4, 0, 0, -HALF],
  [5, 1.0, 0, -1.2, Math.PI], [5, 7.0, 0, 0, Math.PI],
];
export default ({ fps = 30, from = 0.4, to = 13 } = {}) => ({
  areas: ['street'],
  acts: WALKS.map(([who, t, ...args]) => ({ t, do: 'walk', who, args: [...args, 0] })),
  camera: [
    { t: 0, at: [-7.6, 1.35, 0.6], yaw: -1.35, tilt: 0.05, tall: 4.6 },
    { t: 4.2, at: [-9.5, 1.5, -1.0], yaw: -0.75, tilt: 0.16, tall: 6.2 },
    { t: 8.6, at: [-12.0, 1.6, -1.5], yaw: 0.35, tilt: 0.2, tall: 7.0 },
    { t: 13, at: [-15.5, 1.8, 2.0], yaw: 1.25, tilt: 0.12, tall: 6.4 },
  ],
  from: +from, to: +to, every: 1 / +fps,
});
