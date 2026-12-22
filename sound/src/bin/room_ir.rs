//! room_ir room.json|- out.wav src=x,y,z ear=x,y,z [fwd=x,y,z] [axis=x,y,z] [speed=1] [len=3] [rate=48000]
//!
//! What a listener hears of one sample of 1 Pa at 1 m, in pascal: the room's impulse response at two ears.

use sound::engine::Engine;
use sound::space::Bore;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = |k: &str| args.iter().find_map(|a| a.strip_prefix(k).and_then(|a| a.strip_prefix('=')));
    let three = |k: &str| word(k).map(|t| <[f32; 3]>::try_from(t.split(',').map(|x| x.parse().expect("number")).collect::<Vec<f32>>()).expect("three numbers"));
    let num = |k: &str, or: f32| word(k).map_or(or, |t| t.parse().expect("number"));
    let rate = num("rate", 48_000.0);
    let mut e = Engine::new(1, rate);
    if args[0] != "-" {
        e.set_room(&std::fs::read_to_string(&args[0]).expect("room file")).expect("room");
    }
    e.raw = true;
    e.tone_on = false;
    e.set_people(num("people", 2.0));
    e.set_listener(three("ear").unwrap_or([2.0, 1.6, 1.0]), three("fwd").unwrap_or([-1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]);
    e.snap_time_scale(num("speed", 1.0));
    let (mut l, mut r) = (vec![0.0f32; 128 * 75], vec![0.0f32; 128 * 75]);
    e.render(&mut l, &mut r);
    let i = e.emitter(three("src").unwrap_or([-3.0, 1.5, -1.0]), three("axis").map(|dir| Bore { dir, gun: 0 }));
    e.emitters[i].inp[0] = 1.0;
    let n = (num("len", 3.0) * rate) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    e.render(&mut l, &mut r);
    let mut o = Vec::with_capacity(8 * n);
    l.iter().zip(&r).for_each(|(a, b)| [a, b].iter().for_each(|x| o.extend(x.to_le_bytes())));
    std::fs::write(&args[1], o).expect("write");
}
