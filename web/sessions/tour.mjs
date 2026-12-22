/** One film of everything the hands can do: point at the man behind the partition, drag another by the wrist, aim, zoom to the ejection port, a slow shot, a look round it, back out, the shot wound back, the forces, a walk. */
const wrist = { who: 1, seg: 9 }, port = { gun: 0, part: 1, off: [0, 0.004, 0.016] };
const zoom = (from, to, per) => Array.from({ length: Math.round((to - from) * 60) }, (_, i) => [from + i / 60, 'wheel', per, 0, true]);
const near = (e, t) => Math.abs(e.t - t) < 0.02;
export default {
  seconds: 23,
  fine: true,
  watch: { wrist, port },
  play: [
    [0.2, 'onto', { who: 2, seg: 3 }, 0.8],
    [1.6, 'onto', wrist, 0.8], ...zoom(2, 2.6, -4), [2.7, 'onto', wrist, 0.3], [3, 'down', 'KeyF'], [3.1, 'mouse', 0], [3.2, 'glide', 0.3, 0.55, 1.6], [5.6, 'free', 0], [5.7, 'up', 'KeyF'], ...zoom(5.9, 6.5, 4),
    [6.7, 'onto', { who: 4, seg: 3 }, 0.8], [7.6, 'onto', port, 0.4], ...zoom(8.1, 9.2, -5.2),
    [9.7, 'press', 'Digit6'], [9.8, 'mouse', 0], [9.8, 'free', 0],
    [12.1, 'press', 'Space'], [12.2, 'mouse', 2], [12.2, 'glide', 0.95, 0.56, 1.4], [13.7, 'free', 2],
    [13.8, 'press', 'Digit1'], [13.9, 'press', 'Space'], ...zoom(14, 15, 5.6),
    [15.3, 'move', 0.6, 0.45], [15.7, 'press', 'KeyO'], [15.9, 'down', 'ArrowLeft'], [17.3, 'up', 'ArrowLeft'], [17.5, 'press', 'KeyO'], [17.6, 'press', 'Space'],
    [19.4, 'down', 'KeyD'], [21.8, 'up', 'KeyD'],
  ],
  check(log) {
    const at = (t) => log.find((e) => near(e, t)), good = (ok, what) => `${ok ? 'good ' : 'FAULT'} ${what}`, r = (v) => v?.map?.((x) => +x.toFixed(2)) ?? v;
    const held = log.filter((e) => e.t > 3.3 && e.t < 5.5 && e.holding).length;
    const lines = [good(held > 60, `held for ${held} pictures`)];
    for (const t of [1.4, 3, 4, 5.4, 7.5, 9.6, 12, 13.7, 15.2, 17.2, 19.3, 21.5]) { const e = at(t); lines.push(`${t}  under ${JSON.stringify(e.under)?.slice(0, 160)}  wrist ${r(e.screen.wrist)} ${r(e.places.wrist)}  port ${r(e.screen.port)}  view ${JSON.stringify(e.view, (k, v) => typeof v === 'number' ? +v.toFixed(2) : v)}`); }
    return lines;
  },
};
