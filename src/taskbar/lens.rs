//! The icon under the pointer lifts, like an app icon on an iPad: it alone
//! grows, while the dock and the icons beside it keep still.

/// How much larger the icon right under the pointer gets.
pub const GROWTH: f32 = 0.2;
/// From an icon's middle, in buttons: fully lifted up to here, and not at all
/// from there. In between two icons, one goes down as the other comes up.
const LIFTED: f32 = 0.35;
const DOWN: f32 = 0.65;
/// One frame, and how much the effect comes or goes in it.
pub const FRAME_MS: u32 = 15;
const STEP: f32 = 0.125;
/// How much thicker than its set size the dock always is (DIP), so a lifted
/// icon has its room.
const SWELL: f32 = 10.0;

/// The effect on one dock: the pointer's place along it (DIP), and how far
/// the effect has come in (0 to 1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lens {
    pub at: f32,
    pub strength: f32,
    pub on: bool,
}

impl Lens {
    /// How large the icon centred at `centre` is, buttons being `cell` long.
    pub fn scale(&self, centre: f32, cell: f32) -> f32 {
        let d = ((centre - self.at) / cell).abs();
        if d >= DOWN || self.strength <= 0.0 {
            return 1.0;
        }
        let near = ((DOWN - d) / (DOWN - LIFTED)).min(1.0);
        1.0 + GROWTH * self.eased() * near * near * (3.0 - 2.0 * near)
    }

    /// Starts and ends gently.
    fn eased(&self) -> f32 {
        self.strength * self.strength * (3.0 - 2.0 * self.strength)
    }

    /// The room the effect takes now (DIP).
    pub fn swell(&self) -> f32 {
        SWELL * self.eased()
    }

    /// The effect fully in, right at `centre`.
    pub fn full(centre: f32) -> Lens {
        Lens { at: centre, strength: 1.0, on: true }
    }

    /// Neither in nor coming.
    pub fn at_rest(&self) -> bool {
        !self.on && self.strength <= 0.0
    }

    /// The next frame; `None` when the effect is fully in or out. A `pace`
    /// over 1 takes longer (see `BarSpeed`).
    pub fn step(self, pace: f32) -> Option<Lens> {
        let to = if self.on { 1.0 } else { 0.0 };
        let by = STEP / pace.max(0.1);
        let strength = if self.on { (self.strength + by).min(1.0) } else { (self.strength - by).max(0.0) };
        (self.strength != to).then_some(Lens { strength, ..self })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_icon_under_the_pointer_lifts() {
        let l = Lens { at: 100.0, strength: 1.0, on: true };
        assert!((l.scale(100.0, 36.0) - (1.0 + GROWTH)).abs() < 1e-5);
        assert_eq!(l.scale(110.0, 36.0), l.scale(100.0, 36.0), "all of it, wherever on the icon the pointer is");
        assert_eq!((l.scale(136.0, 36.0), l.scale(64.0, 36.0)), (1.0, 1.0), "the ones beside it keep still");
        let between = l.scale(118.0, 36.0);
        assert!(between > 1.0 && between < 1.0 + GROWTH);
        assert_eq!(Lens { strength: 0.0, ..l }.scale(100.0, 36.0), 1.0);
    }

    #[test]
    fn the_effect_takes_its_room_gently() {
        assert_eq!(Lens::default().swell(), 0.0);
        assert_eq!(Lens::full(0.0).swell(), SWELL);
        let half = Lens { strength: 0.5, ..Lens::full(0.0) };
        assert!((half.swell() - SWELL / 2.0).abs() < 1e-4);
        assert!(Lens::default().at_rest() && !half.at_rest());
    }

    fn run(mut l: Lens, pace: f32) -> (f32, i32) {
        let mut n = 0;
        while let Some(next) = l.step(pace) {
            (l, n) = (next, n + 1);
        }
        (l.strength, n)
    }

    #[test]
    fn it_comes_and_goes_in_steps_and_then_rests() {
        assert_eq!(run(Lens { at: 0.0, strength: 0.0, on: true }, 1.0), (1.0, 8));
        assert_eq!(run(Lens { at: 0.0, strength: 1.0, on: false }, 1.0), (0.0, 8));
    }

    #[test]
    fn a_calm_dock_zooms_in_more_steps_and_a_quick_one_in_fewer() {
        let steps = |pace| run(Lens { at: 0.0, strength: 0.0, on: true }, pace);
        assert_eq!(steps(1.5).0, 1.0);
        assert!(steps(1.5).1 > 8 && steps(0.6).1 < 8, "{:?} {:?}", steps(1.5), steps(0.6));
    }
}
