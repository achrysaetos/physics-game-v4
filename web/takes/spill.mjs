/** The box of screws goes off the front edge of the workbench. `far` is how far an arm sweeps it (metres), `took` over how long. `at=0.8,1.2` draws clean single pictures. */
export default ({ far = 0.45, took = 0.3, aside = 0.12, after = 2.2, x = 4.76, y = 0.5, z = 0.95, yaw = -2.5, tilt = 0.42, tall = 1.35, slow = 1, fps = 30, at } = {}) => {
  const from = [4.76, 0.94, 1.265], n = Math.round(took * 60), pose = { at: [+x, +y, +z], yaw: +yaw, tilt: +tilt, tall: +tall };
  return {
    acts: [
      { t: 0.3, do: 'grab', who: 2, at: from, args: [60] },
      ...Array.from({ length: n }, (_, k) => (k + 1) / n).map((u) => ({ t: 0.3 + u * took, do: 'haul', who: from[0] + u * aside, args: [from[1] - 0.02 * u, from[2] - u * far] })),
      { t: 0.32 + +took, do: 'release' },
    ],
    camera: [{ t: 0, ...pose }], ...(at ? { stills: String(at).split(',').map((s) => ({ t: +s, ...pose })), samples: 4 } : {}),
    from: 0.2, to: 0.3 + +after, every: +slow / +fps,
  };
};
