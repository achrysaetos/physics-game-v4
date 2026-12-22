/** What sessions use to judge their logs. */
export const at = (log, t) => log.findLast((l) => l.t <= t + 1e-6);
export const far = (a, b) => Math.hypot(...a.map((v, i) => v - b[i]));
/** Furthest any of these gets from the first. */
export const spread = (points) => Math.max(...points.map((p) => far(p, points[0])));
export const say = (good, text) => `${good ? 'good ' : 'FAULT'} ${text}`;
