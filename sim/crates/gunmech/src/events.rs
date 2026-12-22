//! Every contact inside the gun that can be heard, with its material behaviour.

use glam::DVec3;

macro_rules! hits {
    ($($id:ident = $name:literal, $part:ident, $k:literal, $e:literal, $v:literal;)*) => {
        /// Contact id. The discriminant is the `id` in `spec/pistol.json` under `sounds`.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Hit { $($id),* }
        impl Hit {
            pub const ALL: &'static [Hit] = &[$(Hit::$id),*];
            pub fn name(self) -> &'static str { match self { $(Hit::$id => $name),* } }
            pub fn part(self) -> Part { match self { $(Hit::$id => Part::$part),* } }
            /// Stiffness N/m, restitution, slowest closing speed in m/s that makes a sound.
            #[inline(always)]
            pub(crate) fn law(self) -> (f64, f64, f64) { match self { $(Hit::$id => ($k, $e, $v)),* } }
        }
    };
}

hits! {
    SearBreak = "sear_break", Sear, 4.0e7, 0.2, 0.0;
    HammerPin = "hammer_firing_pin", FiringPin, 6.0e7, 0.55, 0.3;
    HammerSlide = "hammer_slide", Hammer, 6.0e7, 0.30, 0.15;
    HammerCock = "hammer_cock", Sear, 4.0e7, 0.1, 0.05;
    HammerHalf = "hammer_half_cock", Sear, 4.0e7, 0.1, 0.05;
    HammerStop = "hammer_rear_stop", Hammer, 4.0e7, 0.4, 0.2;
    PinPrimer = "firing_pin_primer", FiringPin, 2.0e6, 0.0, 0.3;
    PinReturn = "firing_pin_return", FiringPin, 3.0e7, 0.3, 0.3;
    Unlock = "slide_unlock", Slide, 1.5e9, 0.2, 0.5;
    BarrelStop = "barrel_stop", Barrel, 2.0e8, 0.05, 0.2;
    SlideRear = "slide_rear_stop", Slide, 9.0e7, 0.25, 0.05;
    Battery = "slide_battery", Slide, 2.0e8, 0.12, 0.08;
    Lugs = "locking_lugs", Barrel, 4.0e8, 0.2, 0.3;
    Hood = "barrel_under_slide", Barrel, 1.0e8, 0.2, 0.3;
    RimPickup = "breech_round", Slide, 8.0e6, 0.25, 0.3;
    RoundStripped = "round_stripped", Magazine, 1.0, 0.0, 0.0;
    FeedRamp = "round_feed_ramp", Barrel, 6.0e6, 0.25, 0.2;
    ChamberSeat = "round_chamber", Barrel, 6.0e6, 0.2, 0.3;
    ExtractorSnap = "extractor_snap", Extractor, 5.0e6, 0.3, 0.1;
    ExtractorRest = "extractor_rest", Extractor, 5.0e6, 0.3, 0.3;
    CaseEjector = "case_ejector", Ejector, 8.0e6, 0.45, 0.2;
    CasePort = "case_port", Slide, 5.0e6, 0.45, 0.2;
    SlideLock = "slide_slide_stop", SlideStop, 8.0e7, 0.2, 0.05;
    StopUp = "slide_stop_up", SlideStop, 2.0e7, 0.2, 0.1;
    StopDown = "slide_stop_down", SlideStop, 2.0e7, 0.2, 0.1;
    Follower = "follower_stop", Follower, 4.0e6, 0.2, 0.1;
    FollowerStop = "follower_slide_stop", Follower, 4.0e6, 0.2, 0.1;
    MagSeat = "magazine_seat", Magazine, 2.0e7, 0.2, 0.1;
    MagLatch = "magazine_latch", MagCatch, 2.0e7, 0.2, 0.05;
    MagRelease = "magazine_release", MagCatch, 2.0e7, 0.2, 0.1;
    TriggerReset = "trigger_reset", TriggerBar, 2.0e7, 0.15, 0.03;
    TriggerStop = "trigger_rear_stop", Trigger, 2.0e7, 0.2, 0.05;
    TriggerReturn = "trigger_front_stop", Trigger, 2.0e7, 0.2, 0.05;
    Disconnect = "disconnector", Disconnector, 2.0e7, 0.1, 0.1;
    Decocker = "decocker", Decocker, 2.0e7, 0.2, 0.05;
    RoundRattle = "rounds_rattle", Magazine, 4.0e6, 0.25, 0.35;
    SearTab = "trigger_bar_sear", TriggerBar, 3.0e7, 0.0, 0.1;
    BarHammer = "trigger_bar_hammer", TriggerBar, 3.0e7, 0.0, 0.1;
}

