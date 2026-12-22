/** The shooter points his gun at the other man, who sees it. */
export default ({ after = 9, fps = 6, from = 0, to = 4, who = 1, tall = 2.6, yaw = -1.2, tilt = 0.3 } = {}) => ({
  people: [{ id: 'p01', at: [-1.2, 0, 1.3], yaw: Math.PI / 2, armed: 15 }, { id: 'p01', at: [1.0, 0, 1.0], yaw: -Math.PI / 2 }],
  acts: [
    { t: 0.8, to: +to, do: 'aim', who: 0, at: { who: 1, seg: 3 }, args: [1] },
    { t: +after, do: 'trigger', who: 0, args: [1] }, { t: +after + 0.12, do: 'trigger', who: 0, args: [0] },
  ],
  camera: [{ t: 0, at: [0.4, 0.95, 1.1], yaw: +yaw, tilt: +tilt, tall: +tall }],
  from: +from, to: +to, every: 1 / +fps,
});
