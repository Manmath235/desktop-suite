//! The pet's picture, drawn from shapes: a small fox, Santa, or one of four
//! round creatures. All of it is original; there are no image files.

mod santa;
mod side;

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use windows::Foundation::Numerics::{Matrix3x2, Vector2};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_CAP_STYLE_ROUND, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINE_JOIN_ROUND, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_STROKE_STYLE_PROPERTIES,
    ID2D1Brush, ID2D1DeviceContext, ID2D1GradientStopCollection, ID2D1PathGeometry, ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::core::Interface;

use super::mind::Pose;
use crate::config::{PetLook, Rgba};

/// The side of its square drawing (DIP, at 100%).
pub const SIDE: f32 = 176.0;
/// Where it stands in there.
pub const FOOT: (f32, f32) = (88.0, 142.0);
/// The body's radius.
pub const BODY: f32 = 33.0;

const GOLD: Rgba = Rgba(0xFF, 0xD9, 0x7A, 0xFF);
const GREEN: Rgba = Rgba(0x5F, 0xE0, 0x8A, 0xFF);
const AMBER: Rgba = Rgba(0xFF, 0xB6, 0x4A, 0xFF);
const WHITE: Rgba = Rgba(0xFF, 0xFF, 0xFF, 0xFF);
/// How far the walking fox turns its head: both eyes and
/// the cheeks stay in sight.
const SIDE_ON: f32 = 0.58;
/// How far the dark rim reaches past the body, so that it stands out on a
/// light desktop as well as on a dark one.
const RIM: f32 = 1.8;

/// An appearance's colours: lit side, middle, shaded side, face, extra.
struct Colours {
    light: Rgba,
    mid: Rgba,
    deep: Rgba,
    face: Rgba,
    extra: Rgba,
}

fn colours(look: PetLook) -> Colours {
    let c = |light, mid, deep, face, extra| Colours { light, mid, deep, face, extra };
    match look {
        PetLook::Fox => c(Rgba(0xFF, 0xB0, 0x4C, 0xFF), Rgba(0xFF, 0x8A, 0x24, 0xFF), Rgba(0xDB, 0x54, 0x0E, 0xFF), Rgba(0x38, 0x13, 0x0C, 0xFF), Rgba(0xFF, 0xEB, 0xCB, 0xFF)),
        PetLook::Santa => c(Rgba(0xFF, 0x3A, 0x3F, 0xFF), Rgba(0xE3, 0x10, 0x1C, 0xFF), Rgba(0xA8, 0x06, 0x12, 0xFF), Rgba(0x1C, 0x12, 0x14, 0xFF), WHITE),
        PetLook::Planet => c(Rgba(0xA4, 0x8B, 0xFF, 0xFF), Rgba(0x6A, 0x45, 0xF0, 0xFF), Rgba(0x3A, 0x1C, 0xB0, 0xFF), Rgba(0x1B, 0x0E, 0x4A, 0xFF), Rgba(0xFF, 0xD8, 0x4D, 0xFF)),
        PetLook::Comet => c(Rgba(0xFF, 0x9B, 0xE0, 0xFF), Rgba(0xF0, 0x37, 0x9F, 0xFF), Rgba(0xA0, 0x10, 0x6E, 0xFF), Rgba(0x3A, 0x06, 0x30, 0xFF), GOLD),
        PetLook::Cat => c(Rgba(0xFF, 0xC4, 0x6B, 0xFF), Rgba(0xFF, 0x8A, 0x1F, 0xFF), Rgba(0xC2, 0x4E, 0x00, 0xFF), Rgba(0x3A, 0x15, 0x00, 0xFF), Rgba(0xFF, 0xA3, 0xB8, 0xFF)),
        PetLook::Sprout => c(Rgba(0x8F, 0xEF, 0xA0, 0xFF), Rgba(0x22, 0xB4, 0x5A, 0xFF), Rgba(0x08, 0x70, 0x3A, 0xFF), Rgba(0x03, 0x2A, 0x18, 0xFF), Rgba(0x7B, 0xE0, 0x4A, 0xFF)),
    }
}

/// What changes with each frame besides the pose.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    /// Seconds; 0 when it holds still.
    pub time: f32,
    /// Where it looks, -1..=1 each way.
    pub gaze: (f32, f32),
    /// 0 closed ..= 1 open.
    pub blink: f32,
    /// Turned head over heels (degrees).
    pub turn: f32,
    pub gait: Gait,
}

/// How the fox and Santa walk. The other appearances waddle instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gait {
    /// 0 sits ..= 1 on its four legs.
    pub up: f32,
    /// 0 walks ..= 1 trots.
    pub run: f32,
    /// Which way it faces: -1 left ..= 1 right, through the front.
    pub facing: f32,
    /// Steps taken, in whole rounds of the four legs.
    pub phase: f32,
}

impl Default for Gait {
    fn default() -> Self {
        Gait { up: 0.0, run: 0.0, facing: -1.0, phase: 0.0 }
    }
}

impl Gait {
    /// How far a paw reaches to each side of its hip.
    fn reach(self) -> f32 {
        10.0 + 3.0 * self.run
    }

    /// The part of a round that a paw is on the ground.
    fn planted(self) -> f32 {
        0.62 - 0.12 * self.run
    }

    /// The way it covers in one round: as much as a planted paw goes back, so
    /// that no paw slides over the ground.
    pub fn round(self, look: PetLook) -> f32 {
        if look == PetLook::Santa {
            return santa::round(self.run);
        }
        2.0 * self.reach() / self.planted() * side::SIZE
    }

    /// A paw `later` in the round: how far ahead of its hip, and how high.
    fn paw(self, later: f32) -> (f32, f32) {
        let (at, planted) = ((self.phase + later).rem_euclid(1.0), self.planted());
        if at < planted {
            return (self.reach() * (1.0 - 2.0 * at / planted), 0.0);
        }
        let swing = (at - planted) / (1.0 - planted);
        (self.reach() * (2.0 * swing * swing * (3.0 - 2.0 * swing) - 1.0), (swing * PI).sin() * (4.5 + 1.5 * self.run))
    }
}

fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}

fn faded(c: Rgba, by: f32) -> Rgba {
    Rgba(c.0, c.1, c.2, (c.3 as f32 * by.clamp(0.0, 1.0)).round() as u8)
}

fn times(a: Matrix3x2, b: Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        m11: a.m11 * b.m11 + a.m12 * b.m21,
        m12: a.m11 * b.m12 + a.m12 * b.m22,
        m21: a.m21 * b.m11 + a.m22 * b.m21,
        m22: a.m21 * b.m12 + a.m22 * b.m22,
        m31: a.m31 * b.m11 + a.m32 * b.m21 + b.m31,
        m32: a.m31 * b.m12 + a.m32 * b.m22 + b.m32,
    }
}

fn shift(x: f32, y: f32) -> Matrix3x2 {
    Matrix3x2 { m11: 1.0, m22: 1.0, m31: x, m32: y, ..Default::default() }
}

/// Scaled and turned about its own origin, then put at `(x, y)`.
fn stand(sx: f32, sy: f32, degrees: f32, x: f32, y: f32) -> Matrix3x2 {
    let (s, c) = (degrees * PI / 180.0).sin_cos();
    Matrix3x2 { m11: sx * c, m12: sx * s, m21: -sy * s, m22: sy * c, m31: x, m32: y }
}

/// What is slow to make and the same in every frame. Belongs to one graphics
/// device.
#[derive(Default)]
pub struct Kit {
    stops: RefCell<HashMap<Vec<(u32, [u8; 4])>, ID2D1GradientStopCollection>>,
    round: OnceCell<ID2D1StrokeStyle>,
    solid: OnceCell<ID2D1SolidColorBrush>,
}

struct Ink<'a> {
    ctx: &'a ID2D1DeviceContext,
    kit: &'a Kit,
    base: Matrix3x2,
}

