//! What the outside sees of a world, as flat arrays. Layouts are in docs/CONTRACTS.md and web/src/render/frame.ts.
use crate::body::Tag;
use crate::damage::{Look, Mark3};
use crate::gun::gunmech::{AnyGun, Mechanism, Part};
use crate::math::*;
use crate::person::SEGS;
use crate::world::*;

pub const COUNT: usize = 20;
/// Index of each array in `Views::of`.
pub mod id {
    pub const BODIES: usize = 0;
    pub const BONES: usize = 1;
    pub const FINGERS: usize = 2;
    pub const FACE: usize = 3;
    /// 13 each: person, then the 12 of `PersonView.wounds`.
    pub const WOUNDS: usize = 4;
    /// For every gun, then every magazine outside one: which gun it is, how many poses follow, then 7 for the frame and
    /// each part. Zeros for what is not there.
    pub const GUNS: usize = 5;
    pub const ROUNDS: usize = 6;
    pub const BULLETS: usize = 7;
    pub const SHARDS: usize = 8;
    pub const MARKS: usize = 9;
    pub const GRAINS: usize = 10;
    pub const LIGHT: usize = 11;
    pub const EVENTS: usize = 12;
    pub const PANES: usize = 13;
    /// Extinction per metre in every cell of the room, 48 x 13 x 30, or nothing in clear air.
    pub const AIR: usize = 14;
    /// Who lies where for picking: one body id for each row of BODIES.
    pub const IDS: usize = 15;
    /// Small clouds of smoke and dust, 11 each: middle, covariance xx yy zz xy xz yz, extinction area, material or -1 for smoke.
    pub const CLOUDS: usize = 16;
    /// Hot gas and sparks seen since the last frame, 11 each: middle, covariance, joules of light, kelvin.
    pub const GLOW: usize = 17;
    /// For every person how many nodes follow, then four words each. See `soft::Soft::show`.
    pub const SOFT: usize = 18;
    /// Cardboard boxes that have given, 8 each: which prop, what is left of width, height and depth, how far each flap is bent.
    pub const FOLDS: usize = 19;
}

/// While the crack front runs the pane is drawn as one sheet; after that every shard is drawn on its own.
const CRACKING: f64 = 0.0018;

/// `coarse` leaves out what cannot be seen from afar: the skin of the hands point by point.
#[derive(Default)]
pub struct Views { pub of: [Vec<f32>; COUNT], pub coarse: bool }

fn pose(o: &mut Vec<f32>, x: V3, q: Q) { for v in [x.x, x.y, x.z, q.x, q.y, q.z, q.w] { o.push(v as f32); } }
fn put(o: &mut Vec<f32>, v: &[f64]) { for x in v { o.push(*x as f32); } }
fn vec(o: &mut Vec<f32>, v: V3) { put(o, &[v.x, v.y, v.z]); }

/// What stands for a gun part that is not there.
const GONE: [f32; 7] = [0.0; 7];

/// Stands among the rounds where their guns are 0 to 2.
const WAD: usize = 3;

/// `kind` as in `AnyGun::kind`.
fn round(o: &mut Vec<f32>, kind: usize, spent: bool, x: V3, q: Q, heat: f64) {
    o.push((2 * kind + spent as usize) as f32);
    pose(o, x, q);
    o.push(heat as f32);
}

