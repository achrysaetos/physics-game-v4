/** Walking about: up the screen is up the screen from every side, the picture comes along and nothing hides him. */
import { at, far, say } from './checks.mjs';

export default {
  seconds: 8,
  play: [
    [0, 'move', 0.6, 0.5],
    [0.3, 'wheel', -240], [0.4, 'wheel', -240],
    // Not as far as the column: arms held out with a gun catch on it when he turns.
    [0.8, 'down', 'KeyD'], [2.4, 'up', 'KeyD'],
    [3, 'down', 'KeyW'], [4.4, 'up', 'KeyW'],
    [4.6, 'mouse', 2], [4.6, 'glide', 0.2, 0.45, 0.9], [5.6, 'free', 2],
    [5.8, 'down', 'KeyW'], [7.4, 'up', 'KeyW'],
  ],
  watch: { me: { who: 0, seg: 3 } },
  check(log) {
    const seen = log.filter((l) => l.t > 1.5).map((l) => l.screen.me), out = Math.max(...seen.flatMap(([x, y]) => [Math.abs(x - 0.5) * 2, Math.abs(y - 0.5) * 2]));
    const way = (a, b, yaw) => { const p = at(log, a).places.me, q = at(log, b).places.me, d = [q[0] - p[0], q[2] - p[2]], n = Math.hypot(...d); return { n, right: (d[0] * Math.cos(yaw) - d[1] * Math.sin(yaw)) / n, up: (-d[0] * Math.sin(yaw) - d[1] * Math.cos(yaw)) / n }; };
    const right = way(1.2, 2.4, at(log, 1.2).yaw), up = way(3.4, 4.4, at(log, 3.4).yaw), after = way(6.2, 7.4, at(log, 6.2).yaw);
    const dt = log[1].t - log[0].t, pull = Math.max(...log.slice(2).map((l, i) => (l.t > 0.9 && l.t < 4.5 ? far(l.at.map((v, k) => v - 2 * log[i + 1].at[k] + log[i].at[k]), [0, 0, 0]) / dt ** 2 : 0)));
    return [
      say(right.right > 0.9 && right.n > 0.8, `D walks ${right.n.toFixed(2)} m, ${(right.right * 100).toFixed(0)}% of it to the right`),
      say(up.up > 0.9, `W walks ${up.n.toFixed(2)} m, ${(up.up * 100).toFixed(0)}% of it up the screen`),
      say(after.up > 0.9, `and from another side ${after.n.toFixed(2)} m, ${(after.up * 100).toFixed(0)}% up the screen`),
      say(out < 0.95, `0.7 s after he sets off from outside the picture he is in it, and never further than ${(out * 100).toFixed(0)}% of the way from the middle to the edge`),
      say(pull < 50, `the picture gets going and stops with at most ${pull.toFixed(0)} m/s²`),
    ];
  },
};
