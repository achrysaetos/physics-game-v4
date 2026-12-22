/** One shot past everybody: what the people nobody hit do after it. */
export default ({ fps = 24, x = 3.0, y = 0.95, z = -0.9, yaw = -0.72, tilt = 0.5, tall = 5.0, from = 1.8, to = 6, shots = 1 } = {}) => ({
  acts: [
    { t: 0, to: +to, do: 'aim', who: 0, at: [5.9, 1.5, -1.2], args: [1] },
    ...Array.from({ length: +shots }, (_, k) => 2 + 0.4 * k).flatMap((t) => [{ t, do: 'trigger', who: 0, args: [1] }, { t: t + 0.12, do: 'trigger', who: 0, args: [0] }]),
  ],
  camera: [{ t: 0, at: [+x, +y, +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
  from: +from, to: +to, every: 1 / +fps,
});
