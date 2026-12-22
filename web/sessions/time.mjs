/** Shots, then time held on a flash, wound back and forth, stepped through and played again. Whatever was on screen must come back, and holding must hold. */
import { at, say } from './checks.mjs';

export default {
  seconds: 9,
  play: [
    [0, 'onto', { who: 1, seg: 6 }, 0.6],
    ...[0.8, 1, 1.2].flatMap((t) => [[t, 'mouse', 0], [t + 0.05, 'free', 0]]),
    [1.25, 'press', 'Space', 'flash'],
    [1.6, 'press', 'Space'],
    [2.2, 'down', 'ArrowLeft'], [3.6, 'up', 'ArrowLeft'],
    [3.9, 'press', 'Comma'], [4, 'press', 'Comma'], [4.1, 'press', 'Period'],
    [4.3, 'press', 'Digit5'], [4.4, 'down', 'Period'], [5.4, 'up', 'Period'],
    [5.5, 'press', 'Digit1'], [5.6, 'press', 'Space'],
    [7.6, 'down', 'ArrowLeft'], [7.6, 'down', 'ShiftLeft'], [7.9, 'up', 'ArrowLeft'], [7.9, 'up', 'ShiftLeft'],
    [8.1, 'press', 'KeyR'], [8.3, 'press', 'Space'],
  ],
  check(log) {
    const tick = (t) => at(log, t).tick, between = (a, b) => log.filter((l) => l.t > a && l.t < b), steps = (a, b) => { const r = between(a, b); return r.slice(1).map((l, i) => l.tick - r[i].tick); };
    const held = between(1.3, 1.58), back = steps(2.25, 3.6), on = steps(4.8, 5.4).filter(Boolean), again = steps(5.7, 6.5);
    const shown = new Map(between(0, 2.2).map((l) => [l.tick, l.light])), flashes = between(2.25, 3.6).filter((l) => l.light).length, was = [...shown].filter(([t, light]) => light && t >= tick(3.6)).length;
    const wrong = between(2.25, 3.6).filter((l) => shown.has(l.tick) && !!shown.get(l.tick) !== !!l.light).length;
    return [
      say(held.every((l) => l.tick === held[0].tick && l.light === held[0].light), `time stands at ${held[0].tick} while held, ${held[0].light ? 'with' : 'without'} a flash`),
      say(back.every((d) => d < 0 && d >= -210), `winding back goes ${Math.min(...back)} to ${Math.max(...back)} base steps a picture, never stops and never jumps`),
      say(was > 0 && flashes === was && !wrong, `${flashes} pictures with a flash on the way back, ${was} when it ran, ${wrong} differ`),
      say(tick(3.98) - tick(3.88) === -100 || Math.abs(tick(3.98) - tick(3.88) + 100) < 20, `a step back is ${tick(3.98) - tick(3.88)}, a second one ${tick(4.08) - tick(3.98)}, one on is ${tick(4.25) - tick(4.08)}`),
      say(on.length > 6 && on.every((d) => d === 5), `at a twentieth, the held key goes on by ${[...new Set(on)].join(' and ')} base steps, ${on.length} times in 0.6 s`),
      say(again.every((d) => d > 60 && d < 140), `played again it runs ${Math.min(...again)} to ${Math.max(...again)} base steps a picture`),
      say(at(log, 7.55).tick === at(log, 7.55).head, 'and runs into the present'),
      say(at(log, 8.2).head === at(log, 8.2).tick && at(log, 8.2).head < at(log, 7.55).head, 'reloading in the past starts a new story there'),
      say(at(log, 8.95).tick > at(log, 8.3).tick + 3000, 'which goes on'),
    ];
  },
};
