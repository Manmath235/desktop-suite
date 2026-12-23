//! What the pet does, and how it holds itself while doing it. Pure: time and
//! chance come from outside, so every rule can be tested.

use std::f32::consts::{PI, TAU};

use crate::config::PetPace;

/// What the pet is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Idle,
    Look,
    /// On its way somewhere (see `Mind::leg`).
    Roam,
    /// Goes to see what the pointer is doing.
    Chase,
    Spin,
    Dance,
    Bounce,
    /// Hearts.
    Love,
    /// Hides behind the screen's edge and looks round it.
    Peek,
    Sit,
    Yawn,
    Stretch,
    Sleep,
    Wake,
    /// Clicked: a hop and a smile.
    Happy,
    /// Picked up.
    Held,
    /// The charger was connected.
    Charging,
    /// Something was finished.
    Celebrate,
    /// A coding agent waits for an answer.
    Alert,
    /// The battery is low.
    Tired,
}

impl Act {
    /// Only breathes and blinks.
    pub fn rests(self) -> bool {
        matches!(self, Act::Idle | Act::Sit | Act::Tired | Act::Sleep)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Plugged,
    BatteryLow(bool),
    UserAway(bool),
    AgentWaiting(bool),
    Finished,
    Petted,
    Grabbed,
    Dropped,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habits {
    pub roam: bool,
    pub reactions: bool,
    pub pace: PetPace,
    /// Never rolls over, and hardly tilts (`PetLook::upright`).
    pub upright: bool,
}

/// How the pet looks at one moment. Every value moves smoothly to the next
/// act's, so no change is abrupt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// Taller (above 0) or flatter (below).
    pub stretch: f32,
    /// Degrees, to the right.
    pub lean: f32,
    /// Height above the ground (DIP).
    pub lift: f32,
    /// How far the eyes are open, 0..=1.
    pub eyes: f32,
    /// Closed eyes smile (1) or rest (0).
    pub joy: f32,
    /// -1 sad ..= 1 smiling.
    pub smile: f32,
    pub mouth: f32,
    pub blush: f32,
    pub glow: f32,
    /// How much the feet step.
    pub steps: f32,
    pub zzz: f32,
    pub sparkle: f32,
    pub bolt: f32,
    pub alert: f32,
    pub sweat: f32,
    pub hearts: f32,
    pub notes: f32,
}

const FIELDS: usize = 17;

impl Pose {
    fn values(self) -> [f32; FIELDS] {
        let p = self;
        [p.stretch, p.lean, p.lift, p.eyes, p.joy, p.smile, p.mouth, p.blush, p.glow, p.steps, p.zzz, p.sparkle, p.bolt, p.alert, p.sweat, p.hearts, p.notes]
    }

    fn of(v: [f32; FIELDS]) -> Pose {
        let [stretch, lean, lift, eyes, joy, smile, mouth, blush, glow, steps, zzz, sparkle, bolt, alert, sweat, hearts, notes] = v;
        Pose { stretch, lean, lift, eyes, joy, smile, mouth, blush, glow, steps, zzz, sparkle, bolt, alert, sweat, hearts, notes }
    }
}

/// A pose on its way to another, each value on its own critically damped
/// spring: it never overshoots and never jumps.
#[derive(Clone, Copy, Debug)]
pub struct Limbs {
    at: [f32; FIELDS],
    speed: [f32; FIELDS],
}

/// How stiff the springs are (1/s).
const STIFF: f32 = 16.0;

impl Limbs {
    pub fn new(p: Pose) -> Limbs {
        Limbs { at: p.values(), speed: [0.0; FIELDS] }
    }

    pub fn pose(&self) -> Pose {
        Pose::of(self.at)
    }

    pub fn step(&mut self, to: Pose, dt: f32) {
        let decay = (-STIFF * dt).exp();
        for ((at, speed), to) in self.at.iter_mut().zip(&mut self.speed).zip(to.values()) {
            // The exact solution, so a late frame is as good as many small ones.
            let off = *at - to;
            let push = *speed + STIFF * off;
            *at = to + (off + push * dt) * decay;
            *speed = (*speed - STIFF * push * dt) * decay;
        }
    }
}

pub struct Mind {
    pub act: Act,
    /// When it began (seconds).
    since: f64,
    /// When it is over; `None`: it lasts until something happens.
    until: Option<f64>,
    seed: u32,
    low: bool,
    away: bool,
    waiting: bool,
    /// Out on a trip: how many more places it goes to before it returns.
    trip: Option<u32>,
    leg: u32,
    /// What it did last, so it does something else next.
    last: Act,
    pub habits: Habits,
}

impl Mind {
    pub fn new(seed: u32, now: f64, habits: Habits) -> Mind {
        let mut m = Mind { act: Act::Idle, since: now, until: None, seed: seed | 1, low: false, away: false, waiting: false, trip: None, leg: 0, last: Act::Idle, habits };
        m.rest(now);
        m
    }

