/**
 * Test 6, for the sound alone: one pistol shot at each point of `at`=x,y,z;x,y,z;… every `gap` seconds.
 * `stand`=x,z is where the shooter stands. The camera only gives the ears their place.
 */
export default ({ at = '1.54,1.5,1.45', stand = '-4.6,0.1', first = 1.6, gap = 2.6 } = {}) => {
  const points = at.split(';').map((p) => p.split(',').map(Number)), [x, z] = stand.split(',').map(Number);
  const shots = points.map((_, k) => +first + k * +gap), to = shots.at(-1) + +gap - 0.2;
  return {
    people: [{ id: 'shooter', at: [x, 0, z], yaw: Math.atan2(points[0][0] - x, points[0][2] - z), armed: 15 }],
    acts: [
      ...points.map((p, k) => ({ t: k ? shots[k - 1] + 0.7 : 0, to: k + 1 < shots.length ? shots[k] + 0.7 : to, do: 'aim', who: 0, at: p, args: [1] })),
      ...shots.flatMap((t) => [{ t, do: 'trigger', who: 0, args: [1] }, { t: t + 0.12, do: 'trigger', who: 0, args: [0] }]),
    ],
    camera: [{ t: 0, at: [x + 1.4, 1, z + 0.1], yaw: -0.72, tilt: 0.62, tall: 4.6 }], from: shots[0] - 0.3, to, every: 1 / 30,
  };
};
