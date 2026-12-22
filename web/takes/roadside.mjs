/** A round in the street: the shooter outside the shop fires past people, then at one of them; they run, hide and fall where the ground slopes and steps.
 * `hit` is who, `on` which segment. `pane=x,y,z` adds a shot at that point, to break a window. The camera goes with the one who is hit, from `follow` on. */
export default ({ hit = 1, on = 3, pane, fps = 30, x = -11.2, y = 0.9, z = 0.4, yaw = -1.1, tilt = 0.45, tall = 6.4, from = 0.5, to = 9, follow = 3.3, near = 4.4, overlay = 0 } = {}) => {
  const pull = (t) => [{ t, do: 'trigger', who: 0, args: [1] }, { t: t + 0.12, do: 'trigger', who: 0, args: [0] }];
  return {
    areas: ['street'],
    acts: [
      { t: 0, to: 2.4, do: 'aim', who: 0, at: [-17.9, 1.7, 1.2], args: [1] },
      { t: 2.4, to: pane ? 4.4 : +to, do: 'aim', who: 0, at: { who: +hit, seg: +on }, args: [1] },
      ...(pane ? [{ t: 4.4, to: +to, do: 'aim', who: 0, at: String(pane).split(',').map(Number), args: [1] }] : []),
      ...[1.2, 1.6, 3.6, ...(pane ? [5.6] : [])].flatMap(pull),
    ],
    camera: [
      ...[0, +follow].map((t) => ({ t, at: [+x, +y, +z], yaw: +yaw, tilt: +tilt, tall: +tall })),
      ...(+follow < +to ? [+follow + 1.6, +to].map((t) => ({ t, at: { who: +hit, seg: 0, off: [0, 0.1, 0] }, yaw: +yaw, tilt: +tilt, tall: +near })) : []),
    ],
    from: +from, to: +to, every: 1 / +fps, overlay: !!+overlay,
  };
};
