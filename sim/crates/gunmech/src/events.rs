//! Every contact inside the gun that can be heard, with its material behaviour.

use glam::DVec3;

/// How a contact answers: stiffness in N/m, twice its share of critical damping, and the slowest closing
/// speed in m/s that makes a sound.
struct Law {
    k: f64,
    damping: f64,
    v_min: f64,
}

impl Law {
    /// `e` is the restitution.
    const fn new(k: f64, e: f64, v_min: f64) -> Law {
        let x = 1.0 - root(e);
        Law { k, damping: 2.0 * (x * (0.55 + 0.45 * x)), v_min }
    }
}

/// Square root of a number between 0 and 1, by Newton's rule.
const fn root(x: f64) -> f64 {
    let (mut r, mut i) = (1.0, 0);
    while i < 60 && x > 0.0 {
        r = 0.5 * (r + x / r);
        i += 1;
    }
    if x > 0.0 { r } else { 0.0 }
}

/// Id = name, part, stiffness, restitution, slowest closing speed that makes a sound.
macro_rules! hits {
    ($($id:ident = $name:literal, $part:ident, $k:literal, $e:literal, $v:literal;)*) => {
        /// Contact id. The discriminant is the `id` under `sounds` in every gun's spec.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Hit { $($id),* }
        impl Hit {
            pub const ALL: &'static [Hit] = &[$(Hit::$id),*];
            pub fn name(self) -> &'static str { match self { $(Hit::$id => $name),* } }
            pub fn part(self) -> Part { match self { $(Hit::$id => Part::$part),* } }
        }
        static LAWS: [Law; N] = [$(Law::new($k, $e, $v)),*];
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
    CarrierHome = "carrier_battery", Carrier, 2.5e8, 0.18, 0.1;
    CamPin = "bolt_cam", Bolt, 6.0e7, 0.15, 0.25;
    CarrierBolt = "carrier_bolt", Carrier, 1.5e8, 0.2, 0.2;
    BoltLugs = "bolt_lugs", Bolt, 8.0e8, 0.2, 0.2;
    BoltHome = "bolt_home", Bolt, 2.0e8, 0.15, 0.2;
    BoltTurn = "bolt_turn", Bolt, 4.0e7, 0.1, 0.4;
    BoltGuide = "bolt_guide", Bolt, 4.0e7, 0.1, 0.5;
    PistonCarrier = "piston_carrier", Piston, 1.2e8, 0.35, 0.2;
    PistonRear = "piston_rear_stop", Piston, 8.0e7, 0.2, 0.2;
    PistonHome = "piston_front_stop", Piston, 8.0e7, 0.2, 0.15;
    GasVent = "gas_vent", Piston, 1.0, 0.0, 0.0;
    BufferCarrier = "buffer_carrier", Buffer, 1.0e8, 0.3, 0.15;
    BufferRear = "buffer_rear_stop", Buffer, 1.6e6, 0.25, 0.05;
    BufferWeight = "buffer_weights", Buffer, 8.0e6, 0.15, 0.3;
    HammerDisc = "hammer_disconnector", Disconnector, 3.0e7, 0.1, 0.1;
    DiscRest = "disconnector_rest", Disconnector, 2.0e7, 0.1, 0.2;
    Safety = "safety_stop", Safety, 2.0e7, 0.1, 0.03;
    BoltCatch = "bolt_on_catch", BoltCatch, 8.0e7, 0.2, 0.05;
    CatchUp = "bolt_catch_up", BoltCatch, 2.0e7, 0.2, 0.15;
    CatchDown = "bolt_catch_down", BoltCatch, 2.0e7, 0.2, 0.1;
    FollowerCatch = "follower_bolt_catch", Follower, 4.0e6, 0.2, 0.1;
    HandleFront = "handle_front_stop", Handle, 4.0e7, 0.2, 0.05;
    HandleRear = "handle_rear_stop", Handle, 4.0e7, 0.2, 0.05;
    HandleCarrier = "handle_carrier", Handle, 3.0e7, 0.2, 0.1;
    HandleLatch = "handle_latch", HandleLatch, 2.0e7, 0.15, 0.05;
    CoverLatch = "cover_latch", Cover, 1.0e7, 0.1, 0.0;
    CoverOpen = "cover_open", Cover, 5.0e6, 0.3, 0.05;
    EjectorStop = "ejector_stop", Ejector, 1.0e7, 0.2, 0.4;
    ForendRear = "forend_rear_stop", Forend, 6.0e7, 0.12, 0.05;
    ForendFront = "forend_front_stop", Forend, 6.0e7, 0.12, 0.05;
    ForendCarrier = "forend_carrier", Forend, 6.0e7, 0.15, 0.15;
    LockCam = "lock_cam", LockBlock, 6.0e7, 0.1, 0.15;
    LockSeat = "lock_seat", LockBlock, 8.0e7, 0.1, 0.1;
    ActionLock = "action_lock", ActionLock, 3.0e7, 0.15, 0.1;
    ActionFree = "action_unlock", ActionLock, 3.0e7, 0.1, 0.1;
    ShellLatch = "shell_latch", ShellLatch, 3.0e6, 0.15, 0.1;
    LatchSnap = "shell_latch_snap", ShellLatch, 1.0e7, 0.2, 0.1;
    ShellTube = "shell_tube", Magazine, 6.0e5, 0.06, 0.25;
    ShellLifter = "shell_lifter", Lifter, 8.0e5, 0.04, 0.2;
    ShellChamber = "shell_chamber", Barrel, 8.0e5, 0.06, 0.25;
    LifterUp = "lifter_up", Lifter, 2.0e7, 0.15, 0.1;
    LifterDown = "lifter_down", Lifter, 2.0e7, 0.2, 0.1;
    LifterDog = "lifter_dog", LifterDog, 1.0e7, 0.15, 0.15;
}

macro_rules! parts {
    ($($id:ident = $name:literal),* $(,)?) => {
        /// Every part any gun has. A gun lists its own in `PARTS`, in the order of `parts` in its spec.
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
    Carrier = "carrier", Bolt = "bolt", Buffer = "buffer", BufferSpring = "buffer_spring",
    Piston = "piston", PistonSpring = "piston_spring", Safety = "safety", BoltCatch = "bolt_catch",
    Handle = "handle", HandleLatch = "handle_latch", Cover = "cover",
    Forend = "forend", LockBlock = "lock_block", Lifter = "lifter", LifterDog = "lifter_dog",
    ShellLatch = "shell_latch", ShellStop = "shell_stop", ActionLock = "action_lock",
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

/// Which contact it is, the same number from step to step.
pub(crate) type Key = u32;

/// A contact of the last step or this one, and the depth it has truly been driven to.
#[derive(Clone, Copy)]
struct Seen {
    key: Key,
    step: u32,
    depth: f32,
    /// The face a point went in by, where a block has several.
    face: u8,
}

const PLACES: usize = 256;
const REACH: usize = 10;
/// Shapes that overlap without having been driven together part at this speed, m/s.
const EASE: f64 = 0.3;
/// Up to this overlap. More would store enough to throw a part that is wedged between two others.
const EASED: f64 = 6.0e-4;

#[derive(Clone)]
pub(crate) struct Hits {
    touching: [bool; N],
    /// The step from which each may be heard again.
    quiet: [u32; N],
    seen: [Seen; PLACES],
    step: u32,
    pub now: f64,
    pub list: Vec<Event>,
}

impl Hits {
    pub fn new() -> Self {
        Hits { touching: [false; N], quiet: [0; N], seen: [Seen { key: 0, step: 0, depth: 0.0, face: 0 }; PLACES], step: 2, now: 0.0, list: Vec::new() }
    }

    pub fn tick(&mut self) {
        self.now += H;
        self.step += 1;
    }

    #[inline]
    fn driven(&mut self, key: Key, pen: f64, rate: f64, across: f64) -> f64 {
        let (at, was) = self.find(key);
        let depth = deepen(was.map_or(0.0, |s| s.depth as f64), pen, rate, across);
        self.seen[at] = Seen { key, step: self.step, depth: depth as f32, ..self.seen[at] };
        depth
    }

    /// What is known of a contact that was kept elsewhere until now.
    pub fn know(&mut self, key: Key, depth: f32) {
        if depth > 0.0 {
            self.seen[self.find(key).0] = Seen { key, step: self.step, depth, face: 0 };
        }
    }

    /// A contact that keeps its own memory: `was` is how deep it had been driven before. Returns how deep it is now.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn strike(&mut self, hit: Hit, was: f64, pen: f64, rate: f64, across: f64, meff: f64, pos: impl Fn() -> DVec3) -> f64 {
        if rate > LAWS[hit as usize].v_min && pen < 1.5 * rate * H {
            self.emit(hit, 0.5 * meff * rate * rate, rate, pos());
        }
        deepen(was, pen, rate, across)
    }

    /// Where a contact is kept, and what is known of it if it is still going on.
    #[inline]
    fn find(&self, key: Key) -> (usize, Option<Seen>) {
        let first = (key.wrapping_mul(0x9E37_79B1) >> 24) as usize;
        let mut free = None;
        for i in first..first + REACH {
            let i = i % PLACES;
            let s = &self.seen[i];
            if self.step - s.step > 1 {
                free = free.or(Some(i));
            } else if s.key == key {
                return (i, Some(*s));
            }
        }
        (free.unwrap_or(first), None)
    }

    /// The face a contact began at, or `now` if it begins.
    pub fn face(&mut self, key: Key, now: u8) -> u8 {
        let (at, was) = self.find(key);
        if let Some(s) = was {
            return s.face;
        }
        self.seen[at] = Seen { key, step: self.step, depth: 0.0, face: now };
        now
    }

    /// Normal force of one contact. `pen` is the overlap, `rate` how fast it grows.
    #[inline]
    pub fn press(&mut self, hit: Hit, pen: f64, rate: f64, meff: f64, pos: DVec3) -> f64 {
        self.press_as(0xFFFF_0000 | hit as Key, hit, pen, rate, meff, pos)
    }

    #[inline(always)]
    pub fn press_as(&mut self, key: Key, hit: Hit, pen: f64, rate: f64, meff: f64, pos: DVec3) -> f64 {
        if pen > 0.0 { self.pressed(key, hit, pen, rate, meff, pos) } else { self.apart(hit, pen) }
    }

    /// The two do not touch, so there is no force between them.
    #[inline(always)]
    pub fn apart(&mut self, hit: Hit, pen: f64) -> f64 {
        if pen < -2.0e-5 {
            self.touching[hit as usize] = false;
        }
        0.0
    }

    #[inline(never)]
    fn pressed(&mut self, key: Key, hit: Hit, pen: f64, rate: f64, meff: f64, pos: DVec3) -> f64 {
        let i = hit as usize;
        let law = &LAWS[i];
        if !self.touching[i] {
            self.touching[i] = true;
            if rate > law.v_min {
                self.emit(hit, 0.5 * meff * rate * rate, rate, pos);
            }
        }
        let pen = self.driven(key, pen, rate, 0.0);
        spring(law, pen, rate, meff)
    }

    /// Like `press`, for contacts that many bodies share.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn press_shared(&mut self, key: Key, hit: Hit, pen: f64, rate: f64, across: f64, meff: f64, pos: DVec3) -> f64 {
        if pen <= 0.0 {
            return 0.0;
        }
        let law = &LAWS[hit as usize];
        if rate > law.v_min && pen < 1.5 * rate * H {
            self.emit(hit, 0.5 * meff * rate * rate, rate, pos);
        }
        let pen = self.driven(key, pen, rate, across);
        spring(law, pen, rate, meff)
    }

    #[cold]
    pub fn emit(&mut self, hit: Hit, energy: f64, speed: f64, pos: DVec3) {
        let q = &mut self.quiet[hit as usize];
        if self.step >= *q {
            *q = self.step + 60;
            self.list.push(Event { hit, dt: self.now, energy, speed, pos });
        }
    }
}

impl Hit {
    /// Spring and damper of a contact between bodies of this reduced mass.
    pub(crate) fn springs(self, meff: f64) -> (f64, f64) {
        LAWS[self as usize].springs(meff)
    }
}

impl Law {
    #[inline(always)]
    fn springs(&self, meff: f64) -> (f64, f64) {
        let k = self.k.min(CAP * meff);
        (k, self.damping * (k * meff).sqrt())
    }
}

/// How much of the overlap `pen` counts. A contact spring gives back what it took in only if it was
/// loaded by motion, so the depth may grow no faster than the bodies close, `rate`. `across` is how
/// fast they slide past each other, `was` how deep they stood before. What appears at once, when one shape stands in another as the
/// walls that count change, is eased apart.
#[inline(always)]
fn deepen(was: f64, pen: f64, rate: f64, across: f64) -> f64 {
    let ease = if was < EASED { EASE + 0.35 * across.abs() } else { 0.0 };
    pen.min((was + 1.05 * rate * H).max(0.0) + ease * H)
}

#[inline(always)]
fn spring(law: &Law, pen: f64, rate: f64, meff: f64) -> f64 {
    let (k, damping) = law.springs(meff);
    (k * pen + damping * rate).max(0.0)
}