    /// 0..1, another each time.
    pub fn chance(&mut self) -> f32 {
        // xorshift32
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }

    fn between(&mut self, from: f32, to: f32) -> f64 {
        (from + (to - from) * self.chance()) as f64
    }

    fn begin(&mut self, act: Act, now: f64, lasts: Option<f64>) {
        self.act = act;
        self.since = now;
        self.until = lasts.map(|l| now + l);
    }

    /// Back to what the state of things asks for. It rests at its side.
    fn rest(&mut self, now: f64) {
        self.trip = None;
        if self.waiting {
            self.begin(Act::Alert, now, None);
        } else if self.away {
            self.begin(Act::Sleep, now, None);
        } else if self.low {
            self.begin(Act::Tired, now, None);
        } else {
            let (from, to) = match self.habits.pace {
                PetPace::Calm => (6.0, 14.0),
                PetPace::Normal => (1.2, 3.5),
                PetPace::Lively => (0.4, 1.2),
            };
            let lasts = self.between(from, to);
            self.begin(Act::Idle, now, Some(lasts));
        }
    }

    /// Any of `all` but the last one, the heavier the likelier.
    fn pick(&mut self, all: &[(Act, u32)]) -> Act {
        let (last, upright) = (self.last, self.habits.upright);
        let open = || all.iter().filter(move |(a, _)| *a != last && !(upright && *a == Act::Spin));
        let total: u32 = open().map(|a| a.1).sum();
        let mut at = (self.chance() * total as f32) as u32;
        let act = open().find(|(_, w)| if at < *w { true } else { at -= w; false }).map_or(Act::Look, |a| a.0);
        self.last = act;
        act
    }

    /// Something to do by itself.
    fn fancy(&mut self, now: f64) {
        let mut all = vec![
            (Act::Dance, 11), (Act::Spin, 9), (Act::Bounce, 9), (Act::Peek, 11), (Act::Love, 6),
            (Act::Look, 9), (Act::Sit, 6), (Act::Stretch, 5), (Act::Yawn, 4),
        ];
        if self.habits.roam {
            all.extend([(Act::Roam, 110), (Act::Chase, 14)]);
        }
        match self.pick(&all) {
            Act::Roam => {
                self.trip = Some(1 + (self.chance() * 4.0) as u32);
                self.go(now);
            }
            act => {
                if act == Act::Chase {
                    self.trip = Some(0);
                }
                self.perform(act, now);
            }
        }
    }

    fn perform(&mut self, act: Act, now: f64) {
        let lasts = match act {
            Act::Chase => self.between(4.0, 7.0),
            Act::Sit => self.between(4.0, 9.0),
            Act::Dance => self.between(3.0, 5.0),
            Act::Bounce => 2.4,
            Act::Peek => PEEK as f64,
            Act::Spin => SPIN as f64,
            Act::Look => 2.4,
            Act::Stretch => 2.2,
            _ => 2.0,
        };
        self.begin(act, now, Some(lasts));
    }

    /// Off to the next place.
    fn go(&mut self, now: f64) {
        self.leg += 1;
        // Longer than any way there is; `arrived` ends it.
        self.begin(Act::Roam, now, Some(120.0));
    }

    /// Which way of the trip this is, and whether it leads back to a side.
    pub fn leg(&self) -> (u32, bool) {
        (self.leg, self.trip.is_none_or(|n| n == 0))
    }

    /// Whether it may be away from its side now. Otherwise it goes there,
    /// whatever else it does.
    pub fn is_out(&self) -> bool {
        self.trip.is_some()
    }

    /// Still on its way to its side: it does nothing new before it is there.
    pub fn hold(&mut self, now: f64) {
        if self.act == Act::Idle {
            self.until = self.until.map(|u| u.max(now + 0.4));
        }
    }