impl Views {
    /// `since` is the tick of the last frame shown. Flash light and events are moved out of the world.
    pub fn fill(&mut self, w: &mut World, since: u64) {
        for v in &mut self.of { v.clear(); }
        let h = w.rates.h;
        let of = &mut self.of;
        for i in 1..w.bodies.len() {
            let b = &w.bodies[i];
            if !b.alive { continue; }
            match b.tag {
                Tag::Prop(d) => { of[id::BODIES].push(d as f32); let (x, q) = w.shown(i as u32); pose(&mut of[id::BODIES], x, q); of[id::IDS].push(i as f32); }
                Tag::Round(k) => {
                    let r = &w.rounds[k as usize];
                    let (x, q) = r.head(w);
                    round(&mut of[id::ROUNDS], r.kind as usize, r.spent, x, q, r.heat(w.time()));
                }
                _ => {}
            }
        }
        for p in &w.people {
            for b in p.seg { let (x, q) = w.shown(b); pose(&mut of[id::BONES], x, q); }
            for finger in p.fingers().iter().flatten() { put(&mut of[id::FINGERS], finger); }
            put(&mut of[id::FACE], &p.face(w.tick, h));
            crate::soft::show(p, w, !self.coarse, &mut of[id::SOFT]);
            for o in &p.harm.openings {
                of[id::WOUNDS].push(p.id as f32);
                of[id::WOUNDS].push(o.seg as f32);
                vec(&mut of[id::WOUNDS], o.at);
                put(&mut of[id::WOUNDS], &[o.radius, o.lost, (w.tick - o.born) as f64 * h, o.seed]);
                vec(&mut of[id::WOUNDS], o.n);
                of[id::WOUNDS].push(o.kind as usize as f32);
            }
        }
        for g in &w.guns {
            let at = g.pose(w);
            let o = &mut of[id::GUNS];
            let (kind, parts) = (g.mech.kind(), g.mech.parts());
            o.extend([kind as f32, 1.0 + parts.len() as f32]);
            pose(o, at.translation, at.rotation);
            for part in parts {
                match g.mech.part_pose(*part) { Some((x, q)) => pose(o, at.transform_point(x), at.rotation * q), None => o.extend(GONE) }
            }
            for (r, x, q) in g.mech.cartridges() { round(&mut of[id::ROUNDS], kind, r.spent, at.transform_point(x), at.rotation * q, r.heat); }
        }
        for m in &w.mags {
            let (o, q) = (w.origin(m.body), w.kin[m.body as usize].q);
            let own = [(Part::Magazine, (V3::ZERO, Q::IDENTITY)), (Part::Follower, m.mag.follower_pose()), (Part::MagSpring, m.mag.spring_pose())];
            let g = &mut of[id::GUNS];
            let (kind, parts) = (m.mag.kind(), AnyGun::parts_of(m.mag.kind()));
            g.extend([kind as f32, 1.0 + parts.len() as f32]);
            g.extend(GONE);
            // One that went into a gun leaves an empty row, so that the others keep their numbers.
            let lies = w.bodies[m.body as usize].alive;
            for part in parts {
                match own.iter().find(|p| lies && p.0 == *part) { Some((_, (x, r))) => pose(g, o + q * *x, q * *r), None => g.extend(GONE) }
            }
            if lies { for (r, x, a) in m.mag.rounds() { round(&mut of[id::ROUNDS], kind, r.spent, o + q * x, q * a, r.heat); } }
        }
        for f in &w.damage.flying {
            // Inside a wall it is out of sight.
            if f.wait > 0.0 { continue; }
            vec(&mut of[id::BULLETS], f.b.pos);
            vec(&mut of[id::BULLETS], f.b.vel);
            put(&mut of[id::BULLETS], &[f.b.kind.load().calibre, f.b.deform]);
        }
        for s in &w.damage.panes {
            if s.pane.whole() || w.time() - s.crazed_at < CRACKING { continue; }
            for k in 0..s.pane.shards.len() {
                if !s.pane.is_standing(k) { continue; }
                let (x, q) = s.pane.pose(k);
                of[id::SHARDS].push(s.defs[k] as f32);
                pose(&mut of[id::SHARDS], x, q);
            }
        }
        for (i, c) in w.debris.chips.iter().enumerate() {
            if !c.alive { continue; }
            let (x, q) = c.pose(w, w.debris.lag(w, i as u32));
            if let Look::Wad = w.damage.defs[c.def as usize].look { round(&mut of[id::ROUNDS], WAD, false, x, q, 0.0); continue; }
            of[id::SHARDS].push(c.def as f32);
            pose(&mut of[id::SHARDS], x, q);
        }
        for c in &w.cartons {
            let (Tag::Prop(d), Some(f)) = (w.bodies[c.body as usize].tag, c.shown()) else { continue };
            of[id::FOLDS].push(d as f32);
            put(&mut of[id::FOLDS], &f);
        }
        for m in &w.damage.marks {
            of[id::MARKS].push(m.kind as f32);
            of[id::MARKS].push(m.body as f32);
            for v in [m.pos, m.n, m.t] { vec(&mut of[id::MARKS], v); }
            put(&mut of[id::MARKS], &[m.size, m.depth, m.seed]);
        }
        for s in w.specks.live() {
            vec(&mut of[id::GRAINS], s.now(w));
            put(&mut of[id::GRAINS], &[s.size, s.opacity, (s.kind + 16 * s.mat as u32) as f64, s.heat, s.seed]);
        }
        // What moved while the shutter was open is smeared along its way.
        let open = 0.5 * (w.tick - since.min(w.tick)) as f64 * h;
        for c in &w.gas.clouds {
            let (at, mut s) = c.now(w.tick, h);
            let way = c.v * open.min(((w.tick - c.first) as f64 + 1.0) * h);
            s.along(way.clamp_length_max(0.35), 1.0 / 12.0);
            vec(&mut of[id::CLOUDS], at);
            put(&mut of[id::CLOUDS], &s.0);
            put(&mut of[id::CLOUDS], &[c.area, if c.of == crate::gas::SMOKE { -1.0 } else { c.of as f64 }]);
        }
        w.gas.shine(w.tick, h);
        // All the burning gas of one shot as one lamp. The share of a glow that eyes see grows about as the seventh power
        // of its temperature.
        for f in w.gas.flashes.clone() {
            let (mut at, mut joules, mut seen, mut far) = (V3::ZERO, 0.0, 0.0, 0.0);
            for i in 0..w.gas.glow.len() {
                if w.gas.glow[i].id != f.id { continue; }
                w.gas.glow[i].at = f.carry(w, &w.gas.glow[i]);
                let g = &w.gas.glow[i];
                let k = g.joules * (g.kelvin / 2000.0).powi(7);
                at += g.at * k;
                far += (g.at.length_squared() + g.spread.trace()) * k;
                joules += g.joules;
                seen += k;
            }
            if joules <= 0.0 { continue; }
            let at = at / seen;
            let l = &mut of[id::LIGHT];
            vec(l, at);
            vec(l, f.dir);
            put(l, &[joules, 2000.0 * pow(seen / joules, 1.0 / 7.0), ((far / seen - at.length_squared()).max(0.0) / 3.0).sqrt()]);
        }
        for g in w.gas.glow.drain(..) {
            vec(&mut of[id::GLOW], g.at);
            put(&mut of[id::GLOW], &g.spread.0);
            put(&mut of[id::GLOW], &[g.joules, g.kelvin]);
        }
        for e in w.events.drain(..) { of[id::EVENTS].extend(e.pack(since, h)); }
        let now = w.time();
        for s in &w.damage.panes {
            let p = &s.pane;
            let at = p.strikes.first().map_or([0.0, 0.0], |k| [k.at.x, k.at.y]);
            let state = if p.whole() { 0.0 } else if now - s.crazed_at < CRACKING { 1.0 } else { 2.0 };
            put(&mut of[id::PANES], &[state, at[0], at[1], p.shards.first().map_or(0.0, |s| (s.dice.seed & 0xffff) as f64), now - s.crazed_at, p.spec.dice_size().min(0.05), 0.0, 0.0]);
        }
        w.air.room(&mut of[id::AIR]);
    }
}

