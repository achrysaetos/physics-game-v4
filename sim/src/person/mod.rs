use crate::world::World;

#[derive(Clone)]
pub struct Person;
impl Person { pub fn update(&mut self, _w: &mut World) {} }
pub fn self_collides(_a: u8, _b: u8) -> bool { false }
