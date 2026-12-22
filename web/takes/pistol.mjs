/** One man with the pistol, firing at a spot on someone else. `on` is the segment, `shots` the seconds at which the trigger is pressed. */
export default ({ on = 3, dx = 0, dy = 0, shots = '0.6', slow = 1, fps = 60, from = 0, to = 2, yaw = 0, tilt = 0.3, tall = 0.5, who = 0, seg = 12, ax = 0, ay = 0, az = 0, samples = 0, wide = 0 } = {}) => {
  const target = { who: 1, seg: +on, off: [0, +dy, +dx] };
  return {
    acts: [
      { t: 0, to: +to, do: 'aim', who: 0, at: target, args: [1] },
      ...String(shots).split(',').flatMap((s) => [{ t: +s, do: 'trigger', who: 0, args: [1] }, { t: +s + 0.12, do: 'trigger', who: 0, args: [0] }]),
    ],
    camera: [{ t: 0, at: +wide ? [0, 1, 0] : { who: +who, seg: +seg, off: [+ax, +ay, +az] }, yaw: +yaw, tilt: +tilt, tall: +tall }],
    from: +from, to: +to, every: +slow / +fps, ...(+samples ? { samples: +samples } : {}),
  };
};
