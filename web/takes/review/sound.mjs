/** Test 6: `n` shots of the pistol, `gap` seconds apart, at one spot `at`=x,y,z. For the sound alone; the camera only gives the ears their place. */
export default ({ at = '1.6,1.2,2.6', n = 1, gap = 1.5, first = 1.6, after = 2.2, x = -4.6, z = 0.1, size, ...ear } = {}) => {
  const p = at.split(',').map(Number), shots = Array.from({ length: +n }, (_, k) => +first + k * +gap), to = shots.at(-1) + +after;
  return {
    people: [{ id: 'shooter', at: [+x, 0, +z], yaw: Math.atan2(p[0] - +x, p[2] - +z), armed: 15 }],
    acts: [{ t: 0, to, do: 'aim', who: 0, at: p, args: [1] }, ...shots.flatMap((t) => [{ t, do: 'trigger', who: 0, args: [1] }, { t: t + 0.12, do: 'trigger', who: 0, args: [0] }])],
    camera: [{ t: 0, at: [-3.2, 1, 0.2], yaw: -0.72, tilt: 0.62, tall: 4.6 }], from: shots[0] - 0.1, to, every: 1 / 30,
  };
};
