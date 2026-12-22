/** The forces drawn over a man who is pushed, over the shooter as he fires, and over a moment that was not drawn with them when it was shown. */
import { at, say } from './checks.mjs';

export default {
  seconds: 6,
  play: [
    [0, 'onto', { who: 4, seg: 1 }, 1], [0.1, 'press', 'KeyO'],
    ...Array.from({ length: 24 }, (_, i) => [0.4 + i / 60, 'wheel', -4, 0, true]),
    [1.1, 'onto', { who: 4, seg: 3 }, 0.4], [1.4, 'press', 'Digit3'], [1.5, 'down', 'KeyV'], [2.9, 'up', 'KeyV'],
    [3.4, 'press', 'KeyO'], [3.8, 'press', 'Space'], [4, 'down', 'ArrowLeft'], [4.8, 'up', 'ArrowLeft'], [5, 'press', 'KeyO'],
  ],
  check: (log) => [
    say(at(log, 3.3).drawn > 100 && !at(log, 3.7).drawn, `${at(log, 3.3).drawn.toFixed(0)} strokes while it is on, ${at(log, 3.7).drawn} when it is off`),
    say(at(log, 5.9).drawn > 100 && at(log, 5.9).tick === at(log, 4.95).tick, `${at(log, 5.9).drawn.toFixed(0)} strokes over a moment looked back on, ${((log.find((l) => l.t > 5 && l.drawn)?.t ?? 9) - 5).toFixed(2)} s after they were asked for`),
  ],
};
