//! What the robot does while nobody needs it: it types and blinks, and now and
//! then has a coffee, stretches, goes for a walk or dozes off. Every bit of it
//! is a few still pictures with a time each, so that between them nothing runs
//! at all. No windows and no clock here.

use super::moves::{RISE_MS, SIT_MS, STEP_MS};
use super::{Pose, Way};

/// Between two small things it does (ms).
const SMALL: (u32, u32) = (6_000, 14_000);
/// Between two large ones; twice as long on battery.
const LARGE: (u32, u32) = (70_000, 170_000);
/// Nobody has touched the PC for this long: it falls asleep.
pub const SLEEPY_MS: u64 = 3 * 60_000;
/// Asleep, it looks this often whether somebody is back.
pub const PEEK_MS: u32 = 2_500;
/// For how long it stands at the far end of its walk.
const STANDS_MS: u32 = 2_200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Blink,
    Type,
    Look,
    Nod,
    Coffee,
    Stretch,
    Walk,
    Doze,
}

const LARGE_ONES: [Act; 4] = [Act::Coffee, Act::Walk, Act::Stretch, Act::Doze];

/// One after the other, each for its time (ms).
pub type Scene = Vec<(Pose, u32)>;

pub struct Life {
    seed: u64,
    last: Option<Act>,
    /// When the next large thing may come (ms); 0: not decided yet.
    large_at: u64,
}

impl Life {
    pub fn new(seed: u64) -> Life {
        Life { seed: seed | 1, last: None, large_at: 0 }
    }

    /// Any number in `from..to`. Good enough for a robot's moods.
    pub fn any(&mut self, (from, to): (u32, u32)) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        from + ((self.seed >> 20) % u64::from((to - from).max(1))) as u32
    }

    /// How long until it does something again (ms).
    pub fn pause(&mut self) -> u32 {
        self.any(SMALL)
    }

    /// What it does now. `room`: there is some to walk in.
    pub fn next(&mut self, now: u64, room: bool, saving: bool) -> Act {
        if self.large_at == 0 {
            self.large_at = now + u64::from(self.any((20_000, 45_000)));
        } else if now >= self.large_at {
            let gap = u64::from(self.any(LARGE)) * if saving { 2 } else { 1 };
            self.large_at = now + gap;
            let last = self.last;
            let may: Vec<Act> = LARGE_ONES.into_iter().filter(|a| Some(*a) != last && (room || *a != Act::Walk)).collect();
            let act = may[self.any((0, may.len() as u32)) as usize];
            self.last = Some(act);
            return act;
        }
        match self.any((0, 10)) {
            0..4 => Act::Type,
            4..7 => Act::Blink,
            7..9 => Act::Look,
            _ => Act::Nod,
        }
    }

    /// The pictures of `act`; it ends as it began, at its desk. A walk is
    /// `steps` long each way.
    pub fn scene(&mut self, act: Act, steps: u32) -> Scene {
        let mut s: Scene = match act {
            Act::Nod => return Vec::new(),
            Act::Blink => vec![(Pose::Blink, 130), (Pose::Desk, 170), (Pose::Blink, 120)],
            Act::Look => vec![(Pose::Blink, 110), (Pose::Look, self.any((1_200, 2_600))), (Pose::Blink, 110)],
            Act::Type => {
                let keys = self.any((6, 14));
                (0..keys).flat_map(|_| [(Pose::Keys, 110), (Pose::Desk, 120)]).collect()
            }
            Act::Coffee => vec![
                (Pose::Up, RISE_MS),
                (Pose::Mug, 1_400),
                (Pose::Sip, 1_500),
                (Pose::Mug, 2_400),
                (Pose::Sip, 1_300),
                (Pose::Mug, 1_100),
                (Pose::Up, SIT_MS),
            ],
            Act::Stretch => stretches(),
            Act::Walk => vec![
                (Pose::Up, RISE_MS),
                (Pose::Walk(Way::Out), steps * STEP_MS),
                (Pose::Walk(Way::There), STANDS_MS),
                (Pose::Walk(Way::Back), steps * STEP_MS),
                (Pose::Up, SIT_MS),
            ],
            Act::Doze => sleeps(6).into_iter().chain([(Pose::Look, 900), (Pose::Blink, 130), (Pose::Desk, 200), (Pose::Blink, 120)]).collect(),
        };
        s.push((Pose::Desk, 0));
        s
    }
}

fn stretches() -> Scene {
    vec![(Pose::Up, RISE_MS), (Pose::Yawn, 1_900), (Pose::Happy, 700), (Pose::Up, SIT_MS)]
}

/// Eyes shut, with `rounds` of z's.
fn sleeps(rounds: usize) -> Scene {
    let first = [(Pose::Blink, 700), (Pose::Desk, 600), (Pose::Blink, 900)];
    first.into_iter().chain((0..rounds * 4).map(|i| (Pose::Sleep((i % 4) as u8), 850))).collect()
}

/// Nobody is there: it falls asleep and stays so, without moving after a while.
pub fn falls_asleep() -> Scene {
    sleeps(5).into_iter().chain([(Pose::Sleep(3), 0)]).collect()
}

pub fn wakes() -> Scene {
    [(Pose::Look, 700)].into_iter().chain(stretches()).chain([(Pose::Desk, 0)]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_it_does_ends_at_its_desk_and_soon() {
        let mut l = Life::new(7);
        for act in [Act::Blink, Act::Type, Act::Look, Act::Coffee, Act::Stretch, Act::Walk, Act::Doze] {
            let s = l.scene(act, 13);
            assert_eq!(s.last(), Some(&(Pose::Desk, 0)), "{act:?}");
            assert!(s[..s.len() - 1].iter().all(|(_, ms)| *ms >= 100), "{act:?}: never more than ten pictures a second");
            assert!(s.iter().map(|(_, ms)| ms).sum::<u32>() < 30_000, "{act:?}");
        }
        assert!(l.scene(Act::Nod, 13).is_empty());
        assert_eq!(falls_asleep().last(), Some(&(Pose::Sleep(3), 0)));
    }

    #[test]
    fn an_hour_has_some_of_everything_and_little_to_draw() {
        let (mut l, mut now, mut pictures) = (Life::new(42), 1_000_000u64, 0);
        let (start, mut seen) = (now, Vec::new());
        while now < start + 3_600_000 {
            let act = l.next(now, true, false);
            let s = l.scene(act, 13);
            pictures += s.len();
            now += u64::from(l.pause()) + s.iter().map(|(_, ms)| u64::from(*ms)).sum::<u64>();
            seen.push(act);
        }
        for act in LARGE_ONES {
            let n = seen.iter().filter(|a| **a == act).count();
            assert!((2..=16).contains(&n), "{act:?} {n} times");
        }
        assert!(seen.windows(2).all(|w| !(w[0] == w[1] && LARGE_ONES.contains(&w[0]))));
        // At a third of a millisecond each that is less than two seconds of work.
        assert!(pictures < 5_000, "{pictures}");
    }

    #[test]
    fn it_walks_only_where_there_is_room_and_rests_more_on_battery() {
        let count = |room, saving| {
            let (mut l, mut walks, mut large) = (Life::new(3), 0, 0);
            for i in 0..2_000u64 {
                let a = l.next(1_000 + i * 10_000, room, saving);
                walks += usize::from(a == Act::Walk);
                large += usize::from(LARGE_ONES.contains(&a));
            }
            (walks, large)
        };
        assert_eq!(count(false, false).0, 0);
        assert!(count(true, false).0 > 10);
        assert!(count(true, true).1 * 3 < count(true, false).1 * 2);
    }
}
