/** From the whole room down to the ejection port, a shot at a fiftieth of the speed, and the view turned round it. */
import { at, far, say, spread } from './checks.mjs';

const port = { gun: 0, part: 1, off: [0, 0.004, 0.016] };
export default {
  seconds: 8,
  play: [
    [0, 'onto', { who: 1, seg: 6 }, 0.6], [0.7, 'onto', port, 0.35],
    ...Array.from({ length: 66 }, (_, i) => [1.35 + i / 60, 'wheel', -5.2, 0, true]),
    [3, 'press', 'Digit6'], [3.1, 'mouse', 0], [3.1, 'free', 0],
    [3.6, 'press', 'Digit5'],
    [6, 'press', 'Space'], [6.2, 'mouse', 2], [6.2, 'glide', 0.9, 0.7, 1], [7.4, 'free', 2],
  ],
  check(log) {
    const here = log.filter((l) => l.t > 2.9), { tall } = here[0], off = here.map((l) => l.screen.port);
    const out = Math.max(...off.flatMap(([x, y]) => [Math.abs(x - 0.5), Math.abs(y - 0.5)]));
    const on = (l) => l.aim.map((v, i) => v - l.places.him[i]), moved = spread(here.map(on)), back = far(on(here[0]), on(at(log, 0.65)));
    return [
      say(tall < 0.16, `the picture is ${(tall * 100).toFixed(1)} cm high`),
      say(out < 0.42, `the ejection port gets at most ${out.toFixed(2)} of the picture from its middle, through the shot and the turn`),
      say(back < 0.05, `he aims ${(back * 100).toFixed(0)} cm beside where he did before the pointer went to his gun`),
      say(moved < 0.02, `his aim moves ${(moved * 100).toFixed(1)} cm while his gun is looked at`),
    ];
  },
  watch: { port, him: { who: 1, seg: 6 } },
};