impl Ink<'_> {
    /// Draws with `m` before what was set.
    fn within(&self, m: Matrix3x2, f: impl FnOnce(&Ink)) {
        let inner = Ink { ctx: self.ctx, kit: self.kit, base: times(m, self.base) };
        unsafe {
            self.ctx.SetTransform(&inner.base);
            f(&inner);
            self.ctx.SetTransform(&self.base);
        }
    }

    fn colour(c: Rgba) -> D2D1_COLOR_F {
        D2D1_COLOR_F { r: c.0 as f32 / 255.0, g: c.1 as f32 / 255.0, b: c.2 as f32 / 255.0, a: c.3 as f32 / 255.0 }
    }

    fn plain(&self, c: Rgba) -> Option<ID2D1Brush> {
        if self.kit.solid.get().is_none() {
            let _ = self.kit.solid.set(unsafe { self.ctx.CreateSolidColorBrush(&Self::colour(c), None).ok()? });
        }
        let brush = self.kit.solid.get()?;
        unsafe { brush.SetColor(&Self::colour(c)) };
        brush.cast().ok()
    }

    /// Round shading: the light comes from `from` off the centre.
    fn shaded(&self, centre: (f32, f32), radius: f32, from: (f32, f32), stops: &[(f32, Rgba)], opacity: f32) -> Option<ID2D1Brush> {
        let stops = self.stops(stops)?;
        let how = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: v(centre.0, centre.1), gradientOriginOffset: v(from.0, from.1), radiusX: radius, radiusY: radius };
        unsafe {
            let brush = self.ctx.CreateRadialGradientBrush(&how, None, &stops).ok()?;
            brush.SetOpacity(opacity.clamp(0.0, 1.0));
            brush.cast().ok()
        }
    }

    fn stops(&self, stops: &[(f32, Rgba)]) -> Option<ID2D1GradientStopCollection> {
        let key: Vec<_> = stops.iter().map(|(at, c)| (at.to_bits(), [c.0, c.1, c.2, c.3])).collect();
        if let Some(made) = self.kit.stops.borrow().get(&key) {
            return Some(made.clone());
        }
        let stops: Vec<_> = stops.iter().map(|(position, c)| D2D1_GRADIENT_STOP { position: *position, color: Self::colour(*c) }).collect();
        let rt: &ID2D1RenderTarget = self.ctx;
        let made = unsafe { rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) }.ok()?;
        self.kit.stops.borrow_mut().insert(key, made.clone());
        Some(made)
    }

    fn oval(&self, x: f32, y: f32, rx: f32, ry: f32, brush: Option<ID2D1Brush>) {
        if let Some(b) = brush {
            unsafe { self.ctx.FillEllipse(&D2D1_ELLIPSE { point: v(x, y), radiusX: rx, radiusY: ry }, &b) }
        }
    }

    fn dot(&self, x: f32, y: f32, rx: f32, ry: f32, c: Rgba) {
        self.oval(x, y, rx, ry, self.plain(c));
    }

    fn shape(&self, closed: bool, from: (f32, f32), curves: &[[(f32, f32); 3]]) -> Option<ID2D1PathGeometry> {
        unsafe {
            let g = self.ctx.GetFactory().ok()?.CreatePathGeometry().ok()?;
            let sink = g.Open().ok()?;
            sink.BeginFigure(v(from.0, from.1), if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
            for [a, b, c] in curves {
                sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(a.0, a.1), point2: v(b.0, b.1), point3: v(c.0, c.1) });
            }
            sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            sink.Close().ok()?;
            Some(g)
        }
    }

    fn fill(&self, from: (f32, f32), curves: &[[(f32, f32); 3]], brush: Option<ID2D1Brush>) {
        if let (Some(g), Some(b)) = (self.shape(true, from, curves), brush) {
            unsafe { self.ctx.FillGeometry(&g, &b, None) }
        }
    }

    fn line(&self, from: (f32, f32), curves: &[[(f32, f32); 3]], width: f32, c: Rgba) {
        let (Some(g), Some(b)) = (self.shape(false, from, curves), self.plain(c)) else { return };
        if self.kit.round.get().is_none() {
            let how = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, ..Default::default() };
            if let Some(style) = unsafe { self.ctx.GetFactory().ok().and_then(|f| f.CreateStrokeStyle(&how, None).ok()) } {
                let _ = self.kit.round.set(style);
            }
        }
        unsafe { self.ctx.DrawGeometry(&g, &b, width, self.kit.round.get()) }
    }

    /// Straight lines through `pts`.
    fn corners(&self, pts: &[(f32, f32)], c: Rgba) {
        let straight: Vec<_> = pts[1..].iter().map(|p| [*p, *p, *p]).collect();
        self.fill(pts[0], &straight, self.plain(c));
    }

    /// A star with four soft points.
    fn sparkle(&self, x: f32, y: f32, r: f32, c: Rgba) {
        let curve = |to: (f32, f32)| [(x, y), (x, y), to];
        self.fill((x, y - r), &[curve((x + r, y)), curve((x, y + r)), curve((x - r, y)), curve((x, y - r))], self.plain(c));
        self.dot(x, y, r * 0.24, r * 0.24, c);
    }

    /// A star with five points, as a toy.
    fn star(&self, x: f32, y: f32, r: f32, turn: f32, c: Rgba) {
        let pts: Vec<_> = (0..=10)
            .map(|i| {
                let (a, r) = (turn + i as f32 * PI / 5.0 - PI / 2.0, if i % 2 == 0 { r } else { r * 0.5 });
                (x + a.cos() * r, y + a.sin() * r)
            })
            .collect();
        self.corners(&pts, c);
    }
}

/// Half of an ellipse as two curves, from the left end to the right one, over
/// the top (`up`) or under.
fn half(rx: f32, ry: f32, up: bool) -> ((f32, f32), [[(f32, f32); 3]; 2]) {
    const K: f32 = 0.5523;
    let y = if up { -ry } else { ry };
    ((-rx, 0.0), [[(-rx, y * K), (-rx * K, y), (0.0, y)], [(rx * K, y), (rx, y * K), (rx, 0.0)]])
}

