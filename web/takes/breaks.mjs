/**
 * One pistol bullet into every material of the room, a tenth of a second apart, seen from close by or kept with `only=moment`:
 *   node tools/capture.mjs takes/breaks.mjs /tmp/render/breaks only=moment
 *   python assets/room/look.py OUT hits file=/tmp/render/breaks/<ms>.bin   (the shot server reads files only below /tmp/render)
 * The moment to look at is the second one, 5200.bin: the first one holds every flash and spark since the start.
 * `pick=tile,brick` takes only those, `shots=3` puts more than one into each.
 */
import fs from 'node:fs';
const SPOTS = JSON.parse(fs.readFileSync(new URL('./breaks.json', import.meta.url)));
export default ({ pick, shots = 1, spread = 0.05, at = '5,5.2', slow = 1, fps = 60, to } = {}) => {
  const names = pick ? pick.split(',') : Object.keys(SPOTS), live = names.map((n) => SPOTS[n]).filter((s) => s.from);
  const last = 0.1 + 0.1 * live.length, first = SPOTS[names[0]], when = at.split(',').map(Number);
  return {
    people: [],
    acts: live.flatMap((s, i) => Array.from({ length: +shots }, (_, k) => ({ t: 0.1 + 0.1 * i + 0.017 * k, do: 'shot', args: [...s.from, ...s.to.map((v, j) => v - s.from[j] + (k ? spread * Math.sin(k * 7.3 + j * 2.1 + i) : 0))] }))),
    camera: [{ t: 0, at: first.to, yaw: first.yaw, tilt: first.tilt, tall: first.tall }],
    from: pick && to ? 0.1 : when[0], to: +(to ?? when.at(-1)), every: to ? +slow / +fps : when.length > 1 ? when.slice(0, -1).map((t, i) => [t, when[i + 1] - t]) : last,
  };
};
