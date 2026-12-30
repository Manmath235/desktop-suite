//! How the robot gets up, sits down and walks. The compositor moves a few
//! still pictures for this: nothing is drawn or computed here meanwhile, and
//! all of it ends by itself.

use windows::Foundation::Numerics::Vector3;
use windows::Foundation::TimeSpan;
use windows::UI::Composition::{CompositionEasingFunction, ContainerVisual, SpriteVisual, Visual};
use windows::core::{HSTRING, Interface, Result};

use super::PICTURE;
use crate::render::device::RenderDevice;

/// Getting up, and sitting down again.
pub const RISE_MS: u32 = 780;
pub const SIT_MS: u32 = 640;
/// One step of its walk.
pub const STEP_MS: u32 = 330;

/// How a value gets to the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ease {
    Even,
    /// Slow at both ends.
    Soft,
    /// Slow at the start, or at the end.
    In,
    Out,
}

/// Values at parts of the time (0 to 1), and how each is come to.
type Keys = Vec<(f32, f32, Ease)>;

fn turned(keys: &[(f32, f32, Ease)]) -> Keys {
    let back = |e| match e {
        Ease::In => Ease::Out,
        Ease::Out => Ease::In,
        e => e,
    };
    (0..keys.len()).rev().map(|i| (1.0 - keys[i].0, keys[i].1, keys.get(i + 1).map_or(Ease::Even, |k| back(k.2)))).collect()
}

fn play(dev: &RenderDevice, v: &Visual, what: &str, ms: u32, keys: &[(f32, f32, Ease)]) -> Result<()> {
    let c = &dev.compositor;
    let bezier = |a: f32, b: f32| -> Result<CompositionEasingFunction> {
        use windows::Foundation::Numerics::Vector2;
        c.CreateCubicBezierEasingFunction(Vector2 { x: a, y: 0.0 }, Vector2 { x: b, y: 1.0 })?.cast()
    };
    let a = c.CreateScalarKeyFrameAnimation()?;
    for (at, value, ease) in keys {
        let ease = match ease {
            Ease::Even => c.CreateLinearEasingFunction()?.cast()?,
            Ease::Soft => bezier(0.4, 0.6)?,
            Ease::In => bezier(0.5, 1.0)?,
            Ease::Out => bezier(0.0, 0.5)?,
        };
        a.InsertKeyFrameWithEasingFunction(at.clamp(0.0, 1.0), *value, &ease)?;
    }
    a.SetDuration(TimeSpan { duration: i64::from(ms.max(1)) * 10_000 })?;
    v.StartAnimation(&HSTRING::from(what), &a)
}

fn group(dev: &RenderDevice, parts: &[&Visual]) -> Result<ContainerVisual> {
    let g = dev.compositor.CreateContainerVisual()?;
    for p in parts {
        g.Children()?.InsertAtTop(*p)?;
    }
    Ok(g)
}

// ---- getting up ----

/// The picture at the desk is nearer than the one beside it: by how much, and
/// where its corner is in the other one (in the pictures' units).
const NEARER: f32 = 1.25;
const CORNER: (f32, f32) = (95.0, 30.0);
/// Its head at the desk, seen from as far as the standing one.
pub const SITS_AT: (f32, f32) = (273.0, 132.0);
/// How high the head is once it stands.
const HEAD: f32 = 92.0;
/// When that is done (part of the time).
const ZOOMED: f32 = 0.42;

/// At its desk, the desk beside it, and it as it will stand.
pub struct Cast {
    pub sits: SpriteVisual,
    pub desk: SpriteVisual,
    pub stands: SpriteVisual,
    /// Where the head is once it stands (in the pictures' units).
    pub head: f32,
}

