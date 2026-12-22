/** The hand tool: a man dragged by the wrist, a push on the chest held longer, a bucket carried across the room and let go. */
import { at, far, say } from './checks.mjs';

const wrist = { who: 1, seg: 9 }, chest = { who: 4, seg: 3 };
export default {
  seconds: 8.5,
  play: [
    [0.2, 'onto', wrist, 0.6], [0.6, 'down', 'KeyF'], [0.8, 'mouse', 0], [0.9, 'glide', 0.62, 0.55, 1.1], [2.3, 'free', 0], [2.4, 'up', 'KeyF'],
    [3.4, 'onto', chest, 0.7], [3.9, 'down', 'KeyV'], [4.35, 'up', 'KeyV'],
    [5.2, 'onto', { at: [1.78, 0.2, -2.92] }, 0.5], [5.6, 'down', 'KeyF'], [5.75, 'mouse', 0], [5.8, 'down', 'ShiftLeft'], [5.8, 'glide', 0.6, 0.12, 0.5], [6.4, 'up', 'ShiftLeft'], [6.4, 'glide', 0.42, 0.3, 0.7], [7.3, 'free', 0], [7.3, 'up', 'KeyF'],
  ],
  watch: { wrist, chest, shoulder: { who: 1, seg: 8 }, hips: { who: 1, seg: 0 }, bucket: { prop: 'adhesive_bucket' } },
  check(log) {
    const from = at(log, 0.78).places, first = (k, d) => log.find((l) => l.t > 0.8 && far(l.places[k], from[k]) > d)?.t - 0.8, order = ['wrist', 'shoulder', 'hips'].map((k) => first(k, 0.1));
    const b = log.map((l) => l.places.bucket), top = Math.max(...b.map((p) => p[1]));
    return [
      say(order[0] < order[1] && order[1] < order[2], `the wrist has moved 10 cm after ${order[0].toFixed(2)} s, the shoulder after ${order[1].toFixed(2)} s, the hips after ${order[2].toFixed(2)} s`),
      say(far(at(log, 5.1).places.chest, at(log, 3.85).places.chest) > 0.25, `the push moves the man's chest ${far(at(log, 5.1).places.chest, at(log, 3.85).places.chest).toFixed(2)} m`),
      say(top > 0.5 && far(b[0], b.at(-1)) > 0.8, `the bucket is lifted to ${top.toFixed(2)} m and let go ${far(b[0], b.at(-1)).toFixed(2)} m from where it stood`),
    ];
  },
};
