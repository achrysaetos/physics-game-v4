/**
 * Test 1: the last `n` rounds of a magazine at 1/100 with the camera on the ejection port, 1 ms apart while the gun
 * works and in larger steps between shots. `n=15` is the whole magazine.
 */
export default ({ n = 3, gap = 0.32, first = 1.2, work = 0.075, fine = 0.001, yaw = 0.35, tilt = 0.4, tall = 0.3, x = -1.8, y = 1.54, z = 0.1, after = 0.45 } = {}) => {
  const shots = Array.from({ length: +n }, (_, k) => +first + k * gap), end = shots.at(-1) + +after;
  return {
    people: [{ id: 'shooter', at: [-2.5, 0, 0.1], yaw: Math.PI / 2, armed: Math.max(1, n - 1) }],
    acts: [
      { t: 0, to: end, do: 'aim', who: 0, at: [4.5, 1.3, 0.1], args: [1] },
      ...shots.flatMap((t) => [{ t, do: 'trigger', who: 0, args: [1] }, { t: t + 0.1, do: 'trigger', who: 0, args: [0] }]),
    ],
    camera: [{ t: 0, at: [+x, +y, +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
    from: shots[0], to: end, every: shots.flatMap((t) => [[t, 0.005], [t + 0.02, +fine], [t + 0.02 + +work, 0.01]]),
  };
};
