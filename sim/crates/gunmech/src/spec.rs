//! `spec/pistol.json` as typed data. The Blender script reads the same file.

use crate::cart::turn;
use crate::json::Json;
use glam::{DQuat, DVec3};

/// A block of numbers in a gun's spec.
macro_rules! section {
    ($name:ident { $($f:ident),* $(,)? } $(vec { $($v:ident),* $(,)? })?) => {
        #[derive(Clone, Debug)]
        pub struct $name { $(pub $f: f64,)* $($(pub $v: DVec3,)*)? }
        impl $name {
            pub(crate) fn read(j: &Json, at: &str) -> Self {
                let _vec = |k: &str| {
                    let v = j.nums(&format!("{at}.{k}"));
                    DVec3::new(v[0], v[1], v[2])
                };
                $name {
                    $($f: j.num(&format!("{at}.{}", stringify!($f))),)*
                    $($($v: _vec(stringify!($v)),)*)?
                }
            }
        }
    };
}

pub(crate) use section;

section!(Slide { mass, z_rear, z_front, y_bottom, y_top, width, travel, rail_y, channel_y, friction, friction_mu } vec { com });
section!(Port { z_rear, z_front, y_low, x_top, wall_r });
section!(Breech { recess_r, face_top });
section!(Barrel { mass, inertia, length, twist, travel, lock_travel, drop_end, drop, tilt, cam_z, lug_height, lug_clearance, hood_clearance, friction } vec { com });
section!(Chamber { face_z, r_mouth, r_front, depth_z, ramp_z0, ramp_y0, ramp_z1, ramp_y1, throat_r });
section!(RecoilSpring { force0, rate, mass, damping, y, z_seat, z_front });
section!(Rod { mass, z0, z1 });
section!(Hammer { mass, com_r, inertia, face_offset, length, strike_r, cock, half, max, hook_r, hook_depth, half_depth, lug_r, lug_overlap, hold_travel, spur_r, friction } vec { pivot });
section!(Mainspring { strut_r, strut_phase, force0, rate } vec { seat });
section!(Sear { mass, inertia, nose_r, tab_r, spring0, spring_rate, max, mu } vec { pivot });
section!(Disconnector { mass, z, drop, cam_start, cam_end, spring });
section!(Trigger { mass, inertia, pad_r, pad_phase, bar_r, max, spring0, spring_rate, friction } vec { pivot });
section!(TriggerBar { mass, sear_gap, sear_overlap, hammer_gap, drop_max, spring, drop_mass } vec { com });
section!(FiringPin { mass, length, rest_gap, travel, spring0, rate, block_travel, block_gap });
section!(Extractor { mass, eff_mass, x_free, y, half_width, hook_z, hook_len, spring0, rate, max } vec { pivot });
section!(Ejector { r } vec { tip });
section!(SlideStop { mass, inertia, catch_z, catch_y, tab_z, tab_y, tab_x, thumb_z, lift, notch_z, notch_len, spring, mu } vec { pivot });
section!(Decocker { mass, inertia, thumb_r, max, spring0, spring_rate, lift } vec { pivot });
section!(MagCatch { mass, z, y, travel, overlap, spring0, rate });
section!(MagazineSpec { mass, capacity, round_tilt, top_y, head_z, front_gap, rear_gap, lip_front, front_wall_drop, half_width, taper, well_length, insert_over, friction, spring0, rate, spring_mass, follower_mass, follower_height, spring_travel, spring_seat, follower_empty_rise, stop_shelf, mouth_tolerance, angle_tolerance } vec { com, origin, axis });
section!(Cartridge { bullet_mass, case_mass, powder_mass, length, case_length, rim_r, rim_t, groove_r, groove_z, body_r, mouth_r, bullet_r, bullet_base, shoulder_z, shoulder_r, neck_z, nose_z, nose_r, com_live, com_case, it_live, ia_live, it_case, ia_case });
section!(Ballistics { area, chamber_volume, force, gamma, covolume, burn_time, burn_ref, burn_exp, progress, start_pressure, engrave_force, bore_friction, heat_loss, variation, ignition_delay, gas_exit_speed, gas_temperature, primer_force, primer_energy, primer_depth });
section!(FrameSpec { mass, grip_width } vec { com, inertia, web, grip_axis });

