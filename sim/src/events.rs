use crate::math::*;

pub const IMPACT: u32 = 1;
pub const SLIDE: u32 = 2;
pub const ROLL: u32 = 3;
pub const MUZZLE: u32 = 4;
pub const GUN_PART: u32 = 5;
pub const BULLET_HIT: u32 = 6;
pub const CRAZE: u32 = 8;
pub const SHATTER: u32 = 9;
pub const WOUND: u32 = 10;
pub const BREATH: u32 = 11;
pub const CLOTH: u32 = 12;
pub const CRACK: u32 = 13;

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub kind: u32,
    pub tick: u64,
    pub a: u32,
    pub b: u32,
    pub ma: u16,
    pub mb: u16,
    pub pos: V3,
    pub n: V3,
    pub p: [f64; 4],
}

impl Event {
    pub fn new(kind: u32, tick: u64, a: u32, b: u32, ma: u16, mb: u16, pos: V3, n: V3, p: [f64; 4]) -> Self {
        Event { kind, tick, a, b, ma, mb, pos, n, p }
    }

    pub fn pack(&self, since: u64, h: f64) -> [f32; 16] {
        [self.kind as f32, ((self.tick.saturating_sub(since)) as f64 * h) as f32, self.a as f32, self.b as f32, self.ma as f32, self.mb as f32,
            self.pos.x as f32, self.pos.y as f32, self.pos.z as f32, self.n.x as f32, self.n.y as f32, self.n.z as f32,
            self.p[0] as f32, self.p[1] as f32, self.p[2] as f32, self.p[3] as f32]
    }
}
