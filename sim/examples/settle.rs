//! settle AREA.json SECONDS id...: lets the loose things of an area come to rest and prints where the named ones end up, as JSON, for a layout to start them from.
use sim::scene;
use sim::world::*;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let mut w = World::new(serde_json::from_slice(&std::fs::read(format!("{root}spec/materials.json")).unwrap()).unwrap());
    let room: scene::Room = serde_json::from_slice(&std::fs::read(&a[0]).unwrap()).unwrap();
    let placed = scene::load(&mut w, &room);
    for _ in 0..(a[1].parse::<f64>().unwrap() / w.rates.h) as u64 { w.step(); }
    let rows: Vec<String> = room.props.iter().zip(&placed.props).filter(|(p, _)| a[2..].contains(&p.id)).map(|(p, &b)| {
        let x = w.origin(b);
        let q = w.kin[b as usize].q;
        format!("\"{}\": [[{:.5}, {:.5}, {:.5}], [{:.6}, {:.6}, {:.6}, {:.6}]]", p.id, x.x, x.y, x.z, q.x, q.y, q.z, q.w)
    }).collect();
    println!("{{{}}}", rows.join(", "));
}
