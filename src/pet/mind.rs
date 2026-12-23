//! What the pet does, and how it holds itself while doing it. Pure: time and
//! chance come from outside, so every rule can be tested.

use std::f32::consts::{PI, TAU};

use crate::config::PetPace;

/// What the pet is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Idle,
    Look,
    Wander,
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
}

const FIELDS: usize = 15;

impl Pose {
    fn values(self) -> [f32; FIELDS] {
        let p = self;
        [p.stretch, p.lean, p.lift, p.eyes, p.joy, p.smile, p.mouth, p.blush, p.glow, p.steps, p.zzz, p.sparkle, p.bolt, p.alert, p.sweat]
    }

    fn of(v: [f32; FIELDS]) -> Pose {
        let [stretch, lean, lift, eyes, joy, smile, mouth, blush, glow, steps, zzz, sparkle, bolt, alert, sweat] = v;
        Pose { stretch, lean, lift, eyes, joy, smile, mouth, blush, glow, steps, zzz, sparkle, bolt, alert, sweat }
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
    pub habits: Habits,
}

impl Mind {
    pub fn new(seed: u32, now: f64, habits: Habits) -> Mind {
        let mut m = Mind { act: Act::Idle, since: now, until: None, seed: seed | 1, low: false, away: false, waiting: false, habits };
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

    /// Back to what the state of things asks for.
    fn rest(&mut self, now: f64) {
        if self.waiting {
            self.begin(Act::Alert, now, None);
        } else if self.away {
            self.begin(Act::Sleep, now, None);
        } else if self.low {
            self.begin(Act::Tired, now, None);
        } else {
            let (from, to) = match self.habits.pace {
                PetPace::Calm => (16.0, 34.0),
                PetPace::Normal => (7.0, 16.0),
                PetPace::Lively => (3.0, 7.0),
            };
            let lasts = self.between(from, to);
            self.begin(Act::Idle, now, Some(lasts));
        }
    }

    /// Something to do by itself, after resting for a while.
    fn fancy(&mut self, now: f64) {
        let roam = if self.habits.roam { 34 } else { 0 };
        let all = [(Act::Wander, roam), (Act::Look, 24), (Act::Sit, 18), (Act::Stretch, 10), (Act::Yawn, 8)];
        let mut at = (self.chance() * all.iter().map(|a| a.1).sum::<i32>() as f32) as i32;
        let act = all.iter().find(|(_, w)| { at -= w; at < 0 }).map_or(Act::Look, |a| a.0);
        let lasts = match act {
            // The way there is long at most this; `arrived` ends it earlier.
            Act::Wander => 20.0,
            Act::Look => 2.6,
            Act::Sit => self.between(8.0, 18.0),
            Act::Stretch => 2.2,
            _ => 2.0,
        };
        self.begin(act, now, Some(lasts));
    }

    /// Time has passed.
    pub fn tick(&mut self, now: f64) {
        if self.until.is_none_or(|u| now < u) {
            return;
        }
        match self.act {
            Act::Idle => self.fancy(now),
            // A yawn is sometimes followed by a nap.
            Act::Yawn if !self.away => {
                if self.chance() < 0.5 {
                    let lasts = self.between(15.0, 35.0);
                    self.begin(Act::Sleep, now, Some(lasts));
                } else {
                    self.rest(now);
                }
            }
            Act::Sleep => self.begin(Act::Wake, now, Some(1.6)),
            _ => self.rest(now),
        }
    }

    /// The wandering pet is where it wanted to go.
    pub fn arrived(&mut self, now: f64) {
        if self.act == Act::Wander {
            self.rest(now);
        }
    }

    pub fn on(&mut self, e: Event, now: f64) {
        let held = self.act == Act::Held;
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
        let t = if still { 0.0 } else { self.age(now) };
        let clock = if still { 0.0 } else { now as f32 };
        let breath = |rate: f32| (clock * rate * TAU).sin();
        let hop = |rate: f32, high: f32| (t * rate * PI).sin().abs() * high;
        let calm = Pose { stretch: 0.018 * breath(0.28), lift: 5.0 + 2.4 * breath(0.22), eyes: 1.0, smile: 0.55, blush: 0.55, glow: 0.45, ..Pose::default() };
        match self.act {
            Act::Idle => calm,
            Act::Look => Pose { lean: 7.0 * (t * 2.4).sin(), ..calm },
            Act::Wander => Pose { steps: 1.0, lift: 7.0 + 2.0 * breath(1.6), smile: 0.8, ..calm },
            Act::Sit => Pose { stretch: -0.10 + 0.014 * breath(0.25), lift: 0.0, eyes: 0.72, smile: 0.7, ..calm },
            Act::Yawn => {
                let open = if still { 1.0 } else { (t / 1.8 * PI).sin().max(0.0) };
                Pose { stretch: 0.10 * open, eyes: 1.0 - open, mouth: open, smile: 0.0, lift: 2.0, ..calm }
            }
            Act::Stretch => {
                let reach = if still { 1.0 } else { (t / 2.2 * PI).sin().max(0.0) };
                Pose { stretch: 0.20 * reach, lean: 6.0 * reach * (t * 2.2).sin(), eyes: 1.0 - reach, joy: reach, ..calm }
            }
            Act::Sleep => Pose { stretch: -0.13 + 0.03 * breath(0.18), lift: 0.0, eyes: 0.0, smile: 0.25, glow: 0.2, zzz: 1.0, blush: 0.7, ..calm },
            Act::Wake => Pose { stretch: 0.08, eyes: (t / 1.2).min(1.0), smile: 0.3, ..calm },
            Act::Happy => Pose { lift: 4.0 + hop(2.4, 15.0), eyes: 0.0, joy: 1.0, smile: 1.0, blush: 1.0, glow: 0.8, sparkle: 0.7, ..calm },
            Act::Held => Pose { stretch: 0.09, lift: 10.0, lean: 5.0 * (t * 9.0).sin(), eyes: 1.0, smile: 0.1, mouth: 0.45, steps: 0.8, ..calm },
            Act::Charging => Pose { lift: 8.0 + 3.0 * breath(0.8), eyes: 0.0, joy: 1.0, smile: 1.0, blush: 0.9, glow: 1.0, bolt: 1.0, ..calm },
            Act::Celebrate => Pose { lift: 5.0 + hop(2.0, 22.0), lean: 9.0 * (t * 6.3).sin(), eyes: 0.0, joy: 1.0, smile: 1.0, mouth: 0.6, blush: 1.0, glow: 1.0, sparkle: 1.0, ..calm },
            // Hops now and then rather than all the time.
            Act::Alert => {
                let high = if (t % 4.0) < 1.0 { hop(2.0, 11.0) } else { 0.0 };
                Pose { lift: 5.0 + high, smile: 0.15, mouth: 0.2, glow: 0.8, alert: 1.0, ..calm }
            }
            Act::Tired => Pose { stretch: -0.07 + 0.02 * breath(0.2), lift: 0.0, eyes: 0.42, smile: -0.55, blush: 0.15, glow: 0.1, sweat: 1.0, ..calm },
        }
    }

    /// Milliseconds to the next frame: quick when it moves, slow at rest.
    pub fn frame_ms(&self) -> u32 {
        match self.act {
            Act::Wander | Act::Happy | Act::Held | Act::Charging | Act::Celebrate | Act::Stretch | Act::Yawn | Act::Wake | Act::Look | Act::Alert => 15,
            Act::Idle | Act::Sit | Act::Tired => 45,
            Act::Sleep => 90,
        }
    }
}

/// How far the eyes are open for blinking: closed for a moment every few
/// seconds, at another time in each stretch of four.
pub fn blink(now: f64) -> f32 {
    const EVERY: f64 = 4.0;
    let slot = (now / EVERY).floor();
    let at = 0.4 + 3.0 * ((slot * 0.618_034).fract());
    let off = (now - slot * EVERY - at).abs();
    (off / 0.09).min(1.0) as f32
}

/// Where a wandering pet goes: `x` in 0..=1 between `from` and `to`. One that
/// was put down away from the bottom edge stays near there, so it doesn't
/// float over what is being worked on.
pub fn goal(at: (f32, f32), floor: f32, span: (f32, f32), near: f32, x: f32) -> f32 {
    let (from, to) = if (floor - at.1).abs() <= near { span } else { ((at.0 - near).max(span.0), (at.0 + near).min(span.1)) };
    from + (to - from).max(0.0) * x
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Act; 14] = [Act::Idle, Act::Look, Act::Wander, Act::Sit, Act::Yawn, Act::Stretch, Act::Sleep, Act::Wake, Act::Happy, Act::Held, Act::Charging, Act::Celebrate, Act::Alert, Act::Tired];

