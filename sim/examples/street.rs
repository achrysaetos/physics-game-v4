//! street WHAT [AREAS]: checks of the simulation outdoors that print numbers. AREAS is a comma list, `street` when left out, `-` for the shop alone.
//! WHAT: `list`, ids of everything in the joined room.
use sim::scene::Room;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let areas = a.get(2).map_or("street", |x| x.as_str());
    let ids: Vec<&str> = if areas == "-" { vec![] } else { areas.split(',').collect() };
    match a[1].as_str() {
        "list" => {
            let r = Room::with(&ids);
            for s in &r.solids { println!("{}", s.id); }
            for s in &r.panes { println!("{}", s.id); }
            for s in &r.props { println!("{}", s.id); }
        }
        x => panic!("no check {x}"),
    }
}