    /// Time has passed.
    pub fn tick(&mut self, now: f64) {
        if self.until.is_none_or(|u| now < u) {
            return;
        }
        match self.act {
            Act::Idle => self.fancy(now),
            // Out on a trip: the trick is over, on to the next place.
            _ if self.trip.is_some() && !matches!(self.act, Act::Roam | Act::Happy) => self.go(now),
            // A yawn is sometimes followed by a nap.
            Act::Yawn if !self.away => {
                if self.chance() < 0.25 {
                    let lasts = self.between(10.0, 20.0);
                    self.begin(Act::Sleep, now, Some(lasts));
                } else {
                    self.rest(now);
                }
            }
            Act::Sleep => self.begin(Act::Wake, now, Some(1.6)),
            _ => self.rest(now),
        }
    }

    /// It is where it wanted to go: back at a side, or somewhere to do a
    /// trick before it goes on.
    pub fn arrived(&mut self, now: f64) {
        if self.act != Act::Roam {
            return;
        }
        match self.trip {
            Some(n) if n > 0 => {
                self.trip = Some(n - 1);
                if self.chance() < 0.6 {
                    let act = self.pick(&[(Act::Spin, 3), (Act::Dance, 2), (Act::Bounce, 3), (Act::Love, 2), (Act::Look, 2)]);
                    self.perform(act, now);
                } else {
                    self.go(now);
                }
            }
            _ => self.rest(now),
        }
    }

    pub fn on(&mut self, e: Event, now: f64) {
        let (held, before) = (self.act == Act::Held, self.act);
        // Kept even while reactions are off: they may be switched on later.
        match e {
            Event::BatteryLow(on) => self.low = on,
            Event::UserAway(on) => self.away = on,
            Event::AgentWaiting(on) => self.waiting = on && self.habits.reactions,
            _ => {}
        }
        if !self.habits.reactions {
            self.low = false;
        }
        match e {
            Event::Grabbed => self.begin(Act::Held, now, None),
            Event::Dropped if held => self.begin(Act::Happy, now, Some(0.9)),
            // Nothing takes it out of the hand.
            _ if held => {}
            Event::Petted => self.begin(Act::Happy, now, Some(1.8)),
            Event::UserAway(true) if !self.waiting => self.begin(Act::Yawn, now, Some(1.8)),
            Event::UserAway(false) if self.act == Act::Sleep => self.begin(Act::Wake, now, Some(1.6)),
            _ if !self.habits.reactions => {}
            Event::Plugged => self.begin(Act::Charging, now, Some(4.0)),
            Event::Finished => self.begin(Act::Celebrate, now, Some(4.5)),
            Event::AgentWaiting(true) if self.act != Act::Alert => self.begin(Act::Alert, now, None),
            Event::AgentWaiting(false) if self.act == Act::Alert => self.rest(now),
            Event::BatteryLow(true) if self.act != Act::Alert => self.begin(Act::Tired, now, None),
            Event::BatteryLow(false) if self.act == Act::Tired => self.rest(now),
            _ => {}
        }
        if self.act != before {
            self.trip = None;
        }
    }

    /// The habits were changed in Settings.
    pub fn set_habits(&mut self, h: Habits, now: f64) {
        if h == self.habits {
            return;
        }
        self.habits = h;
        if !h.reactions {
            (self.low, self.waiting) = (false, false);
        }
        if self.act != Act::Held {
            self.rest(now);
        }
    }

    /// Seconds into the act.
    pub fn age(&self, now: f64) -> f32 {
        (now - self.since) as f32
    }

    /// The pose to move to now. `still`: no movement, only how it looks.
    pub fn pose(&self, now: f64, still: bool) -> Pose {
        let mut pose = self.act_pose(now, still);
        if self.habits.upright {
            pose.lean *= UPRIGHT;
        }
        pose
    }