/// It gets up and comes out from behind its desk, or goes back (`down`).
/// `unit`: px of one of the pictures' own; `left`: it looks to the left.
pub fn rise(dev: &RenderDevice, cast: &Cast, unit: f32, left: bool, down: bool) -> Result<ContainerVisual> {
    let (sits, desk, stands): (Visual, Visual, Visual) = (cast.sits.cast()?, cast.desk.cast()?, cast.stands.cast()?);
    // It stands behind the desk until it comes out.
    let scene = group(dev, &[&stands, &desk])?;
    let stage = group(dev, &[&scene.cast()?, &sits])?;
    for v in [&sits, &desk, &stands, &scene.cast()?] {
        v.SetCenterPoint(Vector3::default())?;
    }
    let far = 1.0 / NEARER;
    let corner = if left { PICTURE.0 * (1.0 - far) - CORNER.0 } else { CORNER.0 };
    let aside = (SITS_AT.0 - cast.head) * if left { -1.0 } else { 1.0 };
    let low = SITS_AT.1 - HEAD;
    let (ms, way): (u32, fn(&[(f32, f32, Ease)]) -> Keys) = if down { (SIT_MS, turned) } else { (RISE_MS, |k| k.to_vec()) };
    let go = |v: &Visual, what: &str, keys: &[(f32, f32, Ease)]| play(dev, v, what, ms, &way(keys));
    // Steps back from it: both pictures alike, so that one can become the other.
    let zoom = |v: &Visual, from: f32, to: f32| -> Result<()> {
        for what in ["Scale.X", "Scale.Y"] {
            go(v, what, &[(0.0, from, Ease::Even), (ZOOMED, to, Ease::Soft), (1.0, to, Ease::Even)])?;
        }
        Ok(())
    };
    let slide = |v: &Visual, what: &str, from: f32, to: f32| go(v, what, &[(0.0, from * unit, Ease::Even), (ZOOMED, to * unit, Ease::Soft), (1.0, to * unit, Ease::Even)]);
    let scene: Visual = scene.cast()?;
    zoom(&sits, 1.0, far)?;
    slide(&sits, "Offset.X", 0.0, corner)?;
    slide(&sits, "Offset.Y", 0.0, CORNER.1)?;
    zoom(&scene, NEARER, 1.0)?;
    slide(&scene, "Offset.X", -corner * NEARER, 0.0)?;
    slide(&scene, "Offset.Y", -CORNER.1 * NEARER, 0.0)?;
    // The new picture is all there before the old one goes: never seen through.
    for v in [&desk, &stands] {
        go(v, "Opacity", &[(0.0, 0.0, Ease::Even), (0.12, 0.0, Ease::Even), (0.2, 1.0, Ease::Even), (1.0, 1.0, Ease::Even)])?;
    }
    go(&sits, "Opacity", &[(0.0, 1.0, Ease::Even), (0.2, 1.0, Ease::Even), (0.3, 0.0, Ease::Even), (1.0, 0.0, Ease::Even)])?;
    // Up, a little too far, and two light steps to the side.
    let y = [(0.0, low, Ease::Even), (0.24, low, Ease::Even), (0.6, -6.0, Ease::Soft), (0.72, 0.0, Ease::Soft), (0.82, -5.0, Ease::Out), (0.92, 0.0, Ease::In), (1.0, 0.0, Ease::Even)];
    go(&stands, "Offset.Y", &y.map(|(t, v, e)| (t, v * unit, e)))?;
    go(&stands, "Offset.X", &[(0.0, aside * unit, Ease::Even), (0.3, aside * unit, Ease::Even), (0.94, 0.0, Ease::Soft), (1.0, 0.0, Ease::Even)])?;
    Ok(stage)
}

// ---- walking ----

/// Where its limbs turn, in the walking figure's picture.
const SHOULDER: (f32, f32) = (77.0, 175.0);
const ELBOW: (f32, f32) = (78.0, 211.0);
const HIP: (f32, f32) = (80.0, 246.0);
const KNEE: (f32, f32) = (80.0, 270.0);
/// The middle of the figure in its picture.
pub const MIDDLE: f32 = 80.0;
const LEG: f32 = PICTURE.1 - HIP.1;
/// How far (degrees) legs and arms swing to each side, and a knee bends.
const STRIDE: f32 = 22.0;
const SWING: f32 = 28.0;
const BEND: f32 = 40.0;

/// How far a whole step takes it.
fn step_length() -> f32 {
    2.0 * LEG * STRIDE.to_radians().sin()
}

/// How many steps fit into `room` (the pictures' units), and how far they
/// go: the first and the last are half ones, from standing and to it.
pub fn steps_in(room: f32) -> (u32, f32) {
    let whole = (room / step_length()).floor().max(1.0);
    (whole as u32 + 1, whole * step_length())
}

/// What moves how on a walk of `steps`: a forward swing is a positive angle.
struct Gait {
    /// The near leg and the far one, hip and knee.
    legs: [(Keys, Keys); 2],
    /// The near arm and the far one, shoulder and elbow.
    arms: [(Keys, Keys); 2],
    /// How deep it is while the legs are apart.
    drop: Keys,
    /// How far it has come (0 to 1).
    way: Keys,
}

