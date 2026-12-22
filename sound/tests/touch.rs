use sound::engine::{Engine, EVENT};

const SR: f32 = 48_000.0;
const ROOM: &str = include_str!("../../spec/room.json");
/// Contacts of the bench (1) and the box of screws (2) as a man falls on both, from `web/takes`: kind, time, bodies,
/// materials, place and the four numbers of the event. `docs/CONTRACTS.md` says what they mean.
const FALL: &str = include_str!("data/bench_fall.txt");

type Ev = [f32; EVENT];

fn shop() -> Engine {
    let mut e = Engine::new(1, SR);
    e.set_room(ROOM).unwrap();
    e.set_listener([2.84, 1.38, -0.32], [0.9, -0.2, 0.5], [0.0, 1.0, 0.0]);
    e.tone_on = false;
    for id in 0..e.room.props.len() {
        e.known.insert(id as i32 + 1, e.room.props[id]);
    }
    e
}

/// Loudest 50 ms, dB of full scale.
fn loudest(events: &[Ev], seconds: f32) -> f32 {
    let mut e = shop();
    for ev in events {
        e.schedule(ev[1] as f64, *ev);
    }
    let mut out = Vec::new();
    let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
    while out.len() < (seconds * SR) as usize {
        e.render(&mut l, &mut r);
        out.extend(l.iter().zip(&r).map(|(a, b)| 0.5 * (a * a + b * b)));
    }
    let n = (0.05 * SR) as usize;
    10.0 * out.chunks(n).map(|c| c.iter().sum::<f32>() / n as f32).fold(1e-12, f32::max).log10()
}

#[test]
fn nothing_a_falling_man_shoves_comes_near_a_shot() {
    let e = shop();
    let steel = e.mats.id("steel") as f32;
    let shot = loudest(&[[4.0, 0.0, 7.0, 0.0, steel, steel, 2.9, 1.3, 0.2, 1.0, 0.0, 0.0, 0.0, 36e6, 0.4e-3, 365.0]], 0.3);
    let all: Vec<(String, Ev)> = FALL
        .lines()
        .map(|l| {
            let w: Vec<&str> = l.split(' ').collect();
            let x = |i: usize| w[i].parse::<f32>().unwrap();
            let ev = [x(0), x(1), x(2), x(3), e.mats.id(w[4]) as f32, e.mats.id(w[5]) as f32, x(6), x(7), x(8), 0.0, 1.0, 0.0, x(9), x(10), x(11), x(12)];
            (format!("{} {} {}", w[0], w[4], w[5]), ev)
        })
        .collect();
    let mut kinds: Vec<&str> = all.iter().map(|x| x.0.as_str()).collect();
    kinds.sort();
    kinds.dedup();
    // A body that several things touch at once has one gain, so what is quiet alone can still be loud in company.
    kinds.push("");
    for kind in kinds {
        let events: Vec<Ev> = all.iter().filter(|x| x.0.starts_with(kind)).map(|x| x.1).collect();
        let level = loudest(&events, 1.0);
        assert!(level < shot - 10.0, "{} contacts '{kind}': {level:.1} dB, the shot {shot:.1} dB", events.len());
        println!("{:4} of '{kind}': {level:.1}, shot {shot:.1}", events.len());
    }
}