    fn act_pose(&self, now: f64, still: bool) -> Pose {
        let t = if still { 0.0 } else { self.age(now) };
        let clock = if still { 0.0 } else { now as f32 };
        let breath = |rate: f32| (clock * rate * TAU).sin();
        let hop = |rate: f32, high: f32| (t * rate * PI).sin().abs() * high;
        let calm = Pose { stretch: 0.018 * breath(0.28), lift: 0.0, eyes: 1.0, smile: 0.55, blush: 0.55, glow: 0.45, ..Pose::default() };
        match self.act {
            Act::Idle => calm,
            Act::Look => Pose { lean: 7.0 * (t * 2.4).sin(), ..calm },
            // Waddles from foot to foot.
            Act::Roam => Pose { steps: 1.0, lean: 3.5 * (clock * 9.0).sin(), lift: 1.2 + 1.2 * (clock * 18.0).cos(), smile: 0.85, glow: 0.7, ..calm },
            Act::Chase => Pose { steps: 1.0, lift: 1.8 + 1.8 * (clock * 18.0).cos(), smile: 1.0, mouth: 0.3, blush: 0.9, glow: 0.7, ..calm },
            Act::Spin => Pose { lift: 2.0, eyes: 0.0, joy: 1.0, smile: 1.0, blush: 0.9, glow: 0.7, ..calm },
            Act::Dance => Pose { stretch: 0.05 * (t * 9.0).sin(), lean: 13.0 * (t * 4.5).sin(), lift: hop(2.86, 6.0), steps: 0.8, eyes: 0.0, joy: 1.0, smile: 1.0, blush: 0.9, notes: 1.0, ..calm },
            Act::Bounce => Pose { stretch: 0.10 * (t * 1.67 * TAU).cos() * -1.0, lift: hop(1.67, 17.0), smile: 1.0, mouth: 0.3, blush: 0.8, ..calm },
            Act::Love => Pose { stretch: 0.03 * breath(1.2), eyes: 0.0, joy: 1.0, smile: 1.0, blush: 1.0, glow: 0.8, hearts: 1.0, ..calm },
            Act::Peek => Pose { smile: 0.9, blush: 0.9, ..calm },
            Act::Sit => Pose { stretch: -0.10 + 0.014 * breath(0.25), lift: 0.0, eyes: 0.72, smile: 0.7, ..calm },
            Act::Yawn => {
                let open = if still { 1.0 } else { (t / 1.8 * PI).sin().max(0.0) };
                Pose { stretch: 0.10 * open, eyes: 1.0 - open, mouth: open, smile: 0.0, ..calm }
            }
            Act::Stretch => {
                let reach = if still { 1.0 } else { (t / 2.2 * PI).sin().max(0.0) };
                Pose { stretch: 0.20 * reach, lean: 6.0 * reach * (t * 2.2).sin(), eyes: 1.0 - reach, joy: reach, ..calm }
            }
            Act::Sleep => Pose { stretch: -0.13 + 0.03 * breath(0.18), lift: 0.0, eyes: 0.0, smile: 0.25, glow: 0.2, zzz: 1.0, blush: 0.7, ..calm },
            Act::Wake => Pose { stretch: 0.08, eyes: (t / 1.2).min(1.0), smile: 0.3, ..calm },
            Act::Happy => Pose { lift: hop(2.4, 15.0), eyes: 0.0, joy: 1.0, smile: 1.0, blush: 1.0, glow: 0.8, sparkle: 0.7, ..calm },
            Act::Held => Pose { stretch: 0.09, lift: 10.0, lean: 5.0 * (t * 9.0).sin(), eyes: 1.0, smile: 0.1, mouth: 0.45, steps: 0.8, ..calm },
            Act::Charging => Pose { lift: hop(1.2, 5.0), eyes: 0.0, joy: 1.0, smile: 1.0, blush: 0.9, glow: 1.0, bolt: 1.0, ..calm },
            Act::Celebrate => Pose { lift: hop(2.0, 22.0), lean: 9.0 * (t * 6.3).sin(), eyes: 0.0, joy: 1.0, smile: 1.0, mouth: 0.6, blush: 1.0, glow: 1.0, sparkle: 1.0, ..calm },
            // Hops now and then rather than all the time.
            Act::Alert => {
                let high = if (t % 4.0) < 1.0 { hop(2.0, 11.0) } else { 0.0 };
                Pose { lift: high, smile: 0.15, mouth: 0.2, glow: 0.8, alert: 1.0, ..calm }
            }
            Act::Tired => Pose { stretch: -0.07 + 0.02 * breath(0.2), lift: 0.0, eyes: 0.42, smile: -0.55, blush: 0.15, glow: 0.1, sweat: 1.0, ..calm },
        }
    }

