/** Test 4: a limp body `into` = stairs, railing, pile (onto another body), or drag (pulled along the floor by the wrist). The pushes are those of sim/tests/falls.rs. */
const PI = Math.PI, push = (who, seg, j) => ({ t: 0, do: 'shove', at: { who, seg }, args: j });
const SCENES = {
  stairs: { people: [{ id: 'p02', at: [4.15, 1.02, -3.2], yaw: -PI / 2, limp: true }], acts: [push(0, 3, [-110, 0, 0])], at: [2.9, 0.5, -2.9], yaw: -0.45, tilt: 0.35, tall: 2.6, to: 6 },
  railing: { people: [{ id: 'p03', at: [4.5, 1.02, -2.45], yaw: 0, limp: true }], acts: [push(0, 3, [0, 60, 170]), push(0, 0, [0, 130, 120])], at: [4.4, 0.7, -1.7], yaw: -0.7, tilt: 0.3, tall: 2.8, to: 6 },
  pile: { people: [{ id: 'p04', at: [-0.6, 0, -0.2], yaw: 0, limp: true }, { id: 'p05', at: [0.35, 0, 0.75], yaw: -PI / 2 }], acts: [{ ...push(0, 3, [0, 0, 60]) }, { t: 2.5, do: 'shot', at: { who: 1, seg: 5, off: [1.5, 0.05, 0] }, args: [-1, 0, 0] }, { t: 2.52, do: 'shove', at: { who: 1, seg: 3 }, args: [-60, 0, 0] }], at: [-0.5, 0.45, 0.6], yaw: -0.6, tilt: 0.45, tall: 2.3, from: 2, to: 8 },
};
export default ({ into = 'stairs', yaw, tilt, tall, from, to, fps = 30, slow = 1, id = 'p02', hx = 0.61, hy = 0.15, hz = 0.56, far = 2.4, force = 900 } = {}) => {
  if (into === 'drag') {
    const go = Array.from({ length: 146 }, (_, k) => { const u = Math.min(1, k / 100), s = u * u * (3 - 2 * u); return { t: 0.55 + k / 40, do: 'haul', who: +hx - s * +far, args: [+hy + Math.min(0.35, k * 0.02), +hz] }; });
    return { people: [{ id, at: [1.2, 0, 0.6], yaw: 0.4, limp: true }], settle: 4, acts: [{ t: 0.5, do: 'grab', at: { who: 0, seg: 13 }, args: [+force] }, ...go, { t: 4.2, do: 'release' }],
      camera: [{ t: 0, at: { who: 0, seg: 2 }, yaw: +(yaw ?? -0.3), tilt: +(tilt ?? 0.5), tall: +(tall ?? 2.4) }], from: +(from ?? 0.2), to: +(to ?? 5.5), every: +slow / +fps };
  }
  const s = SCENES[into];
  return { people: s.people, settle: 0, acts: s.acts, camera: [{ t: 0, at: s.at, yaw: +(yaw ?? s.yaw), tilt: +(tilt ?? s.tilt), tall: +(tall ?? s.tall) }], from: +(from ?? s.from ?? 0), to: +(to ?? s.to), every: +slow / +fps };
};
