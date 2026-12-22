/** The room as a player finds it: he fires once past everybody. Who is still on his feet afterwards? `at=x,y,z` the point aimed at, `shots=0` leaves out the shot. */
export default ({ aim = '5.9,1.5,-1.2', shots = 1, t = 2, after = 8, fps = 30, slow = 1, x = 0.5, z = 0, tall = 4.6, yaw = -0.72, tilt = 0.62 } = {}) => {
  const at = String(aim).split(',').map(Number), fire = +t;
  return {
    acts: [
      { t: 0, do: 'aim', who: 0, at, args: [1] },
      ...Array.from({ length: +shots }, (_, k) => fire + k * 0.4).flatMap((s) => [{ t: s, do: 'trigger', who: 0, args: [1] }, { t: s + 0.1, do: 'trigger', who: 0, args: [0] }]),
    ],
    camera: [{ t: 0, at: [+x, 0.85, +z], yaw: +yaw, tilt: +tilt, tall: +tall }], from: fire - 0.4, to: fire + +after, every: +slow / +fps,
  };
};
