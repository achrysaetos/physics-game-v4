/** From the whole room down to the ejection port, a shot at a fiftieth of the speed, and the view turned round it. */
import { say, spread } from './checks.mjs';

const port = { gun: 0, part: 1, off: [0, 0.004, 0.016] };
export default {
  seconds: 7,
  play: [
    [0, 'onto', port, 1.9],
    ...Array.from({ length: 66 }, (_, i) => [0.3 + i / 60, 'wheel', -5.2, 0, true]),
    [2, 'press', 'Digit6'], [2.1, 'mouse', 0], [2.1, 'free', 0],
    [2.6, 'press', 'Digit5'],
    [5, 'press', 'Space'], [5.2, 'mouse', 2], [5.2, 'glide', 0.9, 0.7, 1], [6.4, 'free', 2],
  ],
  check(log) {
    const here = log.filter((l) => l.t > 1.7), { tall } = here[0], off = here.map((l) => l.screen.port);
    const out = Math.max(...off.flatMap(([x, y]) => [Math.abs(x - 0.5), Math.abs(y - 0.5)]));
    const moved = spread(here.map((l) => l.aim));
    return [
      say(tall < 0.16, `the picture is ${(tall * 100).toFixed(1)} cm high`),
      say(out < 0.42, `the ejection port gets at most ${out.toFixed(2)} of the picture from its middle, through the shot and the turn`),
      say(moved < 0.02, `his aim moves ${(moved * 100).toFixed(1)} cm while his gun is looked at`),
    ];
  },
  watch: { port },
};
