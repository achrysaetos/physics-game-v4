/** The man with the pistol by himself: fires at `shots`, then does `act` (reload or drop) at `at`. The camera stays on his chest, or on `seg`. */
export default ({ shots = '1.2,1.42', act = 'reload', at = 2, rounds = 1, slow = 1, fps = 30, from = 1, to = 5, seg = 3, ax = 0, ay = -0.05, az = 0.32, yaw = 0.5, tilt = 0.25, tall = 0.95 } = {}) => ({
  people: [{ id: 'p01', at: [-2.5, 0, 0.1], yaw: Math.PI / 2, armed: +rounds }],
  acts: [
    { t: 0, to: +to, do: 'aim', who: 0, at: [4.5, 1.3, 0.1], args: [1] },
    ...String(shots).split(',').filter(Boolean).flatMap((s) => [{ t: +s, do: 'trigger', who: 0, args: [1] }, { t: +s + 0.1, do: 'trigger', who: 0, args: [0] }]),
    { t: +at, do: act, who: 0, args: [] },
  ],
  camera: [{ t: 0, at: { who: 0, seg: +seg, off: [+ax, +ay, +az] }, yaw: +yaw, tilt: +tilt, tall: +tall }],
  from: +from, to: +to, every: +slow / +fps,
});