/// Draws the pet in a square `SIDE` wide.
pub fn draw(ctx: &ID2D1DeviceContext, kit: &Kit, look: PetLook, pose: &Pose, m: &Moment) {
    let mut base = Matrix3x2::default();
    unsafe { ctx.GetTransform(&mut base) };
    let ink = Ink { ctx, kit, base };
    let c = colours(look);
    let t = m.time;

    // On the ground: smaller and fainter the higher it floats.
    let near = 1.0 - (pose.lift / 40.0).clamp(0.0, 0.75);
    let shade = Rgba(0x08, 0x0A, 0x1C, 90);
    let wide = 30.0 * near + 6.0;
    ink.within(stand(1.0, 0.22, 0.0, FOOT.0, FOOT.1 + 4.0), |i| i.oval(0.0, 0.0, wide, wide, i.shaded((0.0, 0.0), wide, (0.0, 0.0), &[(0.0, shade), (1.0, faded(shade, 0.0))], near)));
    let glow = if pose.bolt > 0.3 { GREEN } else if pose.alert > 0.3 { AMBER } else { c.mid };
    let r = BODY * (1.5 + 0.25 * pose.glow);
    let at = (FOOT.0, FOOT.1 - BODY - pose.lift);
    ink.oval(at.0, at.1, r, r, ink.shaded(at, r, (0.0, 0.0), &[(0.0, faded(glow, 0.5)), (0.55, faded(glow, 0.32)), (1.0, faded(glow, 0.0))], pose.glow));

    // Its own frame: the origin between its feet, up is negative.
    let body = stand(1.0 - pose.stretch * 0.6, 1.0 + pose.stretch, pose.lean, FOOT.0, FOOT.1 - pose.lift);
    let turned = times(times(shift(0.0, BODY), stand(1.0, 1.0, m.turn, 0.0, 0.0)), times(shift(0.0, -BODY), body));
    ink.within(turned, |i| {
        if look == PetLook::Santa {
            return santa::draw(i, pose, m);
        }
        if look == PetLook::Fox {
            return if side::shows(&m.gait) { side::draw(i, &c, pose, m) } else { fox(i, &c, pose, m) };
        }
        let top = -2.0 * BODY;
        let mid = -BODY;
        behind(i, look, &c, pose, t);
        feet(i, &c, pose, t);
        // The body: a chubby drop, lit from the upper left, with a dark rim.
        let body = [
            [(19.0, top), (33.0, -53.0), (35.0, -30.0)],
            [(37.0, -9.0), (22.0, 0.0), (0.0, 0.0)],
            [(-22.0, 0.0), (-37.0, -9.0), (-35.0, -30.0)],
            [(-33.0, -53.0), (-19.0, top), (0.0, top)],
        ];
        let shading = [(0.0, c.light), (0.45, c.mid), (1.0, c.deep)];
        i.line((0.0, top), &body, 2.0 * RIM, c.face);
        i.fill((0.0, top), &body, i.shaded((0.0, mid), 46.0, (-12.0, -14.0), &shading, 1.0));
        // The pale mask makes the eyes readable at the pet's small size.
        let mask = [
            [(7.0, -54.0), (28.0, -52.0), (28.5, -32.0)],
            [(29.0, -15.0), (14.0, -11.0), (0.0, -11.0)],
            [(-14.0, -11.0), (-29.0, -15.0), (-28.5, -32.0)],
            [(-28.0, -52.0), (-7.0, -54.0), (0.0, -46.0)],
        ];
        let cream = [(0.0, WHITE), (0.6, Rgba(0xFF, 0xF6, 0xE6, 0xFF)), (1.0, Rgba(0xF6, 0xDF, 0xC8, 0xFF))];
        i.fill((0.0, -46.0), &mask, i.shaded((0.0, -32.0), 34.0, (-6.0, -10.0), &cream, 1.0));
        face(i, &c, pose, m, look);
        hat(i, t, (1.0, -56.0), 0.88);
        before(i, look, &c, pose, t);
    });
    around(&ink, pose, t);
    if look == PetLook::Comet {
        // Its star floats beside its hat, clear of the face.
        let a = (t * 0.5).sin() * 0.4 - 0.8;
        let (x, y) = (FOOT.0 + 14.0 + a.cos() * 40.0, FOOT.1 - BODY - pose.lift - 40.0 + a.sin() * 7.0);
        ink.star(x, y, 8.5 + a.sin(), (t * 0.9).sin() * 0.4, c.extra);
    }
}

/// What is behind the body: the ring's far half, ears, tail, arms.
fn behind(i: &Ink, look: PetLook, c: &Colours, pose: &Pose, t: f32) {
    match look {
        PetLook::Planet => ring(i, c, t, true),
        PetLook::Cat => {
            let wag = (t * 0.9).sin() * 7.0;
            let tail = [[(46.0, -4.0), (54.0 + wag * 0.4, -24.0), (45.0 + wag, -40.0)]];
            i.line((20.0, -10.0), &tail, 8.0 + 2.0 * RIM, c.face);
            i.line((20.0, -10.0), &tail, 8.0, c.mid);
            // Ears lie down when it is sad.
            let droop = 14.0 * (-pose.smile).max(0.0);
            for side in [-1.0, 1.0] {
                i.within(stand(side, 1.0, side * (18.0 + droop), side * 28.0, -50.0), |i| {
                    let ear = [[(-9.0, -8.0), (-2.0, -19.0), (4.0, -22.0)], [(11.0, -16.0), (15.0, 2.0), (14.0, 12.0)], [(4.0, 6.0), (-4.0, 5.0), (-12.0, 6.0)]];
                    i.line((-12.0, 6.0), &ear, 2.0 * RIM, c.face);
                    i.fill((-12.0, 6.0), &ear, i.plain(c.mid));
                    i.fill((-5.0, 3.0), &[[(-3.0, -6.0), (0.0, -12.0), (4.0, -14.0)], [(8.0, -10.0), (10.0, 0.0), (9.0, 7.0)], [(4.0, 3.0), (-1.0, 3.0), (-5.0, 3.0)]], i.plain(c.extra));
                });
            }
        }
        PetLook::Fox | PetLook::Santa | PetLook::Comet | PetLook::Sprout => {}
    }
    // The ring is in the way of the planet's arms.
    if look != PetLook::Planet {
        for side in [-1.0, 1.0] {
            i.within(stand(1.0, 1.0, side * (-28.0 - 5.0 * pose.steps * (t * 9.0).sin()), side * 34.0, -20.0), |i| {
                i.dot(0.0, 0.0, 5.0 + RIM, 8.0 + RIM, c.face);
                i.dot(0.0, 0.0, 5.0, 8.0, c.mid);
            });
        }
    }
}

/// What is in front of the body: the ring's near half, a sprig on the hat.
fn before(i: &Ink, look: PetLook, c: &Colours, pose: &Pose, t: f32) {
    match look {
        PetLook::Planet => ring(i, c, t, false),
        PetLook::Sprout => {
            let sway = 20.0 + (t * 1.3).sin() * 5.0 + 8.0 * (-pose.smile).max(0.0);
            i.within(stand(0.8, 0.8, sway, 17.0, -50.0), |i| {
                for side in [-1.0, 1.0] {
                    let leaf = [[(side * 3.0, -25.0), (side * 15.0, -28.0), (side * 22.0, -24.0)], [(side * 19.0, -13.0), (side * 9.0, -7.0), (0.0, -12.0)]];
                    i.line((0.0, -12.0), &leaf, 2.0 * RIM, c.face);
                    i.fill((0.0, -12.0), &leaf, i.plain(if side < 0.0 { c.extra } else { c.mid }));
                }
            });
        }
        PetLook::Fox | PetLook::Santa | PetLook::Comet | PetLook::Cat => {}
    }
}

/// The right half of a shape, from the top to the bottom, with its mirror image.
fn whole(from: (f32, f32), right: &[[(f32, f32); 3]]) -> Vec<[(f32, f32); 3]> {
    let flip = |p: (f32, f32)| (-p.0, p.1);
    let mut all = right.to_vec();
    for n in (0..right.len()).rev() {
        let start = if n == 0 { from } else { right[n - 1][2] };
        all.push([flip(right[n][1]), flip(right[n][0]), flip(start)]);
    }
    all
}

