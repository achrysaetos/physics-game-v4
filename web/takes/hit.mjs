/**
 * Someone is shot from close by the camera's side. `on` is the segment, `off` where on it (metres from its joint, room axes), `from` where the
 * shot comes from in degrees against the way they face (0 front, 90 their left), `walk` their speed before it. The camera follows segment `seg`.
 * `at=1.1,1.4,2` draws clean single pictures at those moments in place of a film (with only=sheet).
 */
export default ({ id = 'p01', on = 3, dx = 0, dy = 0.05, dz = 0.06, from: side = 0, shots = 1, gap = 0.3, walk = 0, crouch = 0, x = -0.6, z = 0.4, face = -Math.PI / 2, t0 = 1, view = 0.6, tilt = 0.25, tall = 2.3, up = 0.05, seg = 0, begin = 0.8, to = 6, fps = 30, slow = 1, every, overlay = 0, ev = '', at = '' } = {}) => {
  const pose = { at: { who: 0, seg: +seg, off: [0, +up, 0] }, yaw: +face + +view, tilt: +tilt, tall: +tall };
  const way = +face + (+side * Math.PI) / 180, d = [Math.sin(way), 0, Math.cos(way)];
  return {
    people: [{ id, at: [+x, 0, +z], yaw: +face }],
    acts: [
      ...(+walk || +crouch ? [{ t: 0, do: 'walk', who: 0, args: [Math.sin(+face) * +walk, Math.cos(+face) * +walk, +face, +crouch] }] : []),
      ...Array.from({ length: +shots }, (_, i) => ({ t: +t0 + i * +gap, do: 'shot', at: { who: 0, seg: +on, off: [+dx + d[0] * 1.6, +dy, +dz + d[2] * 1.6] }, args: d.map((v) => -v) })),
    ],
    camera: [{ t: 0, ...pose }], ...(at ? { stills: String(at).split(',').map((t) => ({ t: +t, ...pose })), samples: 4 } : {}),
    options: ev !== '' ? { ev: +ev } : {}, overlay: !!+overlay,
    from: +begin, to: +to, every: every ? +every : +slow / +fps,
  };
};
