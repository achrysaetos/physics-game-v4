//! What a person who was shot does, in numbers: how high a shoe goes once they are down, how long a hand is on the wound,
//! how far the struck arm stands off, how they come down. Reviewers name such things by eye; this finds them in seconds.
use sim::math::*;
use sim::person::*;
use sim::world::World;

/// Thirty looks a second.
const DT: f64 = 1.0 / 30.0;

#[derive(Default)]
pub struct Audit { looks: Vec<Look> }

struct Look { t: f64, hips: f64, down: bool, shoe: [f64; 2], hip: [f64; 2], knee: [f64; 2], load: [f64; 2], feet: [V3; 2], arm: [f64; 2], palm: [f64; 2], trunk: V3, chest: V3, face: V3, neck: V3, head: f64, head_y: f64, com: V3, elbow: [f64; 2] }

impl Audit {
    pub fn look(&mut self, t: f64, p: &Person, w: &World) {
        if self.looks.last().map_or(false, |l| t < l.t + DT - 1e-6) { return; }
        let o = |s: usize| w.origin(p.seg[s]);
        let q = |s: usize| w.kin[p.seg[s] as usize].q;
        let c = |j: usize| w.joints[p.joint[j] as usize].c * 57.3;
        let holes: Vec<V3> = p.harm.spots.iter().map(|s| o(s.seg) + q(s.seg) * s.at).collect();
        let along = |s: usize| (q(s) * (p.def.tip(s) - p.def.joint(s))).normalize_or_zero();
        self.looks.push(Look {
            t, hips: o(PELVIS).y - p.balance.floor, down: o(PELVIS).y - p.balance.floor < 0.30,
            shoe: [16, 20].map(|s| { let (a, b) = (o(s).y, o(s + 1).y); a.max(b) - p.balance.floor }),
            hip: [13, 17].map(|j| c(j).x), knee: [14, 18].map(|j| c(j).x),
            load: [16, 20].map(|s| p.load[s] + p.load[s + 1]), feet: [16, 20].map(|s| o(s)),
            arm: [7, 11].map(|s| along(s).dot(q(CHEST) * -V3::Y).clamp(-1.0, 1.0).acos() * 57.3),
            palm: [HAND_L, HAND_R].map(|h| { let s = p.def.hand((h == HAND_R) as usize); let at = o(h) + q(h) * (s.grip - s.palm * 0.016); holes.iter().map(|x| (at - *x).length()).fold(9.0, f64::min) }),
            elbow: [(8, 7), (12, 11)].map(|(e, s)| o(e).y - o(s).y), trunk: (0..3).fold(V3::ZERO, |a, j| a + c(j)), chest: q(CHEST) * V3::Y, neck: o(HEAD), face: { let f = q(PELVIS) * V3::Z; v3(f.x, 0.0, f.z).normalize_or_zero() },
            head: (q(HEAD) * V3::Y).y, head_y: o(HEAD).y - p.balance.floor, com: p.com(w).0,
        });
    }

