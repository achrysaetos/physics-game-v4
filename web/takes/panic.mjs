/** The whole room: the shooter fires past people, then at one of them. `hit` is who, `on` which segment. */
export default ({ hit = 1, on = 3, fps = 30, x = 2.2, y = 0.9, z = -0.1, yaw = -0.72, tilt = 0.62, tall = 6.2, from = 0.5, to = 9, overlay = 0 } = {}) => {
  const pull = (t) => [{ t, do: 'trigger', who: 0, args: [1] }, { t: t + 0.12, do: 'trigger', who: 0, args: [0] }];
  return {
    acts: [
      { t: 0, to: 2.4, do: 'aim', who: 0, at: [5.6, 1.7, -1.3], args: [1] },
      { t: 2.4, to: +to, do: 'aim', who: 0, at: { who: +hit, seg: +on }, args: [1] },
      ...[1.2, 1.6, 3.6].flatMap(pull),
    ],
    camera: [{ t: 0, at: [+x, +y, +z], yaw: +yaw, tilt: +tilt, tall: +tall }],
    from: +from, to: +to, every: 1 / +fps, overlay: !!+overlay,
  };
};
