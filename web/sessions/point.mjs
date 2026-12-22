/** The pointer goes to places, and what it points at must stand still when it does. A click is a shot, also while the view is being turned, and turning or zooming the view leaves the aim alone. */
import { at, far, say, spread } from './checks.mjs';

export default {
  seconds: 4.6,
  play: [
    [0, 'move', 0.5, 0.5],
    [0.4, 'glide', 0.7, 0.45, 0.25],
    [1.2, 'mouse', 0], [1.2, 'free', 0],
    [1.6, 'wheel', -240], [1.7, 'wheel', -240],
    [2.4, 'mouse', 2], [2.4, 'glide', 0.5, 0.5, 0.5], [2.7, 'mouse', 0], [2.75, 'free', 0], [3, 'free', 2],
    [3.5, 'glide', 0.96, 0.4, 0.3],
  ],
  check(log) {
    const late = at(log, 1.15), settled = log.find((l) => l.t > 0.65 && far(l.aim, late.aim) < 0.02), after = (settled.t - 0.65) * 1000;
    const zoomed = log.filter((l) => l.t > 1.6 && l.t < 2.35), turned = log.filter((l) => l.t > 2.45 && l.t < 2.98), edge = log.filter((l) => l.t > 4.1);
    const zoom = spread(zoomed.map((l) => l.under.point)), turn = spread(turned.map((l) => l.aim)), rest = spread(edge.map((l) => l.aim)), picture = spread(log.filter((l) => l.t > 0.7 && l.t < 1.2).map((l) => l.at));
    const flash = (a, b) => log.some((l) => l.t > a && l.t < b && l.light > 0);
    return [
      say(flash(1.2, 1.5) && flash(2.7, 3), 'a click is a shot, and so is one while the view is being turned'),
      say(after < 90, `the aim is settled ${after.toFixed(0)} ms after the pointer stops, ${(far(at(log, 0.65).aim, late.aim) * 100).toFixed(1)} cm from where it was then`),
      say(picture < 0.02, `with the pointer still the picture moves ${(picture * 100).toFixed(1)} cm`),
      say(zoom < 0.05 && zoomed.at(-1).tall < zoomed[0].tall * 0.7, `zooming from ${zoomed[0].tall.toFixed(2)} to ${zoomed.at(-1).tall.toFixed(2)} m moves what is under the pointer by ${(zoom * 100).toFixed(1)} cm`),
      say(turn < 0.02 && Math.abs(turned.at(-1).yaw - turned[0].yaw) > 0.3, `turning the view by ${Math.abs(turned.at(-1).yaw - turned[0].yaw).toFixed(2)} rad moves the aim by ${(turn * 100).toFixed(1)} cm`),
      say(rest < 0.05, `at the edge of the picture the aim moves ${(rest * 100).toFixed(1)} cm once the pointer rests`),
    ];
  },
};