fn mesh(o: &mut Vec<f32>, m: &failure::Mesh) {
    o.push(m.pos.len() as f32);
    for p in &m.pos { o.extend(p); }
    for n in &m.nrm { o.extend(n); }
    for l in &m.layer { o.push(*l as f32); }
    o.extend(&m.amount);
    o.push(m.sky.len() as f32);
    let byte = |x: f32| ((x * 127.0).round() as i32 + 127) as u32;
    for s in &m.sky { o.push((byte(s[0]) | byte(s[1]) << 8 | byte(s[2]) << 16) as f32); }
    o.push(m.tri.len() as f32);
    for t in &m.tri { o.extend(t.map(|i| i as f32)); }
}

fn frame(o: &mut Vec<f32>, f: &failure::Frame) { for v in [f.o, f.u, f.v, f.n] { vec(o, v); } }
fn outline(o: &mut Vec<f32>, p: &[parry3d_f64::glamx::DVec2]) { o.push(p.len() as f32); for q in p { put(o, &[q.x, q.y]); } }

/// material, prop or -1, entry frame, core (seed, radius, pit, lead, powder, ragged, strata), whether the last cut is the far face, cuts, mesh.
pub fn scar(o: &mut Vec<f32>, s: &Mark3) {
    o.clear();
    put(o, &[s.mat as f64, s.prop as f64]);
    frame(o, &s.scar.frame);
    let c = &s.scar.core;
    put(o, &[(s.scar.seed & 0xffff) as f64, c.radius, c.pit, c.lead, c.powder, c.ragged, c.strata.len() as f64]);
    for &(shows, to) in &c.strata { put(o, &[shows as f64, to.min(1.0)]); }
    put(o, &[s.scar.back.is_some() as u32 as f64, s.geometry.cuts.len() as f64]);
    for k in &s.geometry.cuts { frame(o, &k.frame); o.push(k.deep as f32); outline(o, &k.outline); }
    mesh(o, &s.geometry.mesh);
}