/// The fox: it sits with its tail up beside it. It stands up and turns round
/// through the front; once it is on its way, `side` draws it.
fn fox(i: &Ink, c: &Colours, pose: &Pose, m: &Moment) {
    let (t, g) = (m.time, m.gait);
    let (w, f, run) = (g.up, g.facing, g.run);
    let mix = |sits: f32, stands: f32| sits + (stands - sits) * w;
    let wave = |later: f32| ((g.phase + later) * TAU).sin();
    // The body dips twice in a round, the head a little after it.
    let dip = |later: f32| w * (0.9 + 0.9 * run) * (2.0 * TAU * (g.phase + later)).cos();
    let (bob, body_x, head_x) = (dip(0.0), -f * 9.0 * w, f * 12.0 * w);
    let edge = Rgba(0x8A, 0x32, 0x08, 0xFF);
    let (brown, crease, cream) = (Rgba(0x5A, 0x24, 0x12, 0xFF), Rgba(0xC4, 0x48, 0x0A, 0xFF), c.extra);
    let fur = [(0.0, c.light), (0.5, c.mid), (1.0, c.deep)];
    // A thin edge under every part.
    let part = |i: &Ink, from: (f32, f32), curves: &[[(f32, f32); 3]], brush: Option<ID2D1Brush>| {
        i.line(from, curves, 2.4, edge);
        i.fill(from, curves, brush);
    };

    // The tail goes up when it sits, and swings behind it when it walks.
    let wag = mix((t * 0.9).sin() * 3.0 - 1.5, 24.0 + 7.0 * wave(0.0));
    let long = mix(1.0, 0.86);
    let hang = times(times(shift(-12.0, 6.0), stand(long, long, wag, 0.0, 0.0)), stand(if f.abs() < 0.02 { 0.02 } else { -f }, 1.0, 0.0, body_x - f * mix(12.0, 20.0), mix(-6.0, -25.0) - bob));
    // From the front it is hidden behind the body.
    i.within(hang, |i| {
        let tail = [[(22.0, 3.0), (47.0, 1.0), (50.0, -18.0)], [(52.0, -29.0), (46.0, -38.0), (52.0, -49.0)], [(41.0, -54.0), (27.0, -49.0), (25.0, -36.0)], [(24.0, -26.0), (20.0, -16.0), (12.0, -6.0)]];
        part(i, (12.0, -6.0), &tail, i.shaded((36.0, -26.0), 34.0, (-6.0, -12.0), &fur, 1.0));
        let tip = [
            [(41.0, -54.0), (27.0, -49.0), (25.3, -37.0)],
            [(28.0, -40.0), (30.0, -37.0), (31.5, -32.0)],
            [(34.0, -37.0), (37.0, -36.0), (39.0, -30.0)],
            [(41.0, -36.0), (45.0, -35.0), (48.8, -32.0)],
            [(48.4, -38.0), (48.6, -43.0), (52.0, -49.0)],
        ];
        i.fill((52.0, -49.0), &tip, i.plain(cream));
    });

    // Where it dances or hangs in the air, it treads on the spot.
    let tread = (t * 9.0).sin() * pose.steps * (1.0 - w);
    let leg = |i: &Ink, front: bool, near: bool| {
        let side = if near { 1.0 } else { -1.0 };
        // Walking, one paw follows another; trotting, two cross-wise at once.
        let later = match (front, near) {
            (false, true) => 0.0,
            (false, false) => 0.5,
            (true, true) => 0.25 + 0.25 * run,
            (true, false) => 0.75 + 0.25 * run,
        };
        let (ahead, high) = g.paw(later);
        let hip = body_x + f * if front { 15.0 } else { -15.0 } + side * 2.5;
        let (x, y) = (mix(side * if front { 7.7 } else { 19.0 }, hip + f * ahead), -3.6 - high * w - (side * tread).max(0.0) * 4.0);
        let (from, top) = (mix(side * if front { 7.5 } else { 17.0 }, hip), mix(if front { -14.0 } else { -10.0 }, -17.0 - bob));
        let far = !near && w > 0.5;
        if front || w > 0.02 {
            let bend = f * w * high;
            let limb = [[(from + bend * 0.5, top + 4.0), (x + bend * 0.6, y - 5.0), (x, y - 1.5)]];
            i.line((from, top), &limb, 11.8, faded(edge, w));
            let skin = if far { Rgba(0xC9, 0x50, 0x0A, 0xFF) } else { Rgba(0xEE, 0x6C, 0x14, 0xFF) };
            i.line((from, top), &limb, 9.4, if front { skin } else { faded(skin, w) });
        }
        let (rx, ry) = (mix(if front { 5.3 } else { 7.0 }, 5.4), mix(if front { 4.2 } else { 3.5 }, 3.9));
        i.dot(x + f * w, y, rx + 1.1, ry + 1.1, edge);
        i.dot(x + f * w, y, rx, ry, if far { Rgba(0x43, 0x19, 0x0B, 0xFF) } else { brown });
        if !far {
            i.dot(x + f * w - 1.0, y - 1.4, 2.6, 1.2, Rgba(0x7C, 0x3A, 0x20, 0xFF));
        }
    };
    let walks = w > 0.5;
    leg(i, false, false);
    leg(i, walks, !walks);
    let to = |sits: (f32, f32), stands: (f32, f32)| (mix(sits.0, stands.0), mix(sits.1, stands.1));
    let top = to((0.0, -34.0), (0.0, -37.0));
    let body = whole(top, &[
        [to((17.0, -34.0), (16.0, -37.0)), to((25.0, -20.0), (27.0, -34.0)), to((24.5, -9.0), (27.0, -23.0))],
        [to((24.0, -1.0), (27.0, -14.0)), to((14.0, -0.5), (16.0, -11.0)), to((0.0, -0.5), (0.0, -11.0))],
    ]);
    i.within(shift(body_x, -bob), |i| part(i, top, &body, i.shaded((0.0, -18.0 - 4.0 * w), 30.0, (-8.0, -10.0), &fur, 1.0)));
    let sits = 1.0 - 2.0 * w;
    if sits > 0.0 {
        for side in [-1.0, 1.0] {
            i.line((side * 13.0, -5.0), &[[(side * 11.5, -13.0), (side * 17.0, -17.0), (side * 21.5, -15.5)]], 1.3, faded(crease, 0.8 * sits));
        }
    }
    // Of the pairs, the far one is behind when it walks, the hind one when it sits.
    leg(i, !walks, walks);
    leg(i, true, true);
    if sits > 0.0 {
        let bib = whole((0.0, -28.0), &[[(7.0, -28.0), (14.0, -28.0), (14.0, -23.0)], [(14.0, -19.0), (12.0, -16.0), (9.5, -16.5)], [(8.5, -12.5), (5.5, -12.0), (4.2, -13.2)], [(3.0, -9.5), (1.0, -9.0), (0.0, -8.5)]]);
        i.fill((0.0, -28.0), &bib, i.plain(faded(cream, 1.0 - 4.0 * w)));
    }
    // The neck and the pale chest join the head to the body when it stands.
    let chest = ((w - 0.6) * 2.5).clamp(0.0, 1.0);
    if chest > 0.0 {
        let wide = f.abs().max(0.35) * if f < 0.0 { -1.0 } else { 1.0 };
        i.within(stand(wide, 1.0, 0.0, body_x, -bob), |i| {
            let front = [(34.0, -26.0), (30.0, -15.0), (22.0, -12.5)];
            let neck = [[(10.0, -46.0), (26.0, -46.0), (31.0, -34.0)], front, [(16.0, -11.0), (11.0, -15.0), (8.0, -20.0)], [(5.0, -26.0), (2.0, -32.0), (2.0, -38.0)]];
            i.fill((2.0, -38.0), &neck, i.plain(faded(Rgba(0xF5, 0x7A, 0x1E, 0xFF), chest)));
            i.line((31.0, -34.0), &[front], 1.3, faded(edge, chest));
            let ruff = [
                [(18.0, -36.0), (28.0, -36.0), (30.6, -32.0)],
                [(32.6, -25.0), (29.5, -16.0), (23.0, -13.2)],
                [(21.5, -14.0), (20.5, -15.5), (20.0, -17.0)],
                [(18.5, -16.0), (17.0, -17.0), (16.0, -20.5)],
                [(14.0, -20.5), (12.5, -23.0), (12.0, -32.0)],
            ];
            i.fill((12.0, -32.0), &ruff, i.plain(faded(cream, chest)));
        });
    }

    let size = mix(1.0, 0.94);
    let neck = times(shift(0.0, 20.0), stand(size, size, w * f * (2.0 + 1.6 * wave(0.0)), head_x, -20.0 - 5.0 * w - dip(-0.09)));
    i.within(neck, |i| {
        // Mirrored it must look at the other side as well.
        let flip = if f < 0.0 { -1.0 } else { 1.0 };
        let m = Moment { gaze: (m.gaze.0 * flip, m.gaze.1), ..*m };
        i.within(stand(flip, 1.0, 0.0, 0.0, 0.0), |i| fox_head(i, c, pose, &m));
        hat(i, t, (0.0, -64.0), 0.68);
    });
}

