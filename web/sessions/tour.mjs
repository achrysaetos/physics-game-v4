/** One film of everything the hands can do: point at the man behind the partition, aim, zoom to the ejection port, a slow shot, a look round it, back out, the shot wound back, the forces, a man dragged by the wrist, a walk. */
const wrist = { who: 1, seg: 9 }, port = { gun: 0, part: 1, off: [0, 0.004, 0.016] };
const zoom = (from, to, per) => Array.from({ length: Math.round((to - from) * 60) }, (_, i) => [from + i / 60, 'wheel', per, 0, true]);
const AFTER = 2;
export default {
  seconds: 21,
  play: [
    [0.2, 'onto', { who: 2, seg: 3 }, 0.8],
    ...[
      [0, 'onto', { who: 4, seg: 3 }, 0.8], [0.9, 'onto', port, 0.4], ...zoom(1.4, 2.5, -5.2),
      [3, 'press', 'Digit6'], [3.1, 'mouse', 0], [3.1, 'free', 0],
      [5.4, 'press', 'Space'], [5.5, 'mouse', 2], [5.5, 'glide', 0.95, 0.75, 1.4], [7, 'free', 2],
      [7.1, 'press', 'Digit1'], [7.2, 'press', 'Space'], ...zoom(7.3, 8.3, 5.6),
      [8.6, 'move', 0.6, 0.45], [9, 'press', 'KeyO'], [9.2, 'down', 'ArrowLeft'], [10.6, 'up', 'ArrowLeft'], [10.8, 'press', 'KeyO'], [10.9, 'press', 'Space'],
      [12.2, 'onto', wrist, 0.9], ...zoom(12.5, 13, -2), [13, 'down', 'KeyF'], [13.2, 'mouse', 0], [13.3, 'glide', 0.45, 0.6, 1.5], [15.4, 'free', 0], [15.5, 'up', 'KeyF'],
      ...zoom(15.7, 16.2, 3), [16.2, 'down', 'KeyD'], [18.6, 'up', 'KeyD'],
    ].map(([t, ...what]) => [t + AFTER, ...what]),
  ],
};
