//! `spec/shotgun.json` as typed data.

use crate::json::Json;
use crate::spec::{section, Ballistics, Cartridge, Extractor, FrameSpec, Sear, Trigger};
use glam::DVec3;

section!(Forend { mass, travel, friction, slack } vec { com });
section!(Carrier { mass, z_front, z_rear, belly, friction } vec { com });
section!(Bolt { mass, z_rear, top, belly, half_width, home, friction, friction_mu, undercut } vec { com });
section!(Lock { mass, z, drop, bite, gap, free, start, end, stop, slack, mu });
section!(Barrel { length, twist });
section!(Chamber { mouth_z, r_mouth, funnel_z, r_funnel, z_end, r_front, ledge_z, roof, stick, stick_length, grip });
section!(Tube { y, r, mouth_z, z_end, capacity, spring0, rate, spring_mass, follower_mass, follower_length, follower_z, solid, friction });
section!(Latch { mass, z, x_free, half_width, thick, bevel, open, max, spring0, rate, shut_at, open_at } vec { pivot });
section!(Lifter { mass, inertia, trough, under, front, rear, max, torque0, rate, friction } vec { pivot, com });
section!(Dog { mass, inertia, length, lean, tip_r, max, torque0, rate, friction, mu } vec { pivot });
section!(Rail { x, foot, top, tail, end, low, high });
section!(Hammer { mass, com_r, inertia, face_offset, length, strike_r, cock, max, hook_r, hook_depth, friction, torque0, rate } vec { pivot });
section!(Disconnector { mass, gap, overlap, off, max, spring });
section!(ActionLock { mass, z, x, lift, over, play, spring, mu, free, down } vec { pivot, thumb });
section!(Safety { mass, travel, free, detent, play } vec { at });
section!(FiringPin { mass, length, travel, rest, blocked, spring0, rate });
section!(Ejector { r, mass, travel, spring0, rate, friction } vec { tip });
section!(Port { z_rear, z_front, y_low, y_high, x_in, x_out, x_left });
section!(Loading { z_rear, post, half_width, floor, rub });

#[derive(Clone, Debug)]
pub struct ShotgunSpec {
    pub forend: Forend,
    pub carrier: Carrier,
    pub bolt: Bolt,
    pub lock: Lock,
    pub barrel: Barrel,
    pub chamber: Chamber,
    pub tube: Tube,
    pub latch: Latch,
    pub stop: Latch,
    pub lifter: Lifter,
    pub dog: Dog,
    pub rail: Rail,
    pub hammer: Hammer,
    pub sear: Sear,
    pub trigger: Trigger,
    pub disconnector: Disconnector,
    pub action_lock: ActionLock,
    pub safety: Safety,
    pub firing_pin: FiringPin,
    pub extractor: Extractor,
    pub ejector: Ejector,
    pub port: Port,
    pub loading: Loading,
    pub cartridge: Cartridge,
    pub ballistics: Ballistics,
    pub frame: FrameSpec,
}

pub const SHOTGUN_JSON: &str = include_str!("../../../../../spec/shotgun.json");

impl ShotgunSpec {
    pub fn new() -> ShotgunSpec {
        let j = &Json::parse(SHOTGUN_JSON);
        ShotgunSpec {
            forend: Forend::read(j, "forend"),
            carrier: Carrier::read(j, "carrier"),
            bolt: Bolt::read(j, "bolt"),
            lock: Lock::read(j, "lock"),
            barrel: Barrel::read(j, "barrel"),
            chamber: Chamber::read(j, "chamber"),
            tube: Tube::read(j, "tube"),
            latch: Latch::read(j, "latch"),
            stop: Latch::read(j, "stop"),
            lifter: Lifter::read(j, "lifter"),
            dog: Dog::read(j, "dog"),
            rail: Rail::read(j, "rail"),
            hammer: Hammer::read(j, "hammer"),
            sear: Sear::read(j, "sear"),
            trigger: Trigger::read(j, "trigger"),
            disconnector: Disconnector::read(j, "disconnector"),
            action_lock: ActionLock::read(j, "action_lock"),
            safety: Safety::read(j, "safety"),
            firing_pin: FiringPin::read(j, "firing_pin"),
            extractor: Extractor::read(j, "extractor"),
            ejector: Ejector::read(j, "ejector"),
            port: Port::read(j, "port"),
            loading: Loading::read(j, "loading"),
            cartridge: Cartridge::read(j, "cartridge"),
            ballistics: Ballistics::read(j, "ballistics"),
            frame: FrameSpec::read(j, "frame"),
        }
    }
}

impl Default for ShotgunSpec {
    fn default() -> Self {
        ShotgunSpec::new()
    }
}