/// material, then 0 and a mesh, or 1 and a raft: centre, thickness, die pitch, strike, seed, outline. A mesh is followed by
/// 0, or by 1, the prop it broke off or -1, the frame of the hit there, and the piece in that frame.
pub fn def(o: &mut Vec<f32>, d: &crate::damage::Def) {
    o.clear();
    o.push(d.mat as f32);
    match &d.look {
        Look::Mesh(m) => {
            o.push(0.0);
            mesh(o, m);
            o.push(d.from.is_some() as u32 as f32);
            if let Some(f) = &d.from { o.push(f.prop as f32); frame(o, &f.face); frame(o, &f.lay); }
        }
        // Drawn from the model, as the shells are.
        Look::Wad => { o.push(0.0); mesh(o, &failure::Mesh::default()); o.push(0.0); }
        Look::Raft(s) => {
            o.push(1.0);
            put(o, &[s.centre.x, s.centre.y, s.thick, s.dice.pitch, s.dice.origin.x, s.dice.origin.y, (s.dice.seed & 0xffff) as f64]);
            outline(o, &s.poly);
        }
    }
}

/// What the physics overlay draws, in the shapes of `OverlayItems` in web/src/render/frame.ts. Last in each row is its place in `OVERLAY_COLORS`.
#[derive(Default)]
struct Sketch { lines: Vec<f32>, points: Vec<f32>, arrows: Vec<f32>, arcs: Vec<f32>, areas: Vec<f32>, n: usize }

mod ink {
    pub const HAND: f64 = 0.0;
    pub const BULLET: f64 = 1.0;
    pub const SUPPORT: f64 = 2.0;
    pub const FORCE: f64 = 3.0;
    pub const WEIGHT: f64 = 4.0;
    pub const TORQUE: f64 = 5.0;
    pub const BONE: f64 = 6.0;
}

impl Sketch {
    fn line(&mut self, a: V3, b: V3, c: f64) { vec(&mut self.lines, a); vec(&mut self.lines, b); put(&mut self.lines, &[c]); }
    fn dot(&mut self, a: V3, px: f64, c: f64) { vec(&mut self.points, a); put(&mut self.points, &[px, c]); }
    fn arrow(&mut self, a: V3, d: V3, c: f64) { vec(&mut self.arrows, a); vec(&mut self.arrows, d); put(&mut self.arrows, &[c]); }
    fn arc(&mut self, a: V3, turn: V3, r: f64, c: f64) { vec(&mut self.arcs, a); vec(&mut self.arcs, turn); put(&mut self.arcs, &[r, c]); }
    fn area(&mut self, p: &[V3], c: f64) { put(&mut self.areas, &[c, p.len() as f64]); for q in p { vec(&mut self.areas, *q); } self.n += 1; }
}

/// The corners of the smallest fence round these points, seen from above.
fn fence(mut p: Vec<V3>) -> Vec<V3> {
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.z.total_cmp(&b.z)));
    let mut out: Vec<V3> = vec![];
    for back in [false, true] {
        let from = out.len();
        for i in 0..p.len() {
            let q = p[if back { p.len() - 1 - i } else { i }];
            while out.len() >= from + 2 && { let (a, b) = (out[out.len() - 2], out[out.len() - 1]); (b.x - a.x) * (q.z - a.z) - (b.z - a.z) * (q.x - a.x) <= 0.0 } { out.pop(); }
            out.push(q);
        }
        out.pop();
    }
    out
}

