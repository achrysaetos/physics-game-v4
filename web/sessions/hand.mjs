/** The hand tool: a man dragged by the wrist, a push on the chest held longer, a bucket carried across the room and let go. */
import { at, far, say } from './checks.mjs';

const wrist = { who: 1, seg: 9 }, chest = { who: 4, seg: 3 };
const zoom = (by) => (t) => [[t, 'wheel', by], [t + 0.12, 'wheel', by]], near = zoom(-240), away = zoom(240);
export default {
  fine: true,
  seconds: 9.5,
  play: [
    [0, 'onto', wrist, 1], ...near(0.3), [1, 'down', 'KeyF'], [1.2, 'mouse', 0], [1.3, 'glide', 0.5, 0.6, 1.2], [2.9, 'free', 0], [3, 'up', 'KeyF'],
    ...away(3.1), [3.5, 'onto', chest, 1.1], ...near(3.8), [4.6, 'down', 'KeyV'], [4.9, 'up', 'KeyV'],
    ...away(5.9), [6.2, 'onto', { at: [1.78, 0.2, -2.92] }, 0.7], [6.8, 'down', 'KeyF'], [6.9, 'mouse', 0], [7, 'down', 'ShiftLeft'], [7, 'glide', 0.6, 0.12, 0.5], [7.6, 'up', 'ShiftLeft'], [7.6, 'glide', 0.42, 0.3, 0.8], [8.5, 'free', 0], [8.5, 'up', 'KeyF'],
  ],
  watch: { wrist, chest, shoulder: { who: 1, seg: 8 }, hips: { who: 1, seg: 0 }, bucket: { prop: 'adhesive_bucket' } },
  check(log) {
    const from = at(log, 1.18).places, first = (k, d) => log.find((l) => l.t > 1.2 && far(l.places[k], from[k]) > d)?.t - 1.2, order = ['wrist', 'shoulder', 'hips'].map((k) => first(k, 0.1));
    const b = log.map((l) => l.places.bucket), top = Math.max(...b.map((p) => p[1]));
    return [
      say(order[0] < order[1] && order[1] < order[2], `the wrist has moved 10 cm after ${order[0].toFixed(2)} s, the shoulder after ${order[1].toFixed(2)} s, the hips after ${order[2].toFixed(2)} s`),
      say(far(at(log, 5.8).places.chest, at(log, 4.55).places.chest) > 0.25, `the push moves the man's chest ${far(at(log, 5.8).places.chest, at(log, 4.55).places.chest).toFixed(2)} m`),
      say(top > 0.5 && far(b[0], b.at(-1)) > 0.8, `the bucket is lifted to ${top.toFixed(2)} m and let go ${far(b[0], b.at(-1)).toFixed(2)} m from where it stood`),
    ];
  },
};
