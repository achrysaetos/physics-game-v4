/** One bullet without a gun into `into` = brick, tile, render, column, floor or wall (a sheet of plasterboard, seen from behind). */
const SPOTS = {
  brick: { at: [-1.0, 1.3, -3.6], from: [-1.1, 1.3, -1.6], dir: [0.05, 0, -1], yaw: 1.15 },
  tile: { at: [1.4, 1.0, -3.55], from: [1.4, 1.0, -1.6], dir: [0, 0, -1], yaw: 1.15 },
  render: { at: [2.7, 1.3, -3.6], from: [2.6, 1.3, -1.6], dir: [0.05, 0, -1], yaw: 1.15 },
  column: { at: [-1.5, 1.3, -0.9], from: [-3.0, 1.3, -0.9], dir: [1, 0, 0], yaw: 0.2 },
  floor: { at: [-2.4, 0.12, 0.6], from: [-3.0, 1.4, 0.6], dir: [0.45, -1, 0], yaw: 0.3 },
  wall: { at: [1.95, 1.35, 1.7], from: [-0.5, 1.38, 1.65], dir: [1, 0, 0.01], yaw: 2.9, people: [] },
};
export default ({ into = 'brick', yaw, x, y, z, high = 0, tilt = 0.12, tall = 0.9, slow = 0.5, fps = 60, to = 0.9 } = {}) => {
  const s = SPOTS[into], at = [+(x ?? s.at[0]), +(y ?? s.at[1]), +(z ?? s.at[2])], from = [s.from[0], s.from[1] + +high, s.from[2]];
  return {
    ...(s.people ? { people: s.people } : {}),
    acts: [{ t: 0.05, do: 'shot', args: [...from, ...s.dir] }],
    camera: [{ t: 0, at, yaw: +(yaw ?? s.yaw), tilt: +tilt, tall: +tall }],
    from: 0.05, to: +to, every: +slow / +fps,
  };
};
