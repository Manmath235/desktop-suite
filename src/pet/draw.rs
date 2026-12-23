//! The pet's picture, drawn from shapes: a small round moon creature, in four
//! appearances. All of it is original; there are no image files.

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
        PetLook::Planet => c(Rgba(0xE8, 0xFF, 0xFF, 0xFF), Rgba(0x1F, 0xCF, 0xF5, 0xFF), Rgba(0x0A, 0x55, 0xD0, 0xFF), Rgba(0x06, 0x12, 0x2E, 0xFF), Rgba(0xFF, 0xE1, 0x4D, 0xFF)),
        PetLook::Comet => c(Rgba(0xFF, 0xE6, 0xF8, 0xFF), Rgba(0xFF, 0x4F, 0xC0, 0xFF), Rgba(0xA0, 0x12, 0x8F, 0xFF), Rgba(0x2E, 0x06, 0x30, 0xFF), GOLD),
        PetLook::Cat => c(Rgba(0xFF, 0xF1, 0xD2, 0xFF), Rgba(0xFF, 0x9A, 0x2E, 0xFF), Rgba(0xC2, 0x48, 0x00, 0xFF), Rgba(0x2A, 0x0F, 0x00, 0xFF), Rgba(0xFF, 0x9E, 0xBA, 0xFF)),
        PetLook::Sprout => c(Rgba(0xF2, 0xFF, 0xC8, 0xFF), Rgba(0x62, 0xE0, 0x3A, 0xFF), Rgba(0x0C, 0x86, 0x3C, 0xFF), Rgba(0x04, 0x30, 0x1A, 0xFF), Rgba(0x2F, 0xBF, 0x4F, 0xFF)),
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
        let top = -2.0 * BODY;
        let mid = -BODY;
        behind(i, look, &c, pose, t);
        feet(i, &c, pose, t);
        // The body: lit from the upper left, with a thin dark rim.
        i.dot(0.0, mid, BODY + RIM, BODY + RIM, c.face);
        let shading = [(0.0, c.light), (0.5, c.mid), (1.0, c.deep)];
        i.oval(0.0, mid, BODY, BODY, i.shaded((0.0, mid), BODY * 1.12, (-BODY * 0.38, -BODY * 0.46), &shading, 1.0));
        i.within(stand(1.0, 0.62, -28.0, -BODY * 0.42, top + BODY * 0.42), |i| i.dot(0.0, 0.0, BODY * 0.26, BODY * 0.26, faded(WHITE, 0.42)));
        face(i, &c, pose, m, look);
        before(i, look, &c, pose, t);
        hat(i, t);
    });
    around(&ink, pose, t);
    if look == PetLook::Comet {
        // Its star floats beside its hat, clear of the face.
        let a = (t * 0.5).sin() * 0.4 - 0.8;
        let (x, y) = (FOOT.0 + 8.0 + a.cos() * 40.0, FOOT.1 - BODY - pose.lift - 40.0 + a.sin() * 7.0);
        ink.star(x, y, 8.5 + a.sin(), (t * 0.9).sin() * 0.4, c.extra);
    }
}

/// What is behind the body: the ring's far half, ears, tail.
fn behind(i: &Ink, look: PetLook, c: &Colours, pose: &Pose, t: f32) {
    match look {
        PetLook::Planet => ring(i, c, t, true),
        PetLook::Cat => {
            let wag = (t * 0.9).sin() * 7.0;
            i.line((20.0, -10.0), &[[(44.0, -6.0), (52.0 + wag * 0.4, -24.0), (43.0 + wag, -40.0)]], 8.0, c.deep);
            i.line((20.0, -10.0), &[[(44.0, -6.0), (52.0 + wag * 0.4, -24.0), (43.0 + wag, -40.0)]], 4.5, c.mid);
            // Ears lie down when it is sad.
            let droop = 14.0 * (-pose.smile).max(0.0);
            for side in [-1.0, 1.0] {
                i.within(stand(side, 1.0, side * droop, side * 18.0, -55.0), |i| {
                    i.fill((-12.0, 6.0), &[[(-8.0, -8.0), (-1.0, -20.0), (5.0, -23.0)], [(11.0, -16.0), (15.0, 2.0), (14.0, 12.0)], [(4.0, 6.0), (-4.0, 5.0), (-12.0, 6.0)]], i.plain(c.deep));
                    i.fill((-6.0, 3.0), &[[(-4.0, -6.0), (0.0, -13.0), (4.0, -15.0)], [(8.0, -10.0), (10.0, 0.0), (9.0, 7.0)], [(4.0, 3.0), (-1.0, 3.0), (-6.0, 3.0)]], i.plain(c.extra));
                });
            }
        }
        PetLook::Comet | PetLook::Sprout => {}
    }
}