#[derive(Clone, Debug)]
pub struct Spec {
    pub slide: Slide,
    pub port: Port,
    pub breech: Breech,
    pub barrel: Barrel,
    pub chamber: Chamber,
    pub recoil_spring: RecoilSpring,
    pub guide_rod: Rod,
    pub hammer: Hammer,
    pub mainspring: Mainspring,
    pub sear: Sear,
    pub disconnector: Disconnector,
    pub trigger: Trigger,
    pub trigger_bar: TriggerBar,
    pub firing_pin: FiringPin,
    pub extractor: Extractor,
    pub ejector: Ejector,
    pub slide_stop: SlideStop,
    pub decocker: Decocker,
    pub mag_catch: MagCatch,
    pub magazine: MagazineSpec,
    pub cartridge: Cartridge,
    pub ballistics: Ballistics,
    pub frame: FrameSpec,
}

pub const PISTOL_JSON: &str = include_str!("../../../../spec/pistol.json");

impl Spec {
    pub fn pistol() -> Spec {
        Spec::parse(PISTOL_JSON)
    }

    pub fn parse(text: &str) -> Spec {
        let j = &Json::parse(text);
        Spec {
            slide: Slide::read(j, "slide"),
            port: Port::read(j, "port"),
            breech: Breech::read(j, "breech"),
            barrel: Barrel::read(j, "barrel"),
            chamber: Chamber::read(j, "chamber"),
            recoil_spring: RecoilSpring::read(j, "recoil_spring"),
            guide_rod: Rod::read(j, "guide_rod"),
            hammer: Hammer::read(j, "hammer"),
            mainspring: Mainspring::read(j, "mainspring"),
            sear: Sear::read(j, "sear"),
            disconnector: Disconnector::read(j, "disconnector"),
            trigger: Trigger::read(j, "trigger"),
            trigger_bar: TriggerBar::read(j, "trigger_bar"),
            firing_pin: FiringPin::read(j, "firing_pin"),
            extractor: Extractor::read(j, "extractor"),
            ejector: Ejector::read(j, "ejector"),
            slide_stop: SlideStop::read(j, "slide_stop"),
            decocker: Decocker::read(j, "decocker"),
            mag_catch: MagCatch::read(j, "mag_catch"),
            magazine: MagazineSpec::read(j, "magazine"),
            cartridge: Cartridge::read(j, "cartridge"),
            ballistics: Ballistics::read(j, "ballistics"),
            frame: FrameSpec::read(j, "frame"),
        }
    }
}

impl Trigger {
    /// Middle of the finger pad for a pull, and its lever arm.
    pub(crate) fn pad(&self, pull: f64) -> (DVec3, f64) {
        let d = turn(self.pad_phase - pull);
        (self.pivot + DVec3::new(0.0, -d.x, d.y) * self.pad_r, self.pad_r * d.x)
    }
}

impl MagazineSpec {
    /// Compression 0 to 1 of the spring with the follower `below` the place it has under one round.
    pub(crate) fn squeeze(&self, below: f64) -> f64 {
        (below + self.follower_empty_rise) / self.spring_travel
    }

    /// How far below its seat a magazine offered to the well stands, if it has found the mouth.
    pub(crate) fn at_mouth(&self, pos: DVec3, rot: DQuat) -> Option<f64> {
        let off = pos - self.origin;
        let deep = off.dot(self.axis);
        let aside = (off - self.axis * deep).length();
        let tilt = 2.0 * libm::acos(rot.w.abs().min(1.0));
        let near = deep < self.well_length && deep > self.well_length - 0.02;
        (near && aside <= self.mouth_tolerance && tilt <= self.angle_tolerance).then_some(deep)
    }
}