fn within(p: &[V3], q: V3) -> bool { p.len() > 2 && (0..p.len()).all(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); (b.x - a.x) * (q.z - a.z) - (b.z - a.z) * (q.x - a.x) >= 0.0 }) }

/// Metres an arrow is long for each newton, and radians an arc turns for each newton metre.
const LONG: f64 = 1.0 / 1500.0;
const TURN: f64 = 1.0 / 45.0;

pub fn overlay(o: &mut Vec<f32>, w: &World) {
    let mut s = Sketch::default();
    for (_, a, b) in &w.damage.paths { s.line(*a, *b, ink::BULLET); }
    let mut stands: Vec<Vec<V3>> = vec![vec![]; w.people.len()];
    let who = |w: &World, b: u32| match w.bodies[b as usize].tag { Tag::Segment { person, .. } => Some(person), _ => None };
    for &i in &w.active {
        let p = &w.pairs[i as usize];
        if !p.touching { continue; }
        let (a, b) = (who(w, p.a), who(w, p.b));
        let (at, f) = (w.kin[p.a as usize].x + p.ca_r, (p.n * p.load() + p.drag()) / w.rates.h);
        // The floor pushes the man, not the other way round.
        let f = if p.b == 0 || (a.is_some() && b.is_none()) { -f } else { f };
        if f.length() > if a.is_some() && a == b { 20.0 } else { 4.0 } { s.arrow(at, f * LONG, ink::FORCE); }
        for (me, up) in [(a, -p.n.y), (b, p.n.y)] {
            if a == b || up < 0.5 { continue; }
            if let Some(me) = me { stands[me as usize].extend(p.pts.iter().filter(|q| q.touching && q.ln > 0.0).map(|q| w.kin[p.a as usize].x + q.ra)); }
        }
    }
    for (p, stands) in w.people.iter().zip(stands) {
        for k in 1..SEGS { s.line(w.origin(p.seg[crate::person::PARENT[k]]), w.origin(p.seg[k]), ink::BONE); }
        for &j in &p.joint {
            let j = &w.joints[j as usize];
            let k = &w.kin[j.b as usize];
            let t = w.kin[j.a as usize].rot * (M3::from_quat(j.fa) * j.tau);
            if t.length() > 1.5 { s.arc(k.x + k.rot * j.lb, (t * TURN).clamp_length_max(5.0), 0.035 + 0.0004 * t.length().min(150.0), ink::TORQUE); }
        }
        let (c, v) = p.com(w);
        let on = fence(stands);
        let floor = if on.is_empty() { p.balance.floor } else { on.iter().map(|q| q.y).sum::<f64>() / on.len() as f64 };
        let foot = v3(c.x, floor, c.z);
        // Where he would come to a stop over a foot put down now: past the edge of what he stands on, he has to step or fall.
        let stop = foot + v3(v.x, 0.0, v.z) * ((c.y - floor).max(0.05) / G).sqrt();
        if on.len() > 2 { s.area(&on, if within(&on, stop) { ink::SUPPORT } else { ink::FORCE }); }
        s.line(c, foot, ink::WEIGHT);
        s.line(foot, stop, ink::WEIGHT);
        s.dot(c, 4.5, ink::WEIGHT);
        s.dot(stop, 3.0, ink::WEIGHT);
    }
    // Where the barrel of a gun in somebody's hands points now.
    for i in 0..w.people.len() {
        let Some(g) = w.people[i].shooter.as_ref().and_then(|s| s.gun) else { continue };
        let (at, d) = w.guns[g].bore(w);
        let own = w.guns[g].body;
        let far = w.ray(at, d, 30.0, |w, c| w.colliders[c as usize].body == own || who(w, w.colliders[c as usize].body) == Some(i as u32)).map_or(30.0, |h| h.t);
        s.line(at, at + d * far, ink::BULLET);
        s.dot(at + d * far, 2.5, ink::BULLET);
    }
    if let Some((_, at, f)) = crate::hand::feel(w) { s.dot(at, 4.0, ink::HAND); s.arrow(at, f * LONG, ink::HAND); }
    o.clear();
    put(o, &[s.lines.len() as f64, s.points.len() as f64, s.arrows.len() as f64, s.arcs.len() as f64, s.n as f64]);
    for part in [&s.lines, &s.points, &s.arrows, &s.arcs, &s.areas] { o.extend(part); }
}
