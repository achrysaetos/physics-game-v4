//! `spec/carbine.json` as typed data.

use crate::json::Json;
use crate::spec::{section, Ballistics, Cartridge, Extractor, FrameSpec, MagCatch, MagazineSpec, Trigger};
use glam::DVec3;

section!(Carrier { mass, z_front, z_hammer, belly, friction, friction_mu } vec { com });
section!(Bolt { mass, inertia, lug_r, lip, recess_r, belly, lug_gap, turn, bite, home, free, mu } vec { com });
section!(Cam { r, start, end, stop, slack });
section!(Buffer { mass, weights, rub, slack, travel, length, z_front });
section!(Spring { force0, rate, mass, damping, z_seat, z_front });
section!(Gas { port_z, port_area, flow, volume, area, vent, vent_area, spread, gamma, specific, temperature, loss, y });
section!(Piston { mass, travel, gap, spring0, rate, z_front, z_rear, z_spring });
section!(Barrel { length, twist });
section!(Chamber { ramp_z0, ramp_y0, face_z, r_mouth, shoulder_z0, r_shoulder, shoulder_z1, r_neck, z_end, cavity_r, ext_z, seat, grip });
section!(Hammer { mass, com_r, inertia, face_offset, length, strike_r, cock, max, hook_r, hook_depth, friction, torque0, rate } vec { pivot });
section!(Sear { mu, clear });
section!(Disconnector { mass, inertia, hook_r, gap, bevel, bevel_turn, spring0, spring_rate, catch });
section!(Safety { mass, inertia, thumb_r, fire, free, detent, play } vec { pivot });
section!(FiringPin { mass, length, travel, rest, drag });
section!(Ejector { mass, x, y, proud, travel, spring0, rate });
section!(BoltCatch { mass, z, low, lift, spring, x, mu, reach } vec { pivot, thumb });
section!(Handle { mass, travel, gap, friction, y, z_grab, z_latch, latch_x, latch_inertia, latch_arm, latch_free, latch_max, latch_spring0, latch_rate });
section!(Cover { mass, inertia, height, open, torque0, rate, detent, detent_turn, nudge, nudge_z0, nudge_z1 } vec { pivot });
section!(Port { z_rear, z_front, y_low, y_high, x_in, x_out, deflector_x, deflector_z });
section!(Curve { straight, bend_r });

#[derive(Clone, Debug)]
pub struct CarbineSpec {
    pub carrier: Carrier,
    pub bolt: Bolt,
    pub cam: Cam,
    pub buffer: Buffer,
    pub buffer_spring: Spring,
    pub gas: Gas,
    pub piston: Piston,
    pub barrel: Barrel,
    pub chamber: Chamber,
    pub hammer: Hammer,
    pub trigger: Trigger,
    pub sear: Sear,
    pub disconnector: Disconnector,
    pub safety: Safety,
    pub firing_pin: FiringPin,
    pub extractor: Extractor,
    pub ejector: Ejector,
    pub bolt_catch: BoltCatch,
    pub mag_catch: MagCatch,
    pub handle: Handle,
    pub cover: Cover,
    pub port: Port,
    pub magazine: MagazineSpec,
    pub curve: Curve,
    pub cartridge: Cartridge,
    pub ballistics: Ballistics,
    pub frame: FrameSpec,
}

pub const CARBINE_JSON: &str = include_str!("../../../../../spec/carbine.json");

impl CarbineSpec {
    pub fn new() -> CarbineSpec {
        let j = &Json::parse(CARBINE_JSON);
        CarbineSpec {
            carrier: Carrier::read(j, "carrier"),
            bolt: Bolt::read(j, "bolt"),
            cam: Cam::read(j, "cam"),
            buffer: Buffer::read(j, "buffer"),
            buffer_spring: Spring::read(j, "buffer_spring"),
            gas: Gas::read(j, "gas"),
            piston: Piston::read(j, "piston"),
            barrel: Barrel::read(j, "barrel"),
            chamber: Chamber::read(j, "chamber"),
            hammer: Hammer::read(j, "hammer"),
            trigger: Trigger::read(j, "trigger"),
            sear: Sear::read(j, "sear"),
            disconnector: Disconnector::read(j, "disconnector"),
            safety: Safety::read(j, "safety"),
            firing_pin: FiringPin::read(j, "firing_pin"),
            extractor: Extractor::read(j, "extractor"),
            ejector: Ejector::read(j, "ejector"),
            bolt_catch: BoltCatch::read(j, "bolt_catch"),
            mag_catch: MagCatch::read(j, "mag_catch"),
            handle: Handle::read(j, "handle"),
            cover: Cover::read(j, "cover"),
            port: Port::read(j, "port"),
            magazine: MagazineSpec::read(j, "magazine"),
            curve: Curve::read(j, "magazine"),
            cartridge: Cartridge::read(j, "cartridge"),
            ballistics: Ballistics::read(j, "ballistics"),
            frame: FrameSpec::read(j, "frame"),
        }
    }
}

impl Default for CarbineSpec {
    fn default() -> Self {
        CarbineSpec::new()
    }
}