    /// Milliseconds to the next frame: quick when it moves, slow at rest.
    pub fn frame_ms(&self) -> u32 {
        match self.act {
            Act::Idle | Act::Sit | Act::Tired => 60,
            Act::Sleep => 125,
            _ => MOVING_MS,
        }
    }
}

/// Between frames while it moves: about 30 a second, as smooth as it needs to
/// be at its size and at half the work of 60.
pub const MOVING_MS: u32 = 30;

/// How far the eyes are open for blinking: closed for a moment every few
/// seconds, at another time in each stretch of four.
pub fn blink(now: f64) -> f32 {
    const EVERY: f64 = 4.0;
    let slot = (now / EVERY).floor();
    let at = 0.4 + 3.0 * ((slot * 0.618_034).fract());
    let off = (now - slot * EVERY - at).abs();
    (off / 0.09).min(1.0) as f32
}

const PEEK: f32 = 3.4;
const SPIN: f32 = 1.3;
/// How much of a tilt is left for one that stays upright: the whole picture
/// tilts, and a body that stands on its legs doesn't.
const UPRIGHT: f32 = 0.25;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Mind {
    /// How far it has turned head over heels (degrees).
    pub fn turn(&self, now: f64) -> f32 {
        if self.act == Act::Spin { 360.0 * smooth(self.age(now) / (SPIN - 0.2)) } else { 0.0 }
    }

    /// How far it hides behind the edge, 0..=1: away, half a look, back.
    pub fn hidden(&self, now: f64) -> f32 {
        if self.act != Act::Peek {
            return 0.0;
        }
        let t = self.age(now);
        smooth(t / 0.5) - 0.55 * smooth((t - 1.2) / 0.4) - 0.45 * smooth((t - 2.6) / 0.5)
    }
}

/// The free area for its feet: left, top, right, bottom (px).
pub type Field = (f32, f32, f32, f32);

/// The nearest place at a side of `f`.
pub fn side_of(at: (f32, f32), f: Field) -> (f32, f32) {
    (if at.0 < (f.0 + f.2) / 2.0 { f.0 } else { f.2 }, at.1.clamp(f.1, f.3))
}

/// A place along the bottom edge of `f`; `x` is 0..1.
pub fn somewhere(f: Field, x: f32) -> (f32, f32) {
    (f.0 + (f.2 - f.0) * x, f.3)
}

/// Its speed (px/s) after `dt` on the way to `to`: turns in a curve, and
/// slows down before it gets there.
pub fn steer(speed: (f32, f32), way: (f32, f32), cruise: f32, dt: f32) -> (f32, f32) {
    let far = way.0.hypot(way.1);
    if far < 0.01 {
        return (0.0, 0.0);
    }
    let pace = cruise.min(far * 2.6) / far;
    let ease = 1.0 - (-4.0 * dt).exp();
    (speed.0 + (way.0 * pace - speed.0) * ease, speed.1 + (way.1 * pace - speed.1) * ease)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Act; 20] = [Act::Idle, Act::Look, Act::Roam, Act::Chase, Act::Spin, Act::Dance, Act::Bounce, Act::Love, Act::Peek, Act::Sit, Act::Yawn, Act::Stretch, Act::Sleep, Act::Wake, Act::Happy, Act::Held, Act::Charging, Act::Celebrate, Act::Alert, Act::Tired];

    fn mind(roam: bool, reactions: bool) -> Mind {
        Mind::new(7, 0.0, Habits { roam, reactions, pace: PetPace::Normal, upright: false })
    }

    fn acts_over(m: &mut Mind, seconds: u32) -> Vec<Act> {
        let mut since = 0;
        (0..seconds * 10)
            .map(|i| {
                m.tick(i as f64 / 10.0);
                // Every way takes it three seconds.
                since = if m.act == Act::Roam { since + 1 } else { 0 };
                if since > 30 {
                    since = 0;
                    m.arrived(i as f64 / 10.0);
                }
                m.act
            })
            .collect()
    }

    #[test]
    fn left_alone_it_finds_things_to_do() {
        let acts = acts_over(&mut mind(true, true), 3 * 3600);
        for want in [Act::Idle, Act::Look, Act::Roam, Act::Chase, Act::Spin, Act::Dance, Act::Bounce, Act::Love, Act::Peek, Act::Sit, Act::Yawn, Act::Stretch, Act::Sleep, Act::Wake] {
            assert!(acts.contains(&want), "{want:?}");
        }
    }

