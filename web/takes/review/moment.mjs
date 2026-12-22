/** The brief's moment as a player sees it: shooter, flight and the man he hits in one picture. Same shot as takes/shoulder.mjs, whose keys it takes. The walls in front of the man are cut away, as in the game. */
import shoulder from '../shoulder.mjs';
export default ({ x0 = 0.2, y0 = 0.85, z0 = 0.3, vyaw = -0.5, vtilt = 0.45, vtall = 4.4, late = 3.5, slow = 1, fps = 30, before = 0.3, ...own } = {}) => {
  const take = shoulder({ t: 2.0, ...own }), fire = +(own.t ?? 2.0);
  return { ...take, options: { ...take.options, watch: [1] }, stills: undefined, camera: [{ t: 0, at: [+x0, +y0, +z0], yaw: +vyaw, tilt: +vtilt, tall: +vtall }], from: fire - +before, to: fire + +late, every: +slow / +fps };
};
