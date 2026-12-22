/** One pistol shot into a standing person, for the sound of flesh. `hit`=height above the floor. */
export default ({ hit = 1.15, x = -4.6, far = 0.2 } = {}) => {
  const p = [+far, +hit, 0.1];
  return {
    people: [{ id: 'shooter', at: [+x, 0, 0.1], yaw: Math.PI / 2, armed: 15 }, { id: 'p01', at: [+far, 0, 0.1], yaw: -Math.PI / 2 }],
    acts: [{ t: 0, to: 3.8, do: 'aim', who: 0, at: p, args: [1] }, { t: 1.6, do: 'trigger', who: 0, args: [1] }, { t: 1.72, do: 'trigger', who: 0, args: [0] }],
    camera: [{ t: 0, at: [-3.2, 1, 0.2], yaw: -0.72, tilt: 0.62, tall: 4.6 }], from: 1.5, to: 3.8, every: 1 / 30,
  };
};