    #[test]
    fn it_never_goes_away_when_that_is_off() {
        let acts = acts_over(&mut mind(false, true), 1800);
        assert!(!acts.contains(&Act::Roam) && !acts.contains(&Act::Chase));
    }

    #[test]
    fn it_is_busy_most_of_the_time() {
        let acts = acts_over(&mut mind(true, true), 1800);
        let still = acts.iter().filter(|a| a.rests()).count();
        assert!(still * 100 / acts.len() < 45, "{}% at rest", still * 100 / acts.len());
    }

    #[test]
    fn it_only_rests_at_its_side() {
        let mut m = mind(true, true);
        let mut out = 0;
        for i in 0..36_000 {
            let now = i as f64 / 10.0;
            m.tick(now);
            if m.act == Act::Roam && i % 25 == 0 {
                m.arrived(now);
            }
            out += u32::from(m.is_out());
            assert!(!(m.is_out() && (m.act.rests() || matches!(m.act, Act::Yawn | Act::Peek))), "{:?} away from its side", m.act);
        }
        assert!(out > 5000, "it does get out");
    }

    #[test]
    fn whatever_happens_on_a_trip_sends_it_home() {
        for e in [Event::Plugged, Event::Finished, Event::AgentWaiting(true), Event::BatteryLow(true), Event::UserAway(true), Event::Grabbed] {
            let mut m = mind(true, true);
            m.trip = Some(3);
            m.go(1.0);
            assert!(m.is_out());
            m.on(e, 2.0);
            assert!(!m.is_out(), "{e:?}");
        }
    }

    #[test]
    fn it_turns_once_and_comes_out_of_hiding() {
        let mut m = mind(true, true);
        (m.act, m.since) = (Act::Spin, 0.0);
        assert_eq!((m.turn(0.0), m.turn(SPIN as f64)), (0.0, 360.0));
        m.act = Act::Peek;
        assert_eq!(m.hidden(0.0), 0.0);
        assert!(m.hidden(1.0) > 0.99 && (0.3..0.6).contains(&m.hidden(2.0)) && m.hidden(PEEK as f64).abs() < 0.001);
    }

    #[test]
    fn a_person_or_an_animal_never_rolls_over_and_hardly_tilts() {
        let mut m = mind(true, true);
        m.habits.upright = true;
        for i in 0..40_000 {
            let now = i as f64 * 0.1;
            m.tick(now);
            if i % 50 == 0 {
                m.arrived(now);
            }
            assert!(m.act != Act::Spin && m.turn(now) == 0.0);
            assert!(m.pose(now, false).lean.abs() < 3.5, "{:?}", m.act);
        }
    }

    #[test]
    fn it_sleeps_while_nobody_is_there_and_wakes_up_after() {
        let mut m = mind(true, true);
        m.on(Event::UserAway(true), 1.0);
        assert_eq!(m.act, Act::Yawn);
        m.tick(3.0);
        assert_eq!(m.act, Act::Sleep);
        m.tick(9_000.0);
        assert_eq!(m.act, Act::Sleep, "for as long as it takes");
        m.on(Event::UserAway(false), 9_001.0);
        assert_eq!(m.act, Act::Wake);
        m.tick(9_003.0);
        assert_eq!(m.act, Act::Idle);
    }

    #[test]
    fn a_waiting_agent_is_shown_until_it_is_answered() {
        let mut m = mind(true, true);
        m.on(Event::AgentWaiting(true), 1.0);
        m.tick(500.0);
        assert_eq!(m.act, Act::Alert);
        m.on(Event::Petted, 501.0);
        m.tick(504.0);
        assert_eq!(m.act, Act::Alert, "a click doesn't answer it");
        m.on(Event::AgentWaiting(false), 505.0);
        assert_eq!(m.act, Act::Idle);
    }

    #[test]
    fn a_low_battery_tires_it_and_the_charger_cheers_it_up() {
        let mut m = mind(true, true);
        m.on(Event::BatteryLow(true), 1.0);
        assert_eq!(m.act, Act::Tired);
        m.on(Event::BatteryLow(false), 2.0);
        m.on(Event::Plugged, 2.0);
        assert_eq!(m.act, Act::Charging);
        m.tick(7.0);
        assert_eq!(m.act, Act::Idle);
    }