fn gait(steps: u32) -> Gait {
    let n = steps.max(2);
    let at = |i: f32| i / n as f32;
    // Legs together at both ends, else one in front: the near one at first.
    let front = |i: u32| if i == 0 || i == n { 0.0 } else if i % 2 == 0 { 1.0 } else { -1.0 };
    let leg = |side: f32| {
        // The near leg carries on even steps: at an even pace, or it would slip.
        let carries = |i: u32| (i % 2 == 0) == (side > 0.0);
        let hip = (0..=n).map(|i| (at(i as f32), side * front(i) * STRIDE, if i > 0 && carries(i - 1) { Ease::Even } else { Ease::Soft })).collect();
        let mut knee: Keys = vec![(0.0, 0.0, Ease::Even)];
        for i in (0..n).filter(|i| !carries(*i)) {
            let i = i as f32;
            knee.extend([(at(i + 0.02), 0.0, Ease::Even), (at(i + 0.42), BEND, Ease::Soft), (at(i + 0.94), 0.0, Ease::Soft)]);
        }
        knee.push((1.0, 0.0, Ease::Even));
        (hip, knee)
    };
    // An arm goes with the other side's leg, the elbow bent in front.
    let arm = |side: f32| {
        let shoulder = (0..=n).map(|i| (at(i as f32), -side * front(i) * SWING, Ease::Soft)).collect();
        let elbow = (0..=n).map(|i| (at(i as f32), if front(i) == 0.0 { 0.0 } else { 20.0 - 14.0 * side * front(i) }, Ease::Soft)).collect();
        (shoulder, elbow)
    };
    let low = LEG * (1.0 - STRIDE.to_radians().cos());
    let mut drop: Keys = Vec::new();
    let mut way: Keys = Vec::new();
    for i in 0..=n {
        drop.push((at(i as f32), low * front(i).abs(), Ease::Soft));
        if i < n {
            drop.push((at(i as f32 + 0.5), 0.0, Ease::Soft));
        }
        let come = if i == 0 { 0.0 } else if i == n { 1.0 } else { (i as f32 - 0.5) / (n - 1) as f32 };
        way.push((at(i as f32), come, if i == 1 { Ease::In } else if i == n { Ease::Out } else { Ease::Even }));
    }
    Gait { legs: [leg(1.0), leg(-1.0)], arms: [arm(1.0), arm(-1.0)], drop, way }
}

/// The upper and the lower part of an arm or a leg.
pub type Limb = (SpriteVisual, SpriteVisual);

/// The walking figure, put together from its limbs.
pub struct Rig {
    /// Moves along; `figure` within it turns round and goes up and down.
    pub all: ContainerVisual,
    figure: ContainerVisual,
    trunk: Visual,
    legs: [(Visual, Visual); 2],
    arms: [(Visual, Visual); 2],
}

impl Rig {
    /// `legs` and `arms`: the near one and the far one. `unit`: px of one of
    /// the pictures' own.
    pub fn new(dev: &RenderDevice, trunk: &SpriteVisual, legs: [Limb; 2], arms: [Limb; 2], unit: f32) -> Result<Rig> {
        let pivot = |p: (f32, f32)| Vector3 { x: p.0 * unit, y: p.1 * unit, z: 0.0 };
        let limb = |(upper, lower): &Limb, first: (f32, f32), second: (f32, f32)| -> Result<(Visual, Visual)> {
            let lower: Visual = lower.cast()?;
            lower.SetCenterPoint(pivot(second))?;
            let whole: Visual = group(dev, &[&lower, &upper.cast()?])?.cast()?;
            whole.SetCenterPoint(pivot(first))?;
            Ok((whole, lower))
        };
        let legs = [limb(&legs[0], HIP, KNEE)?, limb(&legs[1], HIP, KNEE)?];
        let arms = [limb(&arms[0], SHOULDER, ELBOW)?, limb(&arms[1], SHOULDER, ELBOW)?];
        let trunk: Visual = trunk.cast()?;
        trunk.SetCenterPoint(pivot(HIP))?;
        let figure = group(dev, &[&arms[1].0, &legs[1].0, &legs[0].0, &trunk, &arms[0].0])?;
        figure.SetCenterPoint(pivot((MIDDLE, 0.0)))?;
        let all = group(dev, &[&figure.cast()?])?;
        Ok(Rig { all, figure, trunk, legs, arms })
    }

