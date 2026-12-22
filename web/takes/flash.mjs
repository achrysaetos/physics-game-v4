/**
 * One shot at a set moment after the trigger, in single steps of the simulation (1/100 speed at 60 pictures a second),
 * for flame and smoke that must not blink: `start` and `work` are the stretch, s after the pull, and `fine` its step.
 */
export default ({ start = 0.028, work = 0.006, fine = 1 / 6000, first = 1.2, yaw = 0.35, tilt = 0.12, tall = 0.5, x = -1.55, y = 1.5, z = 0.1, gun = 0 } = {}) => {
  const t = +first, from = t + +start;
  return {
    people: [{ id: 'shooter', at: [-2.5, 0, 0.1], yaw: Math.PI / 2, armed: 5, ...(+gun ? { gun: +gun } : {}) }],
    acts: [
      { t: 0, to: from + +work, do: 'aim', who: 0, at: [4.5, 1.3, 0.1], args: [1] },
      { t, do: 'trigger', who: 0, args: [1] }, { t: t + 0.1, do: 'trigger', who: 0, args: [0] },
    ],
    camera: [{ t: 0, at: [+x, +y, +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
    from, to: from + +work, every: [[from, +fine]],
  };
};