    fn mind(roam: bool, reactions: bool) -> Mind {
        Mind::new(7, 0.0, Habits { roam, reactions, pace: PetPace::Normal })
    }

    fn acts_over(m: &mut Mind, seconds: u32) -> Vec<Act> {
        (0..seconds * 10).map(|i| { m.tick(i as f64 / 10.0); m.act }).collect()
    }

    #[test]
    fn left_alone_it_finds_things_to_do() {
        let acts = acts_over(&mut mind(true, true), 1800);
        for want in [Act::Idle, Act::Look, Act::Wander, Act::Sit, Act::Yawn, Act::Stretch, Act::Sleep, Act::Wake] {
            assert!(acts.contains(&want), "{want:?}");
        }
    }

    #[test]
    fn it_never_wanders_when_that_is_off() {
        assert!(!acts_over(&mut mind(false, true), 1800).contains(&Act::Wander));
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
    fn it_roams_the_bottom_edge_but_stays_near_a_place_it_was_put() {
        let span = (100.0, 1800.0);
        assert_eq!(goal((900.0, 1000.0), 1000.0, span, 160.0, 0.0), 100.0);
        assert_eq!(goal((900.0, 1000.0), 1000.0, span, 160.0, 1.0), 1800.0);
        assert_eq!(goal((900.0, 400.0), 1000.0, span, 160.0, 0.0), 740.0);
        assert_eq!(goal((900.0, 400.0), 1000.0, span, 160.0, 1.0), 1060.0);
        assert_eq!(goal((120.0, 400.0), 1000.0, span, 160.0, 0.0), 100.0, "never off the screen");
    }
}