    /// `hit` is when the bullet struck and `side` the struck arm, 0 left.
    pub fn tell(&self, hit: f64, side: usize) {
        let l: Vec<&Look> = self.looks.iter().filter(|l| l.t >= hit).collect();
        if l.is_empty() { return; }
        let s = |t: f64| t - hit;
        let down = l.iter().position(|l| l.down);
        // The hardest bend in the first half second.
        let at = |a: f64| l.iter().min_by(|x, y| (s(x.t) - a).abs().total_cmp(&(s(y.t) - a).abs())).unwrap().trunk;
        let v = |x: V3| format!("({:.0} {:.0} {:.0})", x.x, x.y, x.z);
        println!("flinch   trunk bend, left, turn at 0 {} | 0.1 {} | 0.2 {} | 0.3 {} | 0.5 {}", v(at(0.0)), v(at(0.1)), v(at(0.2)), v(at(0.3)), v(at(0.5)));
        let mut steps = vec![];
        for f in 0..2 {
            let mut up: Option<usize> = None;
            for (i, x) in l.iter().enumerate().take(down.unwrap_or(l.len())) {
                if x.load[f] < 0.03 { up.get_or_insert(i); } else if let Some(u) = up.take() {
                    let a = &l[u..i];
                    let far = x.feet[f] - l[u].feet[f];
                    let (long, high, hip) = (a.len() as f64 * DT, a.iter().map(|x| x.shoe[f]).fold(0.0, f64::max), a.iter().map(|x| x.hip[f]).fold(-99.0, f64::max));
                    if long > 0.05 && v3(far.x, 0.0, far.z).length() > 0.04 { steps.push((s(l[u].t), format!("{}{:.2}+{:.2} s {:.0} cm far {:.0} high hip {:.0}", ["L", "R"][f], s(l[u].t), long, 100.0 * v3(far.x, 0.0, far.z).length(), 100.0 * high, hip))); }
                }
            }
        }
        // A free foot has a fifth to a third of a second to be somewhere else. Half a second is a leg that hangs in the air.
        for f in 0..2 {
            let mut up: Vec<(f64, f64, f64)> = vec![];
            for x in l.iter().take(down.unwrap_or(l.len())).filter(|x| x.load[f] < 0.03 && x.shoe[f] > 0.10) { match up.last_mut() { Some(r) if x.t < r.1 + 0.05 => { r.1 = x.t; r.2 = r.2.max(x.shoe[f]); } _ => up.push((x.t, x.t, x.shoe[f])) } }
            for r in up.iter().filter(|r| r.1 - r.0 > 0.5) {
                // Where the weight is headed, seen from the foot that carries it: metres ahead and to the left.
                let (i, n) = (l.iter().position(|x| x.t >= r.0).unwrap(), l.iter().position(|x| x.t >= r.1).unwrap());
                let headed = (i.max(1)..=n).step_by(4).map(|k| { let v = (l[k].com - l[k - 1].com) / (l[k].t - l[k - 1].t); let d = l[k].com + v * 0.32 - l[k].feet[1 - f]; let q = l[k].face; format!("({:.2} {:.2})", d.dot(q), d.dot(v3(q.z, 0.0, -q.x))) }).collect::<Vec<_>>().join(" ");
                println!("FAKE     {} leg hangs in the air at {:.2} to {:.2} s, {:.0} cm up, weight {headed}", ["left", "right"][f], s(r.0), s(r.1), 100.0 * r.2);
            }
        }
        // Someone hurt never stands like a post: over any second the chest or the trunk's bend moves.
        let posts = (0..l.len()).step_by(5).filter(|&i| s(l[i].t) > 1.0 && i + 30 < l.len()).filter(|&i| { let a = &l[i..i + 30]; let m = |f: &dyn Fn(&Look) -> f64| { let (lo, hi) = a.iter().fold((1e9f64, -1e9f64), |r, x| (r.0.min(f(x)), r.1.max(f(x)))); hi - lo };
            a[0].hips > 0.45 && m(&|x| x.neck.x).hypot(m(&|x| x.neck.z)).hypot(m(&|x| x.neck.y)) < 0.02 && m(&|x| x.trunk.x) < 4.0 }).count();
        if posts > 0 { println!("FAKE     stands like a post for {:.1} s", posts as f64 / 6.0); }
        let rise = l.windows(7).filter(|a| a[0].hips > 0.6).map(|a| ((a[0].chest.y.acos() - a[6].chest.y.acos()) * 57.3 / (a[6].t - a[0].t), a[0].t)).fold((0.0, 0.0), |r: (f64, f64), x| if x.0 > r.0 { x } else { r });
        if rise.0 > 150.0 { println!("FAKE     the trunk comes up at {:.0} deg a second at {:.2} s", rise.0, s(rise.1)); }
        steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("steps    {}", steps.iter().take(9).map(|x| x.1.clone()).collect::<Vec<_>>().join(" | "));
        if let Some(d) = down {
            let drop = l[..d].iter().rposition(|x| x.hips > 0.70).map_or(0.0, |i| l[d].t - l[i].t);
            let bent = l[d.saturating_sub(12)..d].iter().map(|x| x.knee[0].max(x.knee[1])).fold(0.0, f64::max);
            // A body that tips over is a plank if on the way neither knee folds nor a foot goes after it.
            let tip = |x: &Look| { let m = (x.feet[0] + x.feet[1]) * 0.5; let r = x.com - m; r.x.hypot(r.z).atan2(r.y.max(0.05)) * 57.3 };
            if let Some(a) = l[..d].iter().rposition(|x| tip(x) < 14.0) {
                if let Some(b) = l[a..=d].iter().position(|x| tip(x) > 32.0).map(|b| a + b) {
                    let feet = (0..2).map(|f| l[a..=b].iter().map(|x| { let r = x.feet[f] - l[a].feet[f]; r.x.hypot(r.z) }).fold(0.0, f64::max)).fold(0.0, f64::max);
                    let knee = l[b].knee[0].max(l[b].knee[1]);
                    println!("{} at {:.2} s, {:.2} s from 14 to 32 deg, knees {:.0} and {:.0}, a foot moves {:.0} cm", if knee < 60.0 && feet < 0.12 { "FAKE     tips like a plank" } else { "tips    " }, s(l[a].t), l[b].t - l[a].t, l[b].knee[0], l[b].knee[1], 100.0 * feet);
                }
            }
            let after = &l[d..];
            let lean = after[0].chest;
            println!("falls    hips under 30 cm at {:.2} s, {:.2} s from 70 cm, knee bent up to {:.0}, trunk leans {:.0} deg on landing", s(l[d].t), drop, bent, lean.y.acos() * 57.3);
            for f in 0..2 {
                let mut runs: Vec<(f64, f64, f64)> = vec![];
                for x in after.iter().filter(|x| s(x.t) > s(l[d].t) + 0.30 && x.shoe[f] > 0.27) {
                    match runs.last_mut() { Some(r) if x.t < r.1 + 0.1 => { r.1 = x.t; r.2 = r.2.max(x.shoe[f]); } _ => runs.push((x.t, x.t, x.shoe[f])) }
                }
                for r in runs { println!("FAKE     {} shoe in the air at {:.2} to {:.2} s, {:.0} cm up", ["left", "right"][f], s(r.0), s(r.1), 100.0 * r.2); }
            }
        } else { println!("falls    stays up"); }
        let on: Vec<f64> = l.iter().filter(|x| x.palm[1 - side] < 0.13).map(|x| s(x.t)).collect();
        let share = |a: f64, b: f64| { let n = l.iter().filter(|x| s(x.t) >= a && s(x.t) < b).count().max(1); on.iter().filter(|&&t| t >= a && t < b).count() as f64 / n as f64 };
        println!("hand     on the wound from {} s, share 0-2 s {:.2}, 2-4 s {:.2}, 4-8 s {:.2}", on.first().map_or("never".into(), |t| format!("{t:.2}")), share(0.0, 2.0), share(2.0, 4.0), share(4.0, 8.0));
        let mut off: Vec<(f64, f64, f64)> = vec![];
        for x in l.iter().filter(|x| x.arm[side] > 45.0) { match off.last_mut() { Some(r) if x.t < r.1 + 0.1 => { r.1 = x.t; r.2 = r.2.max(x.arm[side]); } _ => off.push((x.t, x.t, x.arm[side])) } }
        println!("shot arm off the ribs {}", off.iter().filter(|r| r.1 - r.0 > 0.12).map(|r| format!("{:.2}-{:.2} s up to {:.0} deg", s(r.0), s(r.1), r.2)).collect::<Vec<_>>().join(" | "));
        // An elbow that stays up above its own shoulder, with the chest upright, holds itself up on nothing.
        for i in 0..2 {
            let mut up: Vec<(f64, f64)> = vec![];
            for x in l.iter().filter(|x| s(x.t) > 1.2 && x.elbow[i] > 0.06 && x.chest.y > 0.4) { match up.last_mut() { Some(r) if x.t < r.1 + 0.1 => r.1 = x.t, _ => up.push((x.t, x.t)) } }
            for r in up.iter().filter(|r| r.1 - r.0 > 0.5) { println!("FAKE     {} elbow above its shoulder at {:.2} to {:.2} s", ["left", "right"][i], s(r.0), s(r.1)); }
        }
        // Upside down heads and heads that are lower than the floor's first contact.
        let mut head: Vec<(f64, f64)> = vec![];
        for x in l.iter().filter(|x| x.head < -0.35) { match head.last_mut() { Some(r) if x.t < r.1 + 0.1 => r.1 = x.t, _ => head.push((x.t, x.t)) } }
        println!("head     upside down {} | lowest speed after down {}", head.iter().filter(|r| r.1 - r.0 > 0.1).map(|r| format!("{:.2}-{:.2} s", s(r.0), s(r.1))).collect::<Vec<_>>().join(" "), down.map_or(String::new(), |d| { let n = l[d..].iter().position(|x| x.head_y < 0.22); n.map_or("never on the floor".into(), |n| format!("on the floor at {:.2}", s(l[d + n].t))) }));
        // How still they are: how far the middle of the body and the bend of the trunk go up and down over each second.
        let mut still = vec![];
        for k in 0..8 { let a: Vec<&&Look> = l.iter().filter(|x| s(x.t) >= k as f64 && s(x.t) < k as f64 + 1.0).collect(); if a.len() < 20 { break; }
            let m = |f: &dyn Fn(&Look) -> f64| { let (lo, hi) = a.iter().fold((1e9f64, -1e9f64), |r, x| (r.0.min(f(x)), r.1.max(f(x)))); hi - lo };
            still.push(format!("{:.0}cm/{:.0}", 100.0 * m(&|x| x.com.x).max(m(&|x| x.com.z)).max(m(&|x| x.com.y)), m(&|x| x.trunk.x))); }
        println!("stirs    each second, weight and trunk bend: {}", still.join(" "));
    }
}