/// What is in front of the body: the ring's near half, whiskers, leaves.
fn before(i: &Ink, look: PetLook, c: &Colours, pose: &Pose, t: f32) {
    match look {
        PetLook::Planet => ring(i, c, t, false),
        PetLook::Cat => {
            for side in [-1.0, 1.0] {
                for (y, tilt) in [(-26.0, 2.0), (-21.0, -2.0)] {
                    i.line((side * 20.0, y), &[[(side * 26.0, y - tilt * 0.4), (side * 32.0, y - tilt), (side * 37.0, y - tilt * 1.4)]], 1.2, faded(c.light, 0.85));
                }
            }
        }
        PetLook::Sprout => {
            let sway = (t * 1.3).sin() * 5.0 - 8.0 * (-pose.smile).max(0.0);
            i.within(stand(1.0, 1.0, sway, 0.0, -2.0 * BODY + 2.0), |i| {
                i.line((0.0, 0.0), &[[(0.0, -5.0), (1.0, -9.0), (0.0, -13.0)]], 3.0, c.deep);
                for side in [-1.0, 1.0] {
                    i.fill((0.0, -12.0), &[[(side * 3.0, -25.0), (side * 15.0, -28.0), (side * 22.0, -24.0)], [(side * 19.0, -13.0), (side * 9.0, -7.0), (0.0, -12.0)]], i.plain(if side < 0.0 { c.extra } else { c.mid }));
                }
            });
        }
        PetLook::Comet => {}
    }
}

/// A Christmas hat. Its tip hangs to the left: the signs for the charger, a
/// waiting agent and sleep are on the right.
fn hat(i: &Ink, t: f32) {
    let edge = Rgba(0x4A, 0x04, 0x12, 0xFF);
    let fur = Rgba(0xB4, 0xC0, 0xD8, 0xFF);
    i.within(stand(1.0, 1.0, (t * 1.1).sin() * 1.5, 0.0, -BODY * 2.0 + 6.0), |i| {
        let from = (-20.0, 0.0);
        let cone = [
            [(-20.0, -8.0), (-19.0, -15.0), (-17.0, -22.0)],
            [(-19.0, -26.0), (-24.0, -26.0), (-30.0, -19.0)],
            [(-29.0, -30.0), (-19.0, -37.0), (-8.0, -37.0)],
            [(8.0, -38.0), (20.0, -20.0), (20.0, 0.0)],
            [(7.0, 4.0), (-7.0, 4.0), (-20.0, 0.0)],
        ];
        i.line(from, &cone, 2.0 * RIM, edge);
        let red = [(0.0, Rgba(0xFF, 0x5A, 0x5F, 0xFF)), (0.45, Rgba(0xE0, 0x14, 0x2C, 0xFF)), (1.0, Rgba(0x96, 0x08, 0x20, 0xFF))];
        i.fill(from, &cone, i.shaded((0.0, -16.0), 30.0, (-6.0, -12.0), &red, 1.0));
        let band = [[(-8.0, 4.5), (8.0, 4.5), (21.0, 0.0)]];
        i.line((-21.0, 0.0), &band, 11.0, fur);
        i.line((-21.0, -0.6), &[[(-8.0, 3.9), (8.0, 3.9), (21.0, -0.6)]], 8.6, WHITE);
        i.dot(-31.0, -16.0, 6.4, 6.4, fur);
        i.dot(-31.4, -16.6, 5.2, 5.2, WHITE);
    });
}