    /// Walks `steps` from `from` to `to` (px), looking to the left or not.
    pub fn walk(&self, dev: &RenderDevice, steps: u32, (from, to): (f32, f32), left: bool, unit: f32) -> Result<()> {
        let (g, ms) = (gait(steps), steps * STEP_MS);
        self.figure.SetScale(Vector3 { x: if left { -1.0 } else { 1.0 }, y: 1.0, z: 1.0 })?;
        let turn = |v: &Visual, keys: &Keys, by: f32| play(dev, v, "RotationAngleInDegrees", ms, &keys.iter().map(|(t, a, e)| (*t, a * by, *e)).collect::<Keys>());
        for ((hip, knee), (h, k)) in self.legs.iter().zip(&g.legs) {
            turn(hip, h, -1.0)?;
            turn(knee, k, 1.0)?;
        }
        for ((shoulder, elbow), (s, e)) in self.arms.iter().zip(&g.arms) {
            turn(shoulder, s, -1.0)?;
            turn(elbow, e, -1.0)?;
        }
        // It leans into its steps, the most between two of them.
        turn(&self.trunk, &g.drop.iter().map(|(t, d, e)| (*t, if *t <= 0.0 || *t >= 1.0 { 0.0 } else { 2.2 - 0.3 * d }, *e)).collect(), 1.0)?;
        play(dev, &self.figure.cast()?, "Offset.Y", ms, &g.drop.iter().map(|(t, d, e)| (*t, d * unit, *e)).collect::<Keys>())?;
        play(dev, &self.all.cast()?, "Offset.X", ms, &g.way.iter().map(|(t, w, e)| (*t, from + (to - from) * w, *e)).collect::<Keys>())
    }
}

/// `v` comes or goes, softly; what goes stays until the other one is there.
pub fn fade(dev: &RenderDevice, v: &Visual, seen: bool) -> Result<()> {
    let (from, to, middle) = if seen { (0.0, 1.0, 1.0) } else { (1.0, 0.0, 1.0) };
    play(dev, v, "Opacity", 200, &[(0.0, from, Ease::Even), (0.5, middle, Ease::Even), (1.0, to, Ease::Even)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(keys: &Keys, t: f32) -> f32 {
        let i = keys.iter().position(|k| k.0 >= t - 1e-6).unwrap_or(keys.len() - 1).max(1);
        let ((a, from, _), (b, to, _)) = (keys[i - 1], keys[i]);
        from + (to - from) * ((t - a) / (b - a)).clamp(0.0, 1.0)
    }

    #[test]
    fn sitting_down_is_getting_up_backwards() {
        let up = [(0.0, 1.0, Ease::Even), (0.25, 5.0, Ease::In), (1.0, 9.0, Ease::Soft)];
        assert_eq!(turned(&up), [(0.0, 9.0, Ease::Even), (0.75, 5.0, Ease::Soft), (1.0, 1.0, Ease::Out)]);
        assert_eq!(turned(&turned(&up)), up);
    }

    #[test]
    fn it_begins_and_ends_its_walk_standing_still() {
        for steps in [2, 3, 12, 13] {
            let g = gait(steps);
            for keys in g.legs.iter().chain(&g.arms).flat_map(|(a, b)| [a, b]).chain([&g.drop]) {
                assert_eq!((keys[0].0, keys[0].1), (0.0, 0.0), "{steps}");
                assert_eq!((keys.last().unwrap().0, keys.last().unwrap().1), (1.0, 0.0), "{steps}");
                assert!(keys.windows(2).all(|k| k[0].0 < k[1].0), "{steps}: in the order of time, {keys:?}");
            }
            assert_eq!((g.way[0].1, g.way.last().unwrap().1), (0.0, 1.0));
        }
    }

    #[test]
    fn a_foot_on_the_ground_doesnt_slip() {
        let (steps, far) = steps_in(600.0);
        let g = gait(steps);
        assert!(far <= 600.0 && far > 600.0 - step_length());
        for i in 1..steps - 1 {
            // The leg that carries: from the front to the back during a step.
            let leg = &g.legs[(i % 2) as usize].0;
            let foot = |t: f32| value(&g.way, t) * far + LEG * value(leg, t).to_radians().sin();
            let (a, b) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
            assert!((foot(a) - foot(b)).abs() < 0.5, "step {i}: from {} to {}", foot(a), foot(b));
            assert!((foot(a) - foot((a + b) / 2.0)).abs() < 1.5);
        }
    }

    #[test]
    fn arms_swing_against_the_legs() {
        let g = gait(12);
        for i in 1..12 {
            let t = i as f32 / 12.0;
            assert!(value(&g.legs[0].0, t) * value(&g.arms[0].0, t) < 0.0);
            assert!(value(&g.legs[0].0, t) * value(&g.legs[1].0, t) < 0.0);
            assert!(value(&g.arms[0].0, t) * value(&g.arms[1].0, t) < 0.0);
        }
    }
}