/// Every curve of a shape from the front, next to the same one from the side.
type Turning = [([(f32, f32); 3], [(f32, f32); 3])];

/// The shape of something that has turned `by` 0 (front) ..= 1 (side).
fn turned(curves: &Turning, by: f32) -> Vec<[(f32, f32); 3]> {
    let mix = |a: (f32, f32), b: (f32, f32)| (a.0 + (b.0 - a.0) * by, a.1 + (b.1 - a.1) * by);
    curves.iter().map(|(a, b)| [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])]).collect()
}

/// Its head looks where it goes: it is drawn turned to the right, and
/// mirrored on the way to the left.
fn fox_head(i: &Ink, c: &Colours, pose: &Pose, m: &Moment) {
    let edge = Rgba(0x8A, 0x32, 0x08, 0xFF);
    let (brown, cream) = (Rgba(0x5A, 0x24, 0x12, 0xFF), c.extra);
    let side_on = SIDE_ON * m.gait.up * m.gait.facing.abs();
    // The light stays on the left when the head is mirrored.
    let lit = if m.gait.facing < 0.0 { -1.0 } else { 1.0 };
    let mix = |front: f32, side: f32| front + (side - front) * side_on;
    let fur = [(0.0, c.light), (0.5, c.mid), (1.0, c.deep)];
    let part = |i: &Ink, from: (f32, f32), curves: &[[(f32, f32); 3]], brush: Option<ID2D1Brush>| {
        i.line(from, curves, 2.4, edge);
        i.fill(from, curves, brush);
    };
    // Ears lie down when it is sad.
    let droop = 22.0 * (-pose.smile).max(0.0);
    for side in [-1.0, 1.0] {
        let (x, wide) = if side < 0.0 { (mix(-21.0, -22.0), 1.0) } else { (mix(21.0, 17.0), mix(1.0, 0.72)) };
        i.within(stand(side * wide, 1.0, side * droop, x, -59.0), |i| {
            let ear = [[(-11.0, -10.0), (-2.0, -25.0), (7.0, -28.0)], [(14.0, -25.0), (15.0, -5.0), (10.0, 14.0)], [(3.0, 12.0), (-6.0, 8.0), (-12.0, 4.0)]];
            part(i, (-12.0, 4.0), &ear, i.plain(c.mid));
            let dark = [[(-3.0, -21.0), (2.0, -26.0), (7.0, -28.0)], [(12.4, -26.0), (14.2, -15.0), (13.0, -3.0)], [(11.0, -10.0), (8.0, -15.0), (4.0, -16.0)], [(1.0, -16.0), (-3.0, -12.0), (-6.6, -13.5)]];
            i.fill((-6.6, -13.5), &dark, i.plain(brown));
            let inner = [[(-5.0, -6.0), (0.0, -16.0), (5.5, -19.0)], [(10.0, -15.0), (10.5, -3.0), (7.0, 10.0)], [(3.0, 9.0), (-2.0, 7.0), (-6.0, 5.0)]];
            i.fill((-6.0, 5.0), &inner, i.plain(Rgba(0xFF, 0xD3, 0xB0, 0xFF)));
        });
    }
    // The muzzle and the cheek tufts are the same line in the head and the mask.
    let muzzle = [
        ([(36.0, -32.0), (35.5, -30.0), (37.0, -26.5)], [(50.0, -34.0), (49.0, -29.0), (44.0, -27.0)]),
        ([(29.0, -25.0), (22.0, -17.5), (0.0, -17.5)], [(34.0, -22.0), (20.0, -17.5), (2.0, -17.5)]),
        ([(-22.0, -17.5), (-29.0, -25.0), (-37.0, -26.5)], [(-14.0, -17.5), (-21.0, -22.0), (-27.0, -22.5)]),
        ([(-35.5, -30.0), (-36.0, -32.0), (-39.5, -33.5)], [(-26.0, -27.0), (-28.0, -29.0), (-32.0, -31.0)]),
    ];
    let head = [
        ([(17.0, -71.0), (28.0, -62.0), (31.0, -47.0)], [(14.0, -71.0), (23.0, -62.0), (26.0, -49.0)]),
        ([(32.0, -41.0), (36.0, -37.0), (39.5, -33.5)], [(29.0, -41.0), (39.0, -41.0), (47.0, -36.0)]),
        muzzle[0],
        muzzle[1],
        muzzle[2],
        muzzle[3],
        ([(-36.0, -37.0), (-32.0, -41.0), (-31.0, -47.0)], [(-31.0, -36.0), (-32.0, -41.0), (-32.0, -47.0)]),
        ([(-28.0, -62.0), (-17.0, -71.0), (0.0, -71.0)], [(-31.0, -62.0), (-18.0, -71.0), (-2.0, -71.0)]),
    ];
    part(i, (mix(0.0, -2.0), -71.0), &turned(&head, side_on), i.shaded((0.0, -46.0), 42.0, (-9.0 * lit, -15.0), &fur, 1.0));
    let cheeks = [
        ([(5.0, -39.0), (7.0, -34.0), (14.0, -33.0)], [(26.0, -41.0), (30.0, -40.0), (34.0, -39.0)]),
        ([(23.0, -31.5), (31.0, -37.0), (39.5, -33.5)], [(39.0, -39.0), (44.0, -38.0), (47.0, -36.0)]),
        muzzle[0],
        muzzle[1],
        muzzle[2],
        muzzle[3],
        ([(-31.0, -37.0), (-23.0, -31.5), (-14.0, -33.0)], [(-22.0, -30.0), (-12.0, -27.0), (-2.0, -29.0)]),
        ([(-7.0, -34.0), (-5.0, -39.0), (0.0, -39.0)], [(8.0, -31.0), (14.0, -38.0), (22.0, -40.0)]),
    ];
    let pale = [(0.0, Rgba(0xFF, 0xF8, 0xEA, 0xFF)), (0.6, cream), (1.0, Rgba(0xF5, 0xCF, 0xA2, 0xFF))];
    i.fill((mix(0.0, 22.0), mix(-39.0, -40.0)), &turned(&cheeks, side_on), i.shaded((mix(0.0, 12.0), -30.0), 40.0, (-4.0 * lit, -6.0), &pale, 1.0));
    let about = 1.0 - side_on;
    i.within(shift(m.gaze.0 * 1.6 * about, m.gaze.1 * 1.2 * about), |i| fox_face(i, c, pose, m, side_on));
}

