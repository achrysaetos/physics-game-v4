/** One bullet without a gun into `into` = brick, tile, render, column or floor, seen from the side. */
const SPOTS = {
  brick: { at: [-1.0, 1.3, -3.6], from: [-1.1, 1.3, -1.6], dir: [0.05, 0, -1], yaw: 1.15 },
  tile: { at: [1.4, 1.0, -3.55], from: [1.4, 1.0, -1.6], dir: [0, 0, -1], yaw: 1.15 },
  render: { at: [2.7, 1.3, -3.6], from: [2.6, 1.3, -1.6], dir: [0.05, 0, -1], yaw: 1.15 },
  column: { at: [-1.5, 1.3, -0.9], from: [-3.0, 1.3, -0.9], dir: [1, 0, 0], yaw: 0.2 },
  floor: { at: [-2.4, 0.12, 0.6], from: [-3.0, 1.4, 0.6], dir: [0.45, -1, 0], yaw: 0.3 },
};
export default ({ into = 'brick', yaw, tilt = 0.12, tall = 0.9, slow = 0.5, fps = 60, to = 0.9 } = {}) => {
  const s = SPOTS[into];
  return {
    acts: [{ t: 0.05, do: 'shot', args: [...s.from, ...s.dir] }],
    camera: [{ t: 0, at: s.at, yaw: +(yaw ?? s.yaw), tilt: +tilt, tall: +tall }],
    from: 0.05, to: +to, every: +slow / +fps,
  };
};
