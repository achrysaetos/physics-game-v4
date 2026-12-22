/** What a player gets when he shoots somebody: he looks closer, turns the view until nothing is in the way, aims at a shoulder and fires. `who` 1 to 5, `turn` in shares of the picture's width. */
import { at, say } from './checks.mjs';

export default ({ who = 1, seg = 6, turn = 0, near = 3, aim = 2.4, after = 5 } = {}) => {
  const mark = { who: +who, seg: +seg, off: [0, 0, 0] }, fire = 1.4 + +aim, end = fire + +after;
  return {
    seconds: end,
    watch: { mark, hips: { who: +who, seg: 0, off: [0, 0, 0] } },
    play: [
      [0, 'move', 0.5, 0.5], [0.2, 'onto', mark, 0.3],
      ...Array.from({ length: +near }, (_, k) => [0.5 + 0.1 * k, 'wheel', -240]),
      ...(+turn ? [[0.9, 'mouse', 2], [0.9, 'glide', 0.5 + +turn, 0.5, 0.35], [1.3, 'free', 2]] : []),
      [1.4, 'onto', mark, +aim],
      [fire, 'mouse', 0], [fire + 0.1, 'free', 0],
    ],
    check(log) {
      const was = at(log, fire - 0.05).places.hips, is = log.at(-1).places.hips;
      return [say(true, `hips from ${was[1].toFixed(2)} to ${is[1].toFixed(2)} m, ${Math.hypot(is[0] - was[0], is[2] - was[2]).toFixed(2)} m along the floor`)];
    },
  };
};