fn fox_face(i: &Ink, c: &Colours, pose: &Pose, m: &Moment, side_on: f32) {
    let lit = if m.gait.facing < 0.0 { -1.0 } else { 1.0 };
    let mix = |front: f32, side: f32| front + (side - front) * side_on;
    let open = pose.eyes.clamp(0.0, 1.0) * m.blink;
    for side in [-1.0, 1.0] {
        // The far eye is narrower.
        let (x, wide) = if side < 0.0 { (mix(-14.0, 3.0), 1.0) } else { (mix(14.0, 22.3), mix(1.0, 0.56)) };
        i.within(stand(wide, 1.0, 0.0, x, -44.0), |i| {
            if open > 0.16 {
                i.dot(0.0, 0.0, 7.6, 8.4 * open, WHITE);
                let (px, py) = (mix(m.gaze.0 * 1.3 - side * 0.8, 1.7), mix(0.5 + m.gaze.1, 0.5) * open);
                i.dot(px, py, 5.7, 6.6 * open, c.face);
                i.dot(px + lit, py + 2.9 * open, 3.0, 2.2 * open, Rgba(0x8A, 0x3F, 0x2A, 0xFF));
                i.dot(px - 1.9 * lit, py - 2.9 * open, 2.3, 2.4 * open, WHITE);
                i.dot(px + 2.1 * lit, py + 2.1 * open, 0.9, 0.9 * open, WHITE);
                let lid = -3.5 * open;
                i.line((-7.6, lid), &[[(-6.0, lid - 6.3 * open), (6.0, lid - 6.3 * open), (7.6, lid)]], 2.0, c.face);
            } else {
                // Smiling eyes are arched up, sleeping ones hang down.
                let bend = 6.0 * (2.0 * pose.joy - 1.0);
                let at = 1.0 + bend * 0.2;
                i.line((-5.6, at), &[[(-3.0, at - bend), (3.0, at - bend), (5.6, at)]], 2.6, c.face);
            }
        });
        let (x, seen) = if side < 0.0 { (mix(-24.5, -9.0), 1.0) } else { (mix(24.5, 34.0), 1.0 - side_on) };
        i.dot(x, -32.5, 4.4, 2.6, faded(Rgba(0xFF, 0x7A, 0x6B, 0xFF), 0.85 * pose.blush * seen));
    }
    // It smiles with an open mouth, unless it sleeps.
    let gape = ((pose.smile - 0.4) * 8.0).clamp(0.0, 1.0).max(pose.mouth.min(1.2));
    let size = mix(1.0, 0.74);
    i.within(times(shift(0.0, 29.8), stand(size, size, 0.0, mix(0.0, 33.5), -29.8)), |i| {
        if gape > 0.12 {
            let low = -28.4 + 8.0 * gape;
            let jaw = whole((0.0, -28.4), &[[(2.0, -27.0), (4.0, -27.0), (5.6, -28.6)], [(5.4, -28.4 + 5.4 * gape), (3.0, low), (0.0, low)]]);
            i.fill((0.0, -28.4), &jaw, i.plain(Rgba(0x7E, 0x14, 0x20, 0xFF)));
            i.dot(0.0, low - 1.8 * gape, 2.9, 1.7 * gape, Rgba(0xFF, 0x7F, 0x7A, 0xFF));
        }
        // The lip hangs in two bows; sad ones bend down.
        let sag = if pose.smile < 0.0 { 3.5 * pose.smile } else { 3.4 };
        i.line((-7.0, -29.8), &[[(-5.4, -29.8 + sag), (-1.4, -29.8 + sag), (0.0, -29.4)], [(1.4, -29.8 + sag), (5.4, -29.8 + sag), (7.0, -29.8)]], 1.7, c.face);
    });
    i.within(shift(mix(0.0, 45.5), mix(0.0, -1.2)), |i| {
        let nose = whole((0.0, -36.4), &[[(3.0, -36.4), (4.8, -35.4), (4.4, -33.6)], [(3.8, -31.4), (1.4, -30.4), (0.0, -30.4)]]);
        i.fill((0.0, -36.4), &nose, i.plain(c.face));
        i.dot(-1.2 * lit, -34.9, 1.4, 0.7, Rgba(0xA8, 0x6A, 0x5C, 0xFF));
    });
}

/// A Christmas hat. Its tip hangs to the left: the signs for the charger, a
/// waiting agent and sleep are on the right.
fn hat(i: &Ink, t: f32, at: (f32, f32), size: f32) {
    let edge = Rgba(0x5A, 0x06, 0x16, 0xFF);
    let (rim, fur) = (Rgba(0x8E, 0x9B, 0xBB, 0xFF), Rgba(0xDC, 0xE4, 0xF3, 0xFF));
    i.within(stand(size, size, -6.0 + (t * 1.1).sin() * 1.5, at.0, at.1), |i| {
        let from = (-25.0, 1.0);
        let cone = [
            [(-26.0, -10.0), (-24.0, -18.0), (-20.0, -24.0)],
            [(-25.0, -27.0), (-31.0, -24.0), (-35.0, -15.0)],
            [(-41.0, -27.0), (-28.0, -41.0), (-10.0, -40.0)],
            [(12.0, -39.0), (26.0, -20.0), (26.0, 1.0)],
            [(9.0, 7.0), (-9.0, 7.0), (-25.0, 1.0)],
        ];
        i.line(from, &cone, 2.0 * RIM, edge);
        let red = [(0.0, Rgba(0xFF, 0x5E, 0x62, 0xFF)), (0.5, Rgba(0xE3, 0x18, 0x2F, 0xFF)), (1.0, Rgba(0xA0, 0x0A, 0x22, 0xFF))];
        i.fill(from, &cone, i.shaded((-2.0, -16.0), 36.0, (2.0, -14.0), &red, 1.0));
        // A fold where the tip hangs over, and a soft light.
        i.line((-20.0, -24.0), &[[(-15.0, -29.0), (-9.0, -30.0), (-4.0, -28.0)]], 1.8, faded(Rgba(0x8E, 0x0A, 0x20, 0xFF), 0.8));
        i.line((2.0, -33.0), &[[(10.0, -29.0), (15.0, -23.0), (17.0, -16.0)]], 3.0, faded(Rgba(0xFF, 0x9A, 0x98, 0xFF), 0.75));
        // Fur: tufts in a row, all of a layer before the next one.
        let tufts = [(-25.0, -0.5, 5.6), (-17.0, 2.0, 6.4), (-8.5, 3.6, 6.8), (0.0, 4.0, 7.0), (8.5, 3.6, 6.8), (17.0, 2.0, 6.4), (25.0, -0.5, 5.6)];
        tufts.iter().for_each(|&(x, y, r)| i.dot(x, y + 0.6, r + 1.2, r + 1.2, rim));
        tufts.iter().for_each(|&(x, y, r)| i.dot(x, y, r, r, fur));
        tufts.iter().for_each(|&(x, y, r)| i.dot(x - 0.5, y - 1.1, r * 0.82, r * 0.8, WHITE));
        i.dot(-36.0, -11.5, 8.4, 8.4, rim);
        i.dot(-36.0, -12.0, 7.2, 7.2, fur);
        i.dot(-36.7, -13.1, 5.7, 5.6, WHITE);
    });
}

fn ring(i: &Ink, c: &Colours, t: f32, far: bool) {
    let (from, curves) = half(BODY * 1.48, BODY * 0.30, far);
    // Low enough to pass under the mouth.
    i.within(stand(1.0, 1.0, -9.0 + (t * 0.8).sin() * 2.5, 0.0, -BODY * 0.60), |i| {
        i.line(from, &curves, 3.4 + 1.7 * RIM, c.face);
        i.line(from, &curves, 3.4, if far { Rgba(0xD9, 0xA9, 0x2A, 0xFF) } else { c.extra });
    });
}

fn feet(i: &Ink, c: &Colours, pose: &Pose, t: f32) {
    let step = (t * 9.0).sin() * pose.steps;
    for (side, step) in [(-1.0, step), (1.0, -step)] {
        i.within(stand(1.0, 1.0, step * 16.0, side * 13.0, -2.5 - step.max(0.0) * 4.0), |i| {
            i.dot(0.0, 0.0, 9.0 + RIM, 5.6 + RIM, c.face);
            i.dot(0.0, 0.0, 9.0, 5.6, c.deep);
            i.dot(-0.8, -1.2, 6.6, 3.6, c.mid);
        });
    }
}