    #[test]
    fn without_reactions_only_the_hand_and_sleep_count() {
        let mut m = mind(true, false);
        for e in [Event::Plugged, Event::Finished, Event::AgentWaiting(true), Event::BatteryLow(true)] {
            m.on(e, 1.0);
            assert_eq!(m.act, Act::Idle, "{e:?}");
        }
        m.on(Event::Petted, 1.0);
        assert_eq!(m.act, Act::Happy);
    }

    #[test]
    fn nothing_takes_it_out_of_the_hand() {
        let mut m = mind(true, true);
        m.on(Event::Grabbed, 1.0);
        for e in [Event::Plugged, Event::Finished, Event::AgentWaiting(true), Event::UserAway(true)] {
            m.on(e, 2.0);
            assert_eq!(m.act, Act::Held);
        }
        m.on(Event::Dropped, 3.0);
        assert_eq!(m.act, Act::Happy);
        m.tick(5.0);
        assert_eq!(m.act, Act::Alert, "what came meanwhile isn't lost");
    }

    #[test]
    fn from_one_act_to_another_nothing_jumps() {
        for a in ALL {
            for b in ALL {
                let mut m = mind(true, true);
                m.act = a;
                let mut limbs = Limbs::new(m.pose(3.0, false));
                m.act = b;
                m.since = 3.0;
                let mut last = limbs.pose();
                for i in 1..=90 {
                    limbs.step(m.pose(3.0 + i as f64 / 60.0, false), 1.0 / 60.0);
                    let p = limbs.pose();
                    assert!((p.lift - last.lift).abs() < 3.5 && (p.lean - last.lean).abs() < 3.0 && (p.eyes - last.eyes).abs() < 0.2, "{a:?} to {b:?}");
                    last = p;
                }
            }
        }
    }

    #[test]
    fn a_late_frame_ends_where_many_small_ones_do() {
        let (from, to) = (Pose::default(), Pose { lift: 20.0, ..Pose::default() });
        let (mut one, mut many) = (Limbs::new(from), Limbs::new(from));
        one.step(to, 0.2);
        (0..20).for_each(|_| many.step(to, 0.01));
        assert!((one.pose().lift - many.pose().lift).abs() < 0.01);
    }

    #[test]
    fn standing_still_it_looks_the_same_at_any_time() {
        for act in ALL {
            let mut m = mind(true, true);
            m.act = act;
            assert_eq!(m.pose(1.0, true), m.pose(77.7, true), "{act:?}");
        }
    }

    #[test]
    fn it_blinks_now_and_then() {
        let shut = (0..6000).filter(|i| blink(*i as f64 / 100.0) < 0.3).count();
        assert!((30..200).contains(&shut), "{shut} hundredths of a second in a minute");
    }

    #[test]
    fn it_walks_from_side_to_side_and_stays_on_the_ground() {
        let f = (20.0, 90.0, 1900.0, 1030.0);
        assert_eq!(somewhere(f, 0.0), (20.0, 1030.0));
        assert_eq!(somewhere(f, 0.5), (960.0, 1030.0));
        assert_eq!(somewhere(f, 1.0), (1900.0, 1030.0));
        let m = mind(true, true);
        assert!((0..100).all(|i| m.pose(i as f64 / 10.0, false).lift < 5.0), "its feet are on the ground");
        assert_eq!(side_of((700.0, 500.0), f), (20.0, 500.0));
        assert_eq!(side_of((1200.0, 2000.0), f), (1900.0, 1030.0));
    }

    #[test]
    fn it_gets_where_it_wants_without_racing_past() {
        let (mut at, mut v, to) = ((0.0f32, 0.0f32), (0.0, 200.0), (900.0, -300.0));
        let mut fastest = 0.0f32;
        for _ in 0..60 * 20 {
            v = steer(v, (to.0 - at.0, to.1 - at.1), 150.0, 1.0 / 60.0);
            at = (at.0 + v.0 / 60.0, at.1 + v.1 / 60.0);
            fastest = fastest.max(v.0.hypot(v.1));
            assert!(at.0 < to.0 + 8.0);
        }
        assert!((at.0 - to.0).hypot(at.1 - to.1) < 3.0, "{at:?}");
        assert!(fastest < 201.0);
    }
}