macro_rules! parts {
    ($($id:ident = $name:literal),* $(,)?) => {
        /// Index into `parts` of `spec/pistol.json` and of the `guns[i]` view after the frame.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Part { $($id),* }
        impl Part {
            pub const ALL: &'static [Part] = &[$(Part::$id),*];
            pub fn name(self) -> &'static str { match self { $(Part::$id => $name),* } }
        }
    };
}

parts! {
    Slide = "slide", Barrel = "barrel", RecoilSpring = "recoil_spring", GuideRod = "guide_rod",
    Hammer = "hammer", Strut = "strut", Sear = "sear", Disconnector = "disconnector",
    Trigger = "trigger", TriggerBar = "trigger_bar", FiringPin = "firing_pin", Extractor = "extractor",
    Ejector = "ejector", SlideStop = "slide_stop", Decocker = "decocker", MagCatch = "mag_catch",
    Magazine = "magazine", Follower = "follower", MagSpring = "mag_spring",
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub hit: Hit,
    /// Seconds after the start of the base step.
    pub dt: f64,
    pub energy: f64,
    pub speed: f64,
    /// Gun axes.
    pub pos: DVec3,
}

pub(crate) const H: f64 = 1.0 / 6000.0 / 8.0;
/// Contact springs are capped so that each contact stays well inside the stable
/// range of the 48 kHz integrator.
const CAP: f64 = 0.16 / (H * H);

const N: usize = Hit::ALL.len();

#[derive(Clone)]
pub(crate) struct Hits {
    touching: [bool; N],
    quiet: [u16; N],
    pub now: f64,
    pub list: Vec<Event>,
}

impl Hits {
    pub fn new() -> Self {
        Hits { touching: [false; N], quiet: [0; N], now: 0.0, list: Vec::new() }
    }

    pub fn tick(&mut self) {
        self.now += H;
        for q in &mut self.quiet {
            *q = q.saturating_sub(1);
        }
    }

    /// Normal force of one contact. `pen` is the overlap, `rate` how fast it grows.
    #[inline]
    pub fn press(&mut self, hit: Hit, pen: f64, rate: f64, meff: f64, pos: DVec3) -> f64 {
        let i = hit as usize;
        if pen <= 0.0 {
            if pen < -2.0e-5 {
                self.touching[i] = false;
            }
            return 0.0;
        }
        let (k, e, v_min) = hit.law();
        if !self.touching[i] {
            self.touching[i] = true;
            if rate > v_min {
                self.emit(hit, 0.5 * meff * rate * rate, rate, pos);
            }
        }
        spring(k, e, pen, rate, meff)
    }

    /// Like `press`, for contacts that many bodies share.
    #[inline]
    pub fn press_shared(&mut self, hit: Hit, pen: f64, rate: f64, meff: f64, pos: DVec3) -> f64 {
        if pen <= 0.0 {
            return 0.0;
        }
        let (k, e, v_min) = hit.law();
        if rate > v_min && pen < 1.5 * rate * H {
            self.emit(hit, 0.5 * meff * rate * rate, rate, pos);
        }
        spring(k, e, pen, rate, meff)
    }

    pub fn emit(&mut self, hit: Hit, energy: f64, speed: f64, pos: DVec3) {
        let q = &mut self.quiet[hit as usize];
        if *q == 0 {
            *q = 60;
            self.list.push(Event { hit, dt: self.now, energy, speed, pos });
        }
    }
}

#[inline]
fn spring(k: f64, e: f64, pen: f64, rate: f64, meff: f64) -> f64 {
    let k = k.min(CAP * meff);
    let x = 1.0 - e.sqrt();
    let zeta = x * (0.55 + 0.45 * x);
    (k * pen + 2.0 * zeta * (k * meff).sqrt() * rate).max(0.0)
}