fn ring(i: &Ink, c: &Colours, t: f32, far: bool) {
    let (from, curves) = half(BODY * 1.48, BODY * 0.30, far);
    i.within(stand(1.0, 1.0, -9.0 + (t * 0.8).sin() * 2.5, 0.0, -BODY * 0.86), |i| {
        i.line(from, &curves, 5.6, faded(c.face, if far { 0.7 } else { 0.95 }));
        i.line(from, &curves, 2.8, if far { faded(c.extra, 0.75) } else { c.extra });
    });
}

fn feet(i: &Ink, c: &Colours, pose: &Pose, t: f32) {
    let step = (t * 9.0).sin() * pose.steps;
    for (side, step) in [(-1.0, step), (1.0, -step)] {
        i.within(stand(1.0, 1.0, step * 16.0, side * 12.0, -3.5 - step.max(0.0) * 4.0), |i| {
            i.dot(0.0, 0.0, 8.0 + RIM, 6.2 + RIM, c.face);
            i.dot(0.0, 0.0, 8.0, 6.2, c.deep);
            i.dot(-0.8, -1.2, 6.2, 4.4, c.mid);
        });
    }
}

fn face(i: &Ink, c: &Colours, pose: &Pose, m: &Moment, look: PetLook) {
    let (gx, gy) = (m.gaze.0 * 3.4, m.gaze.1 * 2.6);
    let y = -BODY * 1.12 + gy;
    let open = pose.eyes.clamp(0.0, 1.0) * m.blink;
    for side in [-1.0, 1.0] {
        let x = side * 11.5 + gx;
        if open > 0.16 {
            let ry = 6.4 * open;
            i.dot(x, y, 4.3, ry, c.face);
            i.dot(x - 1.2 + m.gaze.0 * 0.6, y - ry * 0.38, 1.5, 1.6 * open, faded(WHITE, 0.95));
        } else {
            // Smiling eyes are arched up, sleeping ones hang down.
            let bend = 5.4 * (2.0 * pose.joy - 1.0);
            let at = y + bend * 0.35;
            i.line((x - 5.2, at), &[[(x - 2.6, at - bend), (x + 2.6, at - bend), (x + 5.2, at)]], 2.6, c.face);
        }
        let cheek = Rgba(0xFF, 0x86, 0xA8, 0xFF);
        i.dot(side * 20.0 + gx * 0.7, y + 9.5, 4.8, 2.9, faded(cheek, 0.62 * pose.blush));
    }
    let (mx, my) = (gx, y + 9.0);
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

    const LOOKS: [PetLook; 4] = [PetLook::Planet, PetLook::Comet, PetLook::Cat, PetLook::Sprout];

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
        let (w, h) = ((SIDE * moods.len() as f32) as u32, (SIDE * 4.0) as u32);
        shot::take("pet", w, h, |p| {
            let mut base = Matrix3x2::default();
            unsafe { p.ctx.GetTransform(&mut base) };
            for (row, look) in LOOKS.iter().enumerate() {
                for (col, pose) in moods.iter().enumerate() {
                    unsafe { p.ctx.SetTransform(&times(shift(col as f32 * SIDE, row as f32 * SIDE), base)) };
                    draw(&p.ctx, &kit, *look, pose, &Moment { time: 1.3 + col as f32 * 0.37, gaze: (0.2, 0.0), blink: 1.0, turn: if col == 13 { 140.0 } else { 0.0 } });
                }
            }
            unsafe { p.ctx.SetTransform(&base) };
        });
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
                    let m = Moment { time: step as f32 * 0.53, gaze: (1.0, 1.0), blink: 1.0, turn: if n == 13 { step as f32 * 30.0 } else { 0.0 } };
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