fn face(i: &Ink, c: &Colours, pose: &Pose, m: &Moment, look: PetLook) {
    let (gx, gy) = (m.gaze.0 * 3.4, m.gaze.1 * 2.6);
    let y = -32.0 + gy;
    let open = pose.eyes.clamp(0.0, 1.0) * m.blink;
    for side in [-1.0, 1.0] {
        let x = side * 12.5 + gx;
        if open > 0.16 {
            let ry = 7.0 * open;
            i.dot(x, y, 5.3, ry, c.face);
            i.dot(x - 1.6 + m.gaze.0 * 0.6, y - ry * 0.42, 2.2, 2.4 * open, WHITE);
            i.dot(x + 1.8 + m.gaze.0 * 0.6, y + ry * 0.45, 1.1, 1.1 * open, WHITE);
        } else {
            // Smiling eyes are arched up, sleeping ones hang down.
            let bend = 5.4 * (2.0 * pose.joy - 1.0);
            let at = y + bend * 0.35;
            i.line((x - 5.2, at), &[[(x - 2.6, at - bend), (x + 2.6, at - bend), (x + 5.2, at)]], 2.6, c.face);
        }
        let cheek = Rgba(0xFF, 0x86, 0xA8, 0xFF);
        i.dot(side * 20.5 + gx * 0.5, y + 9.0, 4.6, 2.9, faded(cheek, 0.85 * pose.blush));
    }
    let (mx, my) = (gx, y + 7.5);
    if look == PetLook::Cat {
        i.dot(mx, my - 2.2, 2.2, 1.5, Rgba(0xF2, 0x66, 0x8A, 0xFF));
    }
    if pose.mouth > 0.12 {
        let (w, h) = (3.2 + 1.6 * pose.smile.max(0.0), 6.5 * pose.mouth);
        i.dot(mx, my + h * 0.4, w, h, c.face);
        i.dot(mx, my + h * 0.9, w * 0.62, h * 0.42, Rgba(0xF2, 0x7C, 0x96, 0xFF));
    } else if look == PetLook::Cat && pose.smile > 0.0 {
        let d = 3.4 * pose.smile;
        i.line((mx - 6.0, my), &[[(mx - 5.0, my + d), (mx - 1.0, my + d), (mx, my)], [(mx + 1.0, my + d), (mx + 5.0, my + d), (mx + 6.0, my)]], 2.0, c.face);
    } else {
        let d = 5.0 * pose.smile;
        i.line((mx - 5.0, my - d * 0.2), &[[(mx - 2.5, my + d), (mx + 2.5, my + d), (mx + 5.0, my - d * 0.2)]], 2.2, c.face);
    }
}

/// Signs around it: sparkles, sleep, the charger, an agent that waits.
fn around(i: &Ink, pose: &Pose, t: f32) {
    let head = (FOOT.0, FOOT.1 - 2.0 * BODY - pose.lift);
    if pose.sparkle > 0.03 {
        for n in 0..6 {
            let phase = n as f32 / 6.0;
            let beat = (t * 1.6 + phase * 3.0).fract();
            let a = PI + (0.08 + phase * 1.01) * PI;
            let far = 45.0 + 12.0 * beat;
            let size = (beat * PI).sin() * (5.0 + 3.0 * ((n * 7 % 3) as f32));
            i.sparkle(head.0 + a.cos() * far, head.1 + BODY + a.sin() * far, size * pose.sparkle, faded(GOLD, pose.sparkle));
        }
    }
    if pose.hearts > 0.03 {
        for n in 0..4 {
            let go = (t * 0.55 + n as f32 * 0.27).fract();
            let side = if n % 2 == 0 { 1.0 } else { -1.0 };
            let s = (3.4 + (n % 3) as f32 * 1.3) * (go * 5.0).min(1.0);
            let (x, y) = (head.0 + side * (22.0 + 16.0 * go + 4.0 * (go * 7.0).sin()), head.1 + 22.0 - 48.0 * go);
            let c = faded(Rgba(0xFF, 0x7A, 0xA2, 0xFF), pose.hearts * ((1.0 - go) * 2.2).min(1.0));
            i.fill((x, y + 1.6 * s), &[[(x - 2.6 * s, y - 0.2 * s), (x - 1.3 * s, y - 2.0 * s), (x, y - 0.6 * s)], [(x + 1.3 * s, y - 2.0 * s), (x + 2.6 * s, y - 0.2 * s), (x, y + 1.6 * s)]], i.plain(c));
        }
    }
    if pose.notes > 0.03 {
        for n in 0..3 {
            let go = (t * 0.5 + n as f32 / 3.0).fract();
            let side = if n % 2 == 0 { 1.0 } else { -1.0 };
            let (x, y) = (head.0 + side * (30.0 + 12.0 * go), head.1 + 20.0 - 40.0 * go + (go * 9.0).sin() * 2.0);
            let c = faded([GOLD, Rgba(0x8F, 0xD0, 0xFF, 0xFF), Rgba(0xFF, 0x9D, 0xC4, 0xFF)][n], pose.notes * (go * PI).sin());
            i.dot(x, y, 3.8, 3.0, c);
            i.line((x + 3.0, y - 0.5), &[[(x + 3.0, y - 5.0), (x + 3.0, y - 9.0), (x + 3.0, y - 12.0)], [(x + 4.0, y - 9.0), (x + 8.0, y - 9.0), (x + 8.0, y - 5.0)]], 2.0, c);
        }
    }
    if pose.zzz > 0.03 {
        for n in 0..3 {
            let go = (t * 0.28 + n as f32 / 3.0).fract();
            let s = 2.6 + 4.0 * go;
            let (x, y) = (head.0 + 24.0 + 30.0 * go + (go * TAU).sin() * 3.0, head.1 + 14.0 - 50.0 * go);
            let c = faded(Rgba(0xD9, 0xCF, 0xFF, 0xFF), pose.zzz * (go * PI).sin());
            let straight = |p: (f32, f32)| [p, p, p];
            i.line((x - s, y - s), &[straight((x + s, y - s)), straight((x - s, y + s)), straight((x + s, y + s))], 2.2, c);
        }
    }
    if pose.bolt > 0.03 {
        let grow = pose.bolt * (1.0 + 0.10 * (t * 5.0).sin());
        i.within(stand(grow, grow, 6.0, head.0 + 38.0, head.1 + 2.0), |i| {
            i.corners(&[(3.0, -14.0), (-8.0, 2.0), (-1.0, 2.0), (-4.0, 14.0), (8.0, -3.0), (1.0, -3.0), (3.0, -14.0)], GREEN);
        });
        for n in 0..2 {
            let go = (t * 0.8 + n as f32 / 2.0).fract();
            let (from, over) = half(BODY + 5.0 + 11.0 * go, BODY + 5.0 + 11.0 * go, true);
            let (_, under) = half(BODY + 5.0 + 11.0 * go, BODY + 5.0 + 11.0 * go, false);
            let c = faded(GREEN, 0.55 * pose.bolt * (1.0 - go));
            i.within(shift(FOOT.0, FOOT.1 - BODY - pose.lift), |i| {
                i.line(from, &over, 1.8, c);
                i.line(from, &under, 1.8, c);
            });
        }
    }
    if pose.alert > 0.03 {
        let grow = pose.alert * (1.0 + 0.05 * (t * 3.0).sin());
        i.within(stand(grow, grow, 0.0, head.0 + 36.0, head.1 - 2.0), |i| {
            i.corners(&[(-9.0, 7.0), (-13.0, 17.0), (0.0, 11.0), (-9.0, 7.0)], AMBER);
            i.dot(0.0, 0.0, 13.5, 13.5, AMBER);
            let dark = Rgba(0x3B, 0x25, 0x06, 0xFF);
            i.line((0.0, -6.5), &[[(0.0, -6.5), (0.0, 1.0), (0.0, 1.0)]], 3.4, dark);
            i.dot(0.0, 6.3, 2.0, 2.0, dark);
        });
    }
    if pose.sweat > 0.03 {
        let go = (t * 0.4).fract();
        let c = faded(Rgba(0x8F, 0xD0, 0xFF, 0xFF), pose.sweat * (1.0 - go).min(0.95));
        let (x, y) = (head.0 + 27.0, head.1 + 8.0 + 12.0 * go);
        i.fill((x, y - 7.0), &[[(x + 1.5, y - 3.0), (x + 4.4, y - 0.5), (x + 4.4, y + 2.0)], [(x + 4.4, y + 7.0), (x - 4.4, y + 7.0), (x - 4.4, y + 2.0)], [(x - 4.4, y - 0.5), (x - 1.5, y - 3.0), (x, y - 7.0)]], i.plain(c));
    }
}

