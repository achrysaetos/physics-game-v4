/** Whoever is pointed at or was hit last is not hidden: the partition sinks before the man behind it, the bench before the man who falls behind it. */
import { at, say } from './checks.mjs';

const behind = { who: 2, seg: 3 }, chest = { who: 1, seg: 3 };
export default {
  seconds: 9,
  play: [
    [0, 'move', 0.3, 0.8], [0.4, 'onto', behind, 0.8], [2, 'mouse', 0], [2.05, 'free', 0], [2.4, 'glide', 0.3, 0.8, 0.4],
    [3.4, 'onto', chest, 0.6], [4, 'wheel', -240], [4.1, 'wheel', -240], [4.2, 'wheel', -240],
    [4.6, 'mouse', 2], [4.6, 'glide', 0.7, 0.3, 0.6], [5.3, 'free', 2], [5.3, 'onto', { who: 1, seg: 5, off: [0, 0.08, 0] }, 0.6], [6.3, 'mouse', 0], [6.35, 'free', 0],
    [6.8, 'glide', 0.2, 0.7, 0.4],
  ],
  watch: { behind, chest },
  check(log) {
    const on = at(log, 1.8).under.hit, late = at(log, 8.8);
    return [
      say(!at(log, 0.2).watch.includes(2), 'nobody is pointed at to begin with'),
      say(on.kind === 'person' && on.index === 2, `pointing at the man behind the partition finds ${on.kind} ${on.index ?? ''}`),
      say(at(log, 3.2).watch.includes(2), 'once hit he stays in view when the pointer has left'),
      say(late.watch.includes(1) && !late.watch.includes(2) && late.places.chest[1] < 0.7, `then the other one, who lies ${late.places.chest[1].toFixed(2)} m high`),
    ];
  },
};
