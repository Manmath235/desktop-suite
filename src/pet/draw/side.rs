//! The fox from the side, as it walks: facing right, the origin between its
//! feet. Original shapes, like all of the pet.

use std::f32::consts::TAU;

use super::{Colours, Gait, Ink, Moment, WHITE, faded, hat, shift, stand, times};
use crate::config::Rgba;
use crate::pet::mind::Pose;

/// Where a shape begins, and its curves.
type Outline = ((f32, f32), &'static [[(f32, f32); 3]]);

/// Its size next to the sitting fox.
pub const SIZE: f32 = 0.92;

const EDGE: Rgba = Rgba(0x8A, 0x32, 0x08, 0xFF);
const BROWN: Rgba = Rgba(0x5A, 0x24, 0x12, 0xFF);
const INNER_EAR: Rgba = Rgba(0xFF, 0xD3, 0xB0, 0xFF);

const TAIL: Outline = ((-28.0, -24.0), &[
    [(-36.0, -17.0), (-50.0, -19.0), (-57.0, -29.0)],
    [(-64.0, -38.0), (-60.0, -49.0), (-67.0, -58.0)],
    [(-62.0, -66.0), (-46.0, -67.0), (-38.0, -58.0)],
    [(-33.0, -51.0), (-32.0, -44.0), (-26.0, -40.0)],
]);
const TIP: Outline = ((-67.0, -58.0), &[
    [(-62.0, -66.0), (-48.0, -67.0), (-40.0, -60.0)],
    [(-42.0, -57.0), (-44.0, -55.0), (-45.0, -51.0)],
    [(-48.0, -53.0), (-50.0, -52.0), (-52.0, -47.0)],
    [(-55.0, -49.0), (-57.0, -47.0), (-59.5, -41.0)],
    [(-61.0, -47.0), (-62.0, -53.0), (-67.0, -58.0)],
]);
const BODY: Outline = ((-6.0, -45.0), &[
    [(-16.0, -47.0), (-28.0, -46.0), (-33.0, -37.0)],
    [(-38.0, -28.0), (-37.0, -14.0), (-28.0, -11.0)],
    [(-18.0, -8.5), (-2.0, -9.0), (10.0, -10.5)],
    [(21.0, -11.5), (29.0, -18.0), (29.0, -28.0)],
    [(29.0, -38.0), (20.0, -46.0), (-6.0, -45.0)],
]);
const RUFF: Outline = ((7.0, -37.0), &[
    [(14.0, -31.0), (24.0, -31.0), (30.0, -35.0)],
    [(33.0, -31.0), (32.0, -26.0), (29.5, -23.5)],
    [(30.0, -20.0), (27.5, -17.5), (25.0, -18.0)],
    [(24.0, -14.5), (20.5, -13.0), (18.0, -15.5)],
    [(14.5, -15.0), (12.5, -18.0), (13.0, -21.0)],
    [(8.0, -22.0), (6.0, -27.0), (8.0, -30.0)],
    [(5.0, -32.0), (5.0, -35.0), (7.0, -37.0)],
]);
const HEAD: Outline = ((21.0, -81.0), &[
    [(33.0, -81.0), (40.0, -72.0), (42.5, -59.0)],
    [(43.5, -56.0), (47.0, -55.0), (48.5, -51.5)],
    [(50.0, -46.0), (48.0, -40.0), (41.0, -36.5)],
    [(34.0, -32.5), (20.0, -32.0), (11.0, -35.5)],
    [(4.0, -37.0), (-3.0, -40.0), (-10.0, -45.0)],
    [(-8.0, -46.5), (-8.5, -48.0), (-12.0, -50.5)],
    [(-9.5, -51.5), (-10.5, -53.0), (-13.0, -56.0)],
    [(-6.0, -57.0), (-5.0, -63.0), (-2.0, -69.0)],
    [(2.0, -77.0), (11.0, -81.0), (21.0, -81.0)],
]);
const MASK: Outline = ((43.5, -54.0), &[
    [(46.0, -54.0), (48.0, -53.0), (48.5, -51.0)],
    [(50.0, -46.0), (48.0, -40.0), (41.0, -36.5)],
    [(34.0, -32.5), (21.0, -32.0), (12.0, -36.0)],
    [(11.0, -37.5), (10.5, -38.5), (10.0, -39.5)],
    [(7.5, -39.0), (5.5, -40.0), (3.5, -41.5)],
    [(5.5, -42.5), (5.5, -44.0), (5.0, -45.0)],
    [(3.0, -45.2), (1.5, -46.0), (0.5, -47.5)],
    [(7.0, -48.0), (10.0, -52.0), (17.0, -51.5)],
    [(24.0, -51.0), (27.0, -46.5), (33.0, -47.5)],
    [(38.0, -48.5), (39.0, -54.0), (43.5, -54.0)],
]);
const FAR_EAR: Outline = ((33.0, -76.0), &[
    [(33.5, -84.0), (30.5, -91.0), (27.5, -91.5)],
    [(23.0, -91.0), (19.0, -84.0), (18.0, -78.0)],
    [(23.0, -74.0), (29.0, -74.0), (33.0, -76.0)],
]);
const FAR_IN: Outline = ((31.5, -77.0), &[
    [(32.0, -82.0), (31.0, -86.0), (29.5, -87.5)],
    [(27.5, -85.0), (26.5, -81.0), (27.0, -77.0)],
    [(28.0, -76.0), (30.0, -76.0), (31.5, -77.0)],
]);
const EAR: Outline = ((20.0, -73.0), &[
    [(17.5, -83.0), (14.0, -92.0), (9.0, -92.5)],
    [(1.0, -92.0), (-4.0, -78.0), (-3.0, -66.0)],
    [(-1.0, -60.0), (8.0, -61.0), (12.0, -67.0)],
    [(14.0, -70.0), (17.0, -71.0), (20.0, -73.0)],
]);
const EAR_TIP: Outline = ((17.6, -81.0), &[
    [(15.5, -88.0), (12.5, -92.5), (9.0, -92.5)],
    [(3.0, -92.0), (-1.0, -84.0), (-2.6, -75.0)],
    [(1.0, -79.0), (3.0, -84.0), (8.0, -86.0)],
    [(13.0, -86.0), (15.0, -84.0), (17.6, -81.0)],
]);
const EAR_IN: Outline = ((16.5, -75.0), &[
    [(15.5, -82.0), (12.5, -86.5), (9.5, -87.0)],
    [(4.5, -85.0), (2.5, -76.0), (4.0, -67.0)],
    [(6.0, -67.0), (7.0, -69.0), (7.5, -71.0)],
    [(10.0, -70.5), (11.5, -72.0), (12.0, -74.0)],
    [(14.0, -73.5), (15.5, -74.0), (16.5, -75.0)],
]);
const MOUTH: Outline = ((33.0, -45.2), &[
    [(36.0, -43.6), (41.0, -43.8), (44.5, -46.0)],
    [(44.6, -41.0), (42.5, -37.2), (39.0, -37.2)],
    [(35.5, -37.4), (34.0, -41.0), (33.0, -45.2)],
]);
const NOSE: Outline = ((48.5, -53.4), &[
    [(49.6, -50.5), (47.5, -48.0), (45.0, -48.0)],
    [(42.5, -48.4), (41.6, -51.0), (42.4, -52.8)],
    [(43.6, -54.6), (47.6, -55.0), (48.5, -53.4)],
]);

/// Whether it is seen from the side: standing, and turned far enough.
pub fn shows(g: &Gait) -> bool {
    g.up > 0.55 && g.facing.abs() > 0.5
}

/// One leg: from the hip over a bent knee to the paw.
fn leg(i: &Ink, hip: (f32, f32), paw: (f32, f32), front: bool, far: bool) {
    let (ahead, high) = paw;
    let (x, y) = (hip.0 + ahead + if front { 1.0 } else { -2.0 }, -4.0 - high);
    let bend = if front { high * 0.9 } else { -high * 0.5 - 2.5 };
    let knee = ((hip.0 + x) / 2.0 + bend, (hip.1 + y) / 2.0 - high * 0.3);
    let part = |a: (f32, f32), b: (f32, f32), by: f32| (a.0 + (b.0 - a.0) * by, a.1 + (b.1 - a.1) * by);
    // The same curve with one more handle, whole and from its middle on.
    let curve = |from: (f32, f32), over: (f32, f32)| [part(from, over, 2.0 / 3.0), part((x, y), over, 2.0 / 3.0), (x, y)];
    let below = part(knee, (x, y), 0.55);
    let middle = part(part(hip, knee, 0.55), below, 0.55);
    let (wide, skin, sock) = match far {
        true => (10.0, Rgba(0xD8, 0x60, 0x0F, 0xFF), Rgba(0x43, 0x1A, 0x0C, 0xFF)),
        false => (11.5, Rgba(0xF4, 0x7A, 0x1C, 0xFF), BROWN),
    };
    i.line(hip, &[curve(hip, knee)], wide + 2.2, EDGE);
    i.dot(x + 1.6, y + 0.2, 7.6, 4.9, EDGE);
    i.line(hip, &[curve(hip, knee)], wide, skin);
    i.line(middle, &[curve(middle, below)], wide + 0.2, sock);
    i.dot(x + 1.6, y, 6.5, 3.8, sock);
    if !far {
        i.dot(x + 2.4, y - 1.6, 2.8, 1.1, Rgba(0x7C, 0x3A, 0x20, 0xFF));
    }
}

pub fn draw(i: &Ink, c: &Colours, pose: &Pose, m: &Moment) {
    let g = m.gait;
    // It comes up and round into this view.
    let grown = SIZE * (0.94 + 0.06 * ((g.up - 0.55) / 0.45).clamp(0.0, 1.0));
    let wide = grown * (0.7 + 0.6 * (g.facing.abs() - 0.5)) * g.facing.signum();
    i.within(stand(wide, grown, 0.0, 0.0, 0.0), |i| walk(i, c, pose, m));
}

fn walk(i: &Ink, c: &Colours, pose: &Pose, m: &Moment) {
    let g = m.gait;
    let cream = c.extra;
    let fur = [(0.0, Rgba(0xFF, 0xA6, 0x3F, 0xFF)), (0.55, Rgba(0xFB, 0x7F, 0x1E, 0xFF)), (1.0, Rgba(0xDE, 0x56, 0x0E, 0xFF))];
    let edge = |i: &Ink, o: Outline| i.line(o.0, o.1, 2.2, EDGE);
    let wave = (g.phase * TAU).sin();
    // The body dips twice in a round, the head a little after it.
    let dip = |later: f32| (0.8 + 0.9 * g.run) * (2.0 * TAU * (g.phase + later)).cos();
    let bob = dip(0.0);

    i.within(times(shift(28.0, 32.0), stand(1.0, 1.0, wave * 5.0, -28.0, -32.0 - bob)), |i| {
        edge(i, TAIL);
        i.fill(TAIL.0, TAIL.1, i.shaded((-46.0, -40.0), 30.0, (4.0, -8.0), &fur, 1.0));
        i.fill(TIP.0, TIP.1, i.plain(cream));
    });
    // Walking, one paw follows another; trotting, two cross-wise at once.
    leg(i, (-15.0, -17.0 - bob), g.paw(0.5), false, true);
    leg(i, (19.0, -21.0 - bob), g.paw(0.75 + 0.25 * g.run), true, true);
    i.within(shift(0.0, -bob), |i| {
        edge(i, BODY);
        i.fill(BODY.0, BODY.1, i.shaded((-4.0, -28.0), 38.0, (-4.0, -12.0), &fur, 1.0));
    });
    leg(i, (-26.0, -19.0 - bob), g.paw(0.0), false, false);
    i.within(shift(0.0, -bob), |i| {
        let haunch = [(0.0, Rgba(0xFF, 0x9A, 0x34, 0xFF)), (0.7, Rgba(0xFB, 0x83, 0x22, 0xFF)), (1.0, Rgba(0xF4, 0x75, 0x1A, 0xFF))];
        i.oval(-22.5, -23.0, 12.2, 12.4, i.shaded((-22.0, -24.0), 14.0, (2.0, -6.0), &haunch, 1.0));
        i.line((-11.0, -28.0), &[[(-9.0, -21.0), (-12.0, -14.0), (-18.0, -11.6)]], 1.2, Rgba(0xC4, 0x48, 0x0A, 0xBF));
    });
    leg(i, (8.0, -24.0 - bob), g.paw(0.25 + 0.25 * g.run), true, false);
    i.within(shift(0.0, -bob), |i| i.fill(RUFF.0, RUFF.1, i.plain(cream)));
    i.within(times(shift(-10.0, 42.0), stand(1.0, 1.0, 1.4 * wave, 10.0, -42.0 - dip(-0.09))), |i| head(i, c, pose, m));
}

fn head(i: &Ink, c: &Colours, pose: &Pose, m: &Moment) {
    let edge = |i: &Ink, o: Outline| i.line(o.0, o.1, 2.2, EDGE);
    edge(i, FAR_EAR);
    i.fill(FAR_EAR.0, FAR_EAR.1, i.plain(BROWN));
    i.fill(FAR_IN.0, FAR_IN.1, i.plain(INNER_EAR));
    edge(i, HEAD);
    i.fill(HEAD.0, HEAD.1, i.shaded((16.0, -60.0), 36.0, (-2.0, -12.0), &[(0.0, c.light), (0.55, c.mid), (1.0, Rgba(0xE8, 0x64, 0x0F, 0xFF))], 1.0));
    let pale = [(0.0, Rgba(0xFF, 0xF8, 0xEA, 0xFF)), (0.6, c.extra), (1.0, Rgba(0xF5, 0xCF, 0xA2, 0xFF))];
    i.fill(MASK.0, MASK.1, i.shaded((28.0, -46.0), 34.0, (4.0, -6.0), &pale, 1.0));

    let open = pose.eyes.clamp(0.0, 1.0) * m.blink;
    for (x, y, wide) in [(29.0, -56.0, 1.0), (40.4, -58.0, 0.4)] {
        i.within(stand(wide, 1.0, 0.0, x, y), |i| {
            if open > 0.16 {
                i.dot(0.0, 0.0, 6.6, 7.8 * open, WHITE);
                i.dot(1.2, 0.3 * open, 5.0, 6.2 * open, c.face);
                i.dot(2.0, 3.0 * open, 2.7, 2.1 * open, Rgba(0x8A, 0x3F, 0x2A, 0xFF));
                i.dot(0.2, -2.6 * open, 2.0, 2.2 * open, WHITE);
                i.dot(3.2, 2.2 * open, 0.8, 0.8 * open, WHITE);
                i.line((-6.8, -2.6 * open), &[[(-5.6, -9.0 * open), (4.6, -10.0 * open), (6.6, -4.0 * open)]], 2.0, c.face);
            } else {
                let bend = 5.0 * (2.0 * pose.joy - 1.0);
                i.line((-5.0, 1.0), &[[(-2.6, 1.0 - bend), (2.6, 1.0 - bend), (5.0, 1.0)]], 2.4, c.face);
            }
        });
    }
    i.dot(20.0, -47.0, 4.2, 2.4, faded(Rgba(0xFF, 0x7A, 0x6B, 0xFF), 0.6 * pose.blush));
    // It pants a little, unless something saddens it.
    let gape = ((pose.smile - 0.4) * 8.0).clamp(0.0, 1.0).max(pose.mouth.min(1.0));
    if gape > 0.12 {
        i.within(times(shift(0.0, 45.2), stand(1.0, gape, 0.0, 0.0, -45.2)), |i| {
            i.fill(MOUTH.0, MOUTH.1, i.plain(Rgba(0x7E, 0x14, 0x20, 0xFF)));
            i.dot(39.0, -39.4, 2.7, 1.8, Rgba(0xFF, 0x7F, 0x7A, 0xFF));
        });
    }
    i.line((31.8, -46.4), &[[(34.0, -43.4), (41.0, -43.0), (45.4, -47.6)]], 1.5, c.face);
    i.fill(NOSE.0, NOSE.1, i.plain(c.face));
    i.dot(45.0, -52.6, 1.5, 0.7, Rgba(0xA8, 0x6A, 0x5C, 0xFF));
    // The hat sits behind the near ear, and its tip hangs backwards.
    i.within(stand(1.0, 1.0, 14.0, 23.0, -78.5), |i| hat(i, m.time, (0.0, 0.0), 0.6));
    i.within(shift(-3.0, 2.0), |i| {
        edge(i, EAR);
        i.fill(EAR.0, EAR.1, i.plain(Rgba(0xFB, 0x84, 0x20, 0xFF)));
        i.fill(EAR_TIP.0, EAR_TIP.1, i.plain(BROWN));
        i.fill(EAR_IN.0, EAR_IN.1, i.plain(INNER_EAR));
    });
}