/// Every appearance in every mood, for looking at (set NP_SHOTS).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PetPace;
    use crate::pet::mind::{Act, Event, Habits, Mind};
    use crate::ui::painter::shot;

    fn pose_after(events: &[Event], t: f64) -> Pose {
        let mut m = Mind::new(3, 0.0, Habits { roam: false, reactions: true, pace: PetPace::Calm });
        events.iter().for_each(|e| m.on(*e, 0.0));
        m.pose(t, false)
    }

    fn pose_of(act: Act, t: f64) -> Pose {
        let mut m = Mind::new(3, 0.0, Habits { roam: false, reactions: true, pace: PetPace::Calm });
        m.act = act;
        m.pose(t, false)
    }

    const LOOKS: [PetLook; 6] = [PetLook::Fox, PetLook::Santa, PetLook::Planet, PetLook::Comet, PetLook::Cat, PetLook::Sprout];

    fn moods() -> Vec<Pose> {
        let mut asleep = Mind::new(3, 0.0, Habits { roam: false, reactions: true, pace: PetPace::Calm });
        asleep.on(Event::UserAway(true), 0.0);
        asleep.tick(2.0);
        vec![
            pose_after(&[], 1.0),
            pose_after(&[Event::Petted], 0.2),
            asleep.pose(4.0, false),
            pose_after(&[Event::UserAway(true)], 0.9),
            pose_after(&[Event::Grabbed], 0.4),
            pose_after(&[Event::Plugged], 1.0),
            pose_after(&[Event::Finished], 0.75),
            pose_after(&[Event::AgentWaiting(true)], 2.0),
            pose_after(&[Event::BatteryLow(true)], 2.0),
            pose_of(Act::Roam, 1.0),
            pose_of(Act::Love, 1.0),
            pose_of(Act::Dance, 1.1),
            pose_of(Act::Bounce, 0.3),
            pose_of(Act::Spin, 0.5),
        ]
    }

    #[test]
    fn pictures_of_every_mood() {
        let moods = moods();
        let kit = Kit::default();
        let (w, h) = ((SIDE * moods.len() as f32) as u32, (SIDE * LOOKS.len() as f32) as u32);
        shot::take("pet", w, h, |p| {
            let mut base = Matrix3x2::default();
            unsafe { p.ctx.GetTransform(&mut base) };
            for (row, look) in LOOKS.iter().enumerate() {
                for (col, pose) in moods.iter().enumerate() {
                    unsafe { p.ctx.SetTransform(&times(shift(col as f32 * SIDE, row as f32 * SIDE), base)) };
                    draw(&p.ctx, &kit, *look, pose, &Moment { time: 1.3 + col as f32 * 0.37, gaze: (0.2, 0.0), blink: 1.0, turn: if col == 13 { 140.0 } else { 0.0 }, ..Default::default() });
                }
            }
            unsafe { p.ctx.SetTransform(&base) };
        });
    }

    fn walking() -> Vec<Gait> {
        let rounds = |up: f32, run: f32, facing: f32| (0..8).map(move |n| Gait { up, run, facing, phase: n as f32 / 8.0 });
        let mut all: Vec<_> = rounds(1.0, 0.0, 1.0).chain(rounds(1.0, 1.0, -1.0)).collect();
        // Standing up, then turning round.
        all.extend((0..8).map(|n| Gait { up: n as f32 / 7.0, run: 0.0, facing: 1.0, phase: 0.1 }));
        all.extend((0..8).map(|n| Gait { up: 1.0, run: 0.0, facing: 1.0 - n as f32 / 3.5, phase: 0.1 }));
        all
    }

    #[test]
    fn pictures_of_the_walk() {
        walk_picture("pet-walk", PetLook::Fox);
        walk_picture("pet-walk-santa", PetLook::Santa);
    }

    fn walk_picture(name: &str, look: PetLook) {
        let kit = Kit::default();
        shot::take(name, SIDE as u32 * 8, SIDE as u32 * 4, |p| {
            let mut base = Matrix3x2::default();
            unsafe { p.ctx.GetTransform(&mut base) };
            for (n, gait) in walking().into_iter().enumerate() {
                unsafe { p.ctx.SetTransform(&times(shift((n % 8) as f32 * SIDE, (n / 8) as f32 * SIDE), base)) };
                draw(&p.ctx, &kit, look, &pose_of(Act::Look, 0.0), &Moment { time: 1.0, gaze: (0.5 * gait.facing, 0.0), blink: 1.0, turn: 0.0, gait });
            }
            unsafe { p.ctx.SetTransform(&base) };
        });
    }

    #[test]
    fn the_walk_fits_in_the_window() {
        let (dev, kit, side) = (shot::device(), Kit::default(), SIDE as u32);
        for gait in walking() {
            for (look, lean) in [(PetLook::Fox, -4.0), (PetLook::Fox, 4.0), (PetLook::Santa, -4.0), (PetLook::Santa, 4.0)] {
                let pose = Pose { lean, ..pose_of(Act::Look, 0.0) };
                let m = Moment { time: 1.0, blink: 1.0, gait, ..Default::default() };
                let px = shot::drawn(&dev, (side, side), 1.0, (0, 0), Rgba(0, 0, 0, 0), |p| draw(&p.ctx, &kit, look, &pose, &m));
                let edge = (0..side).flat_map(|i| [(i, 0), (i, side - 1), (0, i), (side - 1, i)]).map(|(x, y)| px[((y * side + x) * 4 + 3) as usize]).max().unwrap();
                assert!(edge < 12, "{look:?}, {gait:?}: {edge} at the edge");
            }
        }
    }

    #[test]
    fn a_paw_on_the_ground_stays_where_it_is() {
        for run in [0.0, 0.5, 1.0] {
            let at = |phase: f32| Gait { up: 1.0, run, facing: 1.0, phase };
            let mut planted = 0;
            for n in 0..100 {
                let (a, b) = (at(n as f32 / 100.0), at((n + 1) as f32 / 100.0));
                let (from, to) = (a.paw(0.0), b.paw(0.0));
                assert!((from.0 - to.0).abs() < 2.0 && (from.1 - to.1).abs() < 1.0, "no paw jumps");
                if from.1 == 0.0 && to.1 == 0.0 && n < 45 {
                    planted += 1;
                    assert!((from.0 - to.0 - a.round(PetLook::Fox) / side::SIZE / 100.0).abs() < 0.001, "it slides");
                }
            }
            assert!(planted > 40);
        }
    }

    /// Nothing may be cut off at the edges of its window.
    #[test]
    fn every_mood_fits_in_the_window() {
        let dev = shot::device();
        let side = SIDE as u32;
        let kit = Kit::default();
        for look in LOOKS {
            for (n, pose) in moods().iter().enumerate() {
                for step in 0..12 {
                    let m = Moment { time: step as f32 * 0.53, gaze: (1.0, 1.0), blink: 1.0, turn: if n == 13 { step as f32 * 30.0 } else { 0.0 }, ..Default::default() };
                    let px = shot::drawn(&dev, (side, side), 1.0, (0, 0), Rgba(0, 0, 0, 0), |p| draw(&p.ctx, &kit, look, pose, &m));
                    let alpha = |x: u32, y: u32| px[((y * side + x) * 4 + 3) as usize];
                    let edge = (0..side).flat_map(|i| [(i, 0), (i, side - 1), (0, i), (side - 1, i)]).map(|(x, y)| alpha(x, y)).max().unwrap();
                    assert!(edge < 12, "{look:?}, mood {n}, step {step}: {edge} at the edge");
                    assert!(alpha(side / 2, (FOOT.1 - BODY - pose.lift) as u32) > 200, "{look:?}, mood {n}: it is there");
                }
            }
        }
    }
}
