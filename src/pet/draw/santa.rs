//! Santa: he stands and waves, and walks with swinging arms. Drawn from shapes
//! like the others, in units of his own: he is about 760 of them tall.

use std::f32::consts::{PI, TAU};

use super::{Ink, Moment, WHITE, faded, shift, stand, times};
use crate::config::Rgba;
use crate::pet::mind::Pose;

/// Where a shape begins, and its curves.
type Outline = ((f32, f32), &'static [[(f32, f32); 3]]);

/// One of his units in the pet's.
const UNIT: f32 = 0.1288;

const RED: Rgba = Rgba(0xE3, 0x10, 0x1C, 0xFF);
const FAR_RED: Rgba = Rgba(0xB4, 0x0A, 0x16, 0xFF);
const FOLD: Rgba = Rgba(0xA8, 0x06, 0x12, 0xFF);
const MITTEN: Rgba = Rgba(0xC4, 0x0A, 0x16, 0xFF);
const FAR_MITTEN: Rgba = Rgba(0x9A, 0x08, 0x12, 0xFF);
const EDGE: Rgba = Rgba(0x6E, 0x04, 0x0C, 0xFF);
const FUR_EDGE: Rgba = Rgba(0x9C, 0x94, 0xB4, 0xFF);
const FUR_SHADE: Rgba = Rgba(0xDA, 0xD6, 0xE6, 0xFF);
const LEATHER: Rgba = Rgba(0x54, 0x38, 0x2A, 0xFF);
const FAR_LEATHER: Rgba = Rgba(0x40, 0x28, 0x1C, 0xFF);
const LEATHER_EDGE: Rgba = Rgba(0x24, 0x14, 0x0D, 0xFF);
const SKIN: Rgba = Rgba(0xFF, 0xCD, 0xA4, 0xFF);
const SKIN_EDGE: Rgba = Rgba(0xC4, 0x78, 0x50, 0xFF);
const EAR: Rgba = Rgba(0xFB, 0xB9, 0x8C, 0xFF);
const CHEEK: Rgba = Rgba(0xFF, 0x9A, 0x85, 0xFF);
const NOSE: Rgba = Rgba(0xF5, 0x8E, 0x70, 0xFF);
const NOSE_LIGHT: Rgba = Rgba(0xFF, 0xC3, 0xAE, 0xFF);
const LIPS: Rgba = Rgba(0x7A, 0x10, 0x18, 0xFF);
const TONGUE: Rgba = Rgba(0xF0, 0x65, 0x5E, 0xFF);
const BRASS: Rgba = Rgba(0xFF, 0xC6, 0x2E, 0xFF);
const BRASS_EDGE: Rgba = Rgba(0x9A, 0x62, 0x00, 0xFF);
const DARK: Rgba = Rgba(0x1C, 0x12, 0x14, 0xFF);

// Those that begin with W_ are for walking, seen from the side.
const PANTS: Outline = ((378.0, 598.0), &[
    [(378.0, 640.0), (378.0, 670.0), (378.0, 702.0)],
    [(410.0, 706.0), (450.0, 706.0), (482.0, 702.0)],
    [(488.0, 675.0), (498.0, 650.0), (498.0, 598.0)],
]);
const BOOT: Outline = ((383.0, 715.0), &[
    [(383.0, 745.0), (380.0, 755.0), (372.0, 760.0)],
    [(350.0, 768.0), (340.0, 780.0), (340.0, 800.0)],
    [(340.0, 810.0), (345.0, 812.0), (352.0, 812.0)],
    [(390.0, 813.0), (430.0, 812.0), (462.0, 808.0)],
    [(468.0, 806.0), (468.0, 796.0), (467.0, 790.0)],
    [(465.0, 765.0), (467.0, 745.0), (468.0, 715.0)],
]);
const CUFF: Outline = ((372.0, 672.0), &[
    [(395.0, 662.0), (455.0, 662.0), (480.0, 672.0)],
    [(488.0, 690.0), (488.0, 705.0), (481.0, 722.0)],
    [(455.0, 731.0), (395.0, 731.0), (370.0, 722.0)],
    [(362.0, 705.0), (364.0, 688.0), (372.0, 672.0)],
]);
const COAT: Outline = ((395.0, 365.0), &[
    [(440.0, 350.0), (570.0, 350.0), (612.0, 365.0)],
    [(625.0, 400.0), (626.0, 450.0), (626.0, 490.0)],
    [(628.0, 520.0), (645.0, 545.0), (652.0, 570.0)],
    [(655.0, 590.0), (650.0, 600.0), (640.0, 605.0)],
    [(560.0, 615.0), (450.0, 615.0), (360.0, 605.0)],
    [(345.0, 600.0), (342.0, 585.0), (345.0, 570.0)],
    [(360.0, 545.0), (382.0, 520.0), (384.0, 490.0)],
    [(384.0, 450.0), (385.0, 400.0), (395.0, 365.0)],
]);
const HEM: Outline = ((345.0, 552.0), &[
    [(400.0, 578.0), (610.0, 578.0), (650.0, 548.0)],
    [(664.0, 560.0), (668.0, 590.0), (655.0, 612.0)],
    [(610.0, 632.0), (390.0, 634.0), (340.0, 612.0)],
    [(328.0, 590.0), (330.0, 560.0), (345.0, 552.0)],
]);
const TRIM: Outline = ((481.0, 400.0), &[
    [(500.0, 398.0), (520.0, 398.0), (538.0, 400.0)],
    [(536.0, 470.0), (536.0, 550.0), (538.0, 612.0)],
    [(530.0, 628.0), (490.0, 628.0), (481.0, 612.0)],
    [(483.0, 550.0), (483.0, 470.0), (481.0, 400.0)],
]);
const BELT: Outline = ((388.0, 486.0), &[
    [(460.0, 501.0), (560.0, 501.0), (627.0, 484.0)],
    [(628.0, 498.0), (628.0, 512.0), (629.0, 526.0)],
    [(560.0, 544.0), (460.0, 544.0), (383.0, 530.0)],
    [(385.0, 515.0), (387.0, 500.0), (388.0, 486.0)],
]);
const BUCKLE: Outline = ((476.0, 489.0), &[
    [(500.0, 487.0), (520.0, 487.0), (541.0, 489.0)],
    [(546.0, 505.0), (546.0, 525.0), (541.0, 541.0)],
    [(520.0, 544.0), (500.0, 544.0), (476.0, 541.0)],
    [(471.0, 525.0), (471.0, 505.0), (476.0, 489.0)],
]);
const FACE: Outline = ((410.0, 180.0), &[
    [(440.0, 165.0), (575.0, 165.0), (602.0, 180.0)],
    [(612.0, 220.0), (612.0, 270.0), (600.0, 300.0)],
    [(540.0, 312.0), (470.0, 312.0), (410.0, 300.0)],
    [(400.0, 270.0), (400.0, 220.0), (410.0, 180.0)],
]);
const BEARD: Outline = ((395.0, 225.0), &[
    [(400.0, 268.0), (412.0, 280.0), (432.0, 284.0)],
    [(480.0, 292.0), (530.0, 292.0), (580.0, 284.0)],
    [(598.0, 280.0), (610.0, 262.0), (612.0, 225.0)],
    [(630.0, 260.0), (642.0, 300.0), (630.0, 345.0)],
    [(634.0, 380.0), (604.0, 410.0), (585.0, 405.0)],
    [(565.0, 428.0), (540.0, 430.0), (502.0, 446.0)],
    [(465.0, 430.0), (440.0, 428.0), (425.0, 405.0)],
    [(400.0, 410.0), (368.0, 380.0), (376.0, 345.0)],
    [(362.0, 300.0), (378.0, 260.0), (395.0, 225.0)],
]);
const MOUTH: Outline = ((468.0, 292.0), &[
    [(490.0, 304.0), (520.0, 304.0), (536.0, 292.0)],
    [(534.0, 325.0), (516.0, 336.0), (502.0, 336.0)],
    [(488.0, 336.0), (470.0, 325.0), (468.0, 292.0)],
]);
const TACHE: Outline = ((505.0, 270.0), &[
    [(480.0, 260.0), (450.0, 277.0), (435.0, 268.0)],
    [(425.0, 262.0), (414.0, 262.0), (412.0, 274.0)],
    [(414.0, 300.0), (445.0, 313.0), (470.0, 306.0)],
    [(490.0, 301.0), (500.0, 296.0), (505.0, 288.0)],
    [(510.0, 296.0), (520.0, 301.0), (540.0, 306.0)],
    [(565.0, 313.0), (596.0, 300.0), (598.0, 274.0)],
    [(596.0, 262.0), (585.0, 262.0), (575.0, 268.0)],
    [(560.0, 277.0), (530.0, 260.0), (505.0, 270.0)],
]);
const BRIM: Outline = ((362.0, 215.0), &[
    [(365.0, 160.0), (440.0, 112.0), (512.0, 110.0)],
    [(580.0, 110.0), (640.0, 160.0), (645.0, 215.0)],
    [(645.0, 252.0), (614.0, 250.0), (604.0, 215.0)],
    [(590.0, 185.0), (550.0, 172.0), (505.0, 172.0)],
    [(455.0, 172.0), (415.0, 188.0), (408.0, 215.0)],
    [(395.0, 262.0), (362.0, 255.0), (362.0, 215.0)],
]);
const HAT: Outline = ((512.0, 52.0), &[
    [(570.0, 52.0), (625.0, 105.0), (632.0, 165.0)],
    [(560.0, 130.0), (440.0, 130.0), (368.0, 190.0)],
    [(358.0, 205.0), (357.0, 215.0), (357.0, 228.0)],
    [(345.0, 228.0), (335.0, 222.0), (326.0, 214.0)],
    [(345.0, 170.0), (355.0, 140.0), (385.0, 110.0)],
    [(420.0, 75.0), (470.0, 52.0), (512.0, 52.0)],
]);
const W_BOOT: Outline = ((-42.0, -100.0), &[
    [(-15.0, -104.0), (15.0, -104.0), (42.0, -100.0)],
    [(42.0, -65.0), (45.0, -52.0), (66.0, -44.0)],
    [(86.0, -37.0), (91.0, -20.0), (90.0, -7.0)],
    [(90.0, 0.0), (86.0, 2.0), (80.0, 2.0)],
    [(40.0, 3.0), (0.0, 3.0), (-40.0, 2.0)],
    [(-46.0, 2.0), (-48.0, -4.0), (-47.0, -12.0)],
    [(-45.0, -40.0), (-42.0, -70.0), (-42.0, -100.0)],
]);
const W_CUFF: Outline = ((-52.0, -128.0), &[
    [(-25.0, -138.0), (25.0, -138.0), (52.0, -128.0)],
    [(62.0, -112.0), (62.0, -98.0), (53.0, -80.0)],
    [(25.0, -70.0), (-25.0, -70.0), (-53.0, -80.0)],
    [(-62.0, -98.0), (-62.0, -112.0), (-52.0, -128.0)],
]);
const W_COAT: Outline = ((1225.0, 365.0), &[
    [(1290.0, 350.0), (1370.0, 380.0), (1400.0, 405.0)],
    [(1425.0, 440.0), (1425.0, 490.0), (1418.0, 520.0)],
    [(1420.0, 550.0), (1420.0, 570.0), (1418.0, 590.0)],
    [(1400.0, 615.0), (1250.0, 615.0), (1130.0, 585.0)],
    [(1130.0, 560.0), (1165.0, 530.0), (1178.0, 500.0)],
    [(1175.0, 450.0), (1185.0, 395.0), (1225.0, 365.0)],
]);
const W_HEM: Outline = ((1136.0, 546.0), &[
    [(1200.0, 580.0), (1300.0, 586.0), (1350.0, 582.0)],
    [(1380.0, 580.0), (1405.0, 572.0), (1415.0, 568.0)],
    [(1422.0, 590.0), (1415.0, 615.0), (1400.0, 625.0)],
    [(1370.0, 632.0), (1345.0, 627.0), (1330.0, 618.0)],
    [(1260.0, 622.0), (1180.0, 608.0), (1128.0, 590.0)],
    [(1122.0, 570.0), (1126.0, 552.0), (1136.0, 546.0)],
]);
const W_TRIM: Outline = ((1338.0, 415.0), &[
    [(1356.0, 413.0), (1374.0, 413.0), (1392.0, 415.0)],
    [(1396.0, 480.0), (1394.0, 540.0), (1386.0, 616.0)],
    [(1370.0, 630.0), (1346.0, 628.0), (1334.0, 614.0)],
    [(1344.0, 550.0), (1342.0, 480.0), (1338.0, 415.0)],
]);
const W_BELT: Outline = ((1180.0, 478.0), &[
    [(1250.0, 511.0), (1340.0, 515.0), (1421.0, 508.0)],
    [(1420.0, 520.0), (1420.0, 532.0), (1418.0, 545.0)],
    [(1340.0, 554.0), (1250.0, 547.0), (1174.0, 514.0)],
    [(1176.0, 502.0), (1178.0, 490.0), (1180.0, 478.0)],
]);
const W_BUCKLE: Outline = ((1341.0, 511.0), &[
    [(1360.0, 511.0), (1380.0, 510.0), (1396.0, 508.0)],
    [(1399.0, 525.0), (1397.0, 542.0), (1393.0, 556.0)],
    [(1376.0, 560.0), (1356.0, 561.0), (1339.0, 560.0)],
    [(1335.0, 545.0), (1336.0, 528.0), (1341.0, 511.0)],
]);
const W_HAIR: Outline = ((1205.0, 235.0), &[
    [(1190.0, 262.0), (1140.0, 290.0), (1148.0, 305.0)],
    [(1155.0, 318.0), (1162.0, 315.0), (1168.0, 318.0)],
    [(1156.0, 340.0), (1165.0, 360.0), (1182.0, 360.0)],
    [(1205.0, 362.0), (1225.0, 355.0), (1232.0, 340.0)],
    [(1230.0, 300.0), (1220.0, 265.0), (1205.0, 235.0)],
]);
const W_FACE: Outline = ((1225.0, 200.0), &[
    [(1260.0, 170.0), (1350.0, 150.0), (1385.0, 160.0)],
    [(1398.0, 200.0), (1405.0, 230.0), (1408.0, 255.0)],
    [(1400.0, 295.0), (1260.0, 305.0), (1240.0, 280.0)],
    [(1230.0, 250.0), (1222.0, 225.0), (1225.0, 200.0)],
]);
const W_BEARD: Outline = ((1218.0, 215.0), &[
    [(1222.0, 262.0), (1236.0, 288.0), (1262.0, 290.0)],
    [(1310.0, 300.0), (1370.0, 290.0), (1405.0, 262.0)],
    [(1428.0, 270.0), (1445.0, 290.0), (1446.0, 325.0)],
    [(1450.0, 350.0), (1437.0, 375.0), (1425.0, 385.0)],
    [(1415.0, 412.0), (1395.0, 426.0), (1380.0, 434.0)],
    [(1350.0, 420.0), (1320.0, 420.0), (1300.0, 410.0)],
    [(1260.0, 412.0), (1225.0, 385.0), (1222.0, 360.0)],
    [(1200.0, 345.0), (1205.0, 310.0), (1210.0, 290.0)],
    [(1203.0, 260.0), (1208.0, 235.0), (1218.0, 215.0)],
]);
const W_MOUTH: Outline = ((1316.0, 290.0), &[
    [(1335.0, 294.0), (1360.0, 286.0), (1374.0, 278.0)],
    [(1374.0, 305.0), (1356.0, 318.0), (1343.0, 317.0)],
    [(1330.0, 315.0), (1318.0, 304.0), (1316.0, 290.0)],
]);
const W_TACHE: Outline = ((1352.0, 260.0), &[
    [(1330.0, 260.0), (1300.0, 282.0), (1285.0, 275.0)],
    [(1270.0, 268.0), (1255.0, 275.0), (1250.0, 288.0)],
    [(1260.0, 312.0), (1290.0, 306.0), (1310.0, 301.0)],
    [(1330.0, 296.0), (1345.0, 287.0), (1352.0, 277.0)],
    [(1365.0, 287.0), (1390.0, 289.0), (1405.0, 279.0)],
    [(1420.0, 268.0), (1427.0, 250.0), (1420.0, 238.0)],
    [(1410.0, 234.0), (1400.0, 250.0), (1385.0, 254.0)],
    [(1375.0, 257.0), (1362.0, 256.0), (1352.0, 260.0)],
]);
const W_BRIM: Outline = ((1135.0, 215.0), &[
    [(1140.0, 165.0), (1230.0, 105.0), (1335.0, 95.0)],
    [(1375.0, 95.0), (1398.0, 125.0), (1396.0, 165.0)],
    [(1394.0, 188.0), (1380.0, 186.0), (1374.0, 166.0)],
    [(1364.0, 150.0), (1340.0, 154.0), (1300.0, 166.0)],
    [(1250.0, 181.0), (1225.0, 205.0), (1215.0, 235.0)],
    [(1200.0, 287.0), (1165.0, 285.0), (1148.0, 262.0)],
    [(1137.0, 245.0), (1134.0, 230.0), (1135.0, 215.0)],
]);
const W_HAT: Outline = ((1240.0, 50.0), &[
    [(1290.0, 50.0), (1325.0, 75.0), (1350.0, 98.0)],
    [(1290.0, 100.0), (1200.0, 130.0), (1140.0, 200.0)],
    [(1120.0, 205.0), (1112.0, 230.0), (1104.0, 238.0)],
    [(1092.0, 236.0), (1082.0, 230.0), (1077.0, 222.0)],
    [(1090.0, 170.0), (1110.0, 125.0), (1150.0, 85.0)],
    [(1180.0, 60.0), (1210.0, 50.0), (1240.0, 50.0)],
]);

/// How far a boot reaches to each side of the hip.
fn reach(run: f32) -> f32 {
    80.0 + 24.0 * run
}

/// The part of a round that a boot is on the ground.
fn planted(run: f32) -> f32 {
    0.56 - 0.1 * run
}

/// The way he covers in one round of both legs, in the pet's units: as much as
/// a planted boot goes back, so that it doesn't slide.
pub fn round(run: f32) -> f32 {
    2.0 * reach(run) / planted(run) * UNIT
}

/// A boot at `at` in its round: how far ahead of the hip, how high, and how far
/// it is tipped (degrees; below 0 the toes are up).
fn boot(at: f32, run: f32) -> (f32, f32, f32) {
    let (at, down) = (at.rem_euclid(1.0), planted(run));
    if at < down {
        let k = at / down;
        // It lands on its heel and leaves from its toes.
        let tip = if k < 0.18 { -20.0 * (1.0 - k / 0.18) } else { 34.0 * ((k - 0.7) / 0.3).max(0.0) };
        return (reach(run) * (1.0 - 2.0 * k), 0.0, tip);
    }
    let k = (at - down) / (1.0 - down);
    let s = k * k * (3.0 - 2.0 * k);
    (reach(run) * (2.0 * s - 1.0), (k * PI).sin() * (26.0 + 26.0 * run), 34.0 - 54.0 * s)
}

/// `m` about the point `(x, y)`.
fn about(x: f32, y: f32, sy: f32, degrees: f32) -> windows::Foundation::Numerics::Matrix3x2 {
    times(shift(-x, -y), stand(1.0, sy, degrees, x, y))
}

fn part(i: &Ink, o: Outline, c: Rgba, edge: Rgba) {
    i.line(o.0, o.1, 9.0, edge);
    i.fill(o.0, o.1, i.plain(c));
}

fn fur(i: &Ink, o: Outline) {
    part(i, o, WHITE, FUR_EDGE);
}

/// Red cloth, lit from the upper left.
fn cloth(i: &Ink, o: Outline, middle: (f32, f32), r: f32) {
    let shading = [(0.0, Rgba(0xFF, 0x3A, 0x3F, 0xFF)), (0.5, RED), (1.0, FOLD)];
    i.line(o.0, o.1, 9.0, EDGE);
    i.fill(o.0, o.1, i.shaded(middle, r, (-r * 0.25, -r * 0.35), &shading, 1.0));
}

fn leather(i: &Ink, o: Outline, middle: (f32, f32)) {
    i.line(o.0, o.1, 9.0, LEATHER_EDGE);
    i.fill(o.0, o.1, i.shaded(middle, 82.0, (-10.0, -20.0), &[(0.0, Rgba(0x7A, 0x54, 0x40, 0xFF)), (1.0, LEATHER)], 1.0));
}

/// A ball or a cuff of fur.
fn puff(i: &Ink, x: f32, y: f32, rx: f32, ry: f32) {
    i.dot(x, y, rx + 4.5, ry + 4.5, FUR_EDGE);
    i.dot(x, y, rx, ry, FUR_SHADE);
    i.dot(x - rx * 0.06, y - ry * 0.1, rx * 0.92, ry * 0.88, WHITE);
}

fn belt(i: &Ink, strap: Outline, buckle: Outline) {
    part(i, strap, LEATHER, LEATHER_EDGE);
    i.line(buckle.0, buckle.1, 19.0, BRASS_EDGE);
    i.line(buckle.0, buckle.1, 11.0, BRASS);
}

/// An eye that opens as far as `open` and looks to `gaze`.
fn eye(i: &Ink, at: (f32, f32), r: (f32, f32), open: f32, joy: f32, gaze: (f32, f32)) {
    let ((x, y), (rx, ry)) = (at, r);
    if open > 0.16 {
        i.dot(x, y, rx + 3.0, (ry + 3.0) * open, Rgba(0x8A, 0x5A, 0x48, 0xFF));
        i.dot(x, y, rx, ry * open, WHITE);
        let (px, py) = (x + 2.0 + gaze.0 * 3.0, y + (2.0 + gaze.1 * 3.0) * open);
        i.dot(px, py, rx * 0.74, ry * 0.82 * open, DARK);
        i.dot(px - rx * 0.24, py - ry * 0.32 * open, rx * 0.3, ry * 0.28 * open, WHITE);
    } else {
        let bend = 16.0 * (2.0 * joy - 1.0);
        i.line((x - rx, y + 4.0), &[[(x - rx * 0.5, y + 4.0 - bend), (x + rx * 0.5, y + 4.0 - bend), (x + rx, y + 4.0)]], 8.0, DARK);
    }
}

fn brow(i: &Ink, from: (f32, f32), curve: [(f32, f32); 3]) {
    i.line(from, &[curve], 21.0, FUR_EDGE);
    i.line(from, &[curve], 14.0, WHITE);
}

/// Locks in the beard.
fn locks(i: &Ink, all: &[((f32, f32), [(f32, f32); 3])]) {
    for (from, curve) in all {
        i.line(*from, &[*curve], 5.0, FUR_SHADE);
    }
}

pub fn draw(i: &Ink, pose: &Pose, m: &Moment) {
    let g = m.gait;
    // He turns from the front to the side and back: narrowest in between.
    let turned = (g.up * g.facing.abs()).clamp(0.0, 1.0);
    let wide = 0.7 + 0.6 * (turned - 0.5).abs();
    if turned < 0.5 {
        i.within(times(shift(-505.0, -805.0), stand(UNIT * wide, UNIT, 0.0, 0.0, 0.0)), |i| front(i, pose, m));
    } else {
        i.within(times(shift(-1290.0, -815.0), stand(UNIT * wide * g.facing.signum(), UNIT, 0.0, 0.0, 0.0)), |i| walk(i, pose, m));
    }
}

/// How far his mouth is open: he laughs, unless something saddens him.
fn gape(pose: &Pose) -> f32 {
    ((pose.smile - 0.4) * 8.0).clamp(0.0, 1.0).max(pose.mouth.min(1.0))
}

fn front(i: &Ink, pose: &Pose, m: &Moment) {
    let t = m.time;
    let tread = (t * 9.0).sin() * pose.steps;
    for side in [-1.0, 1.0] {
        let place = if side < 0.0 { stand(1.0, 1.0, 0.0, 0.0, 0.0) } else { stand(-1.0, 1.0, 0.0, 1010.0, 0.0) };
        i.within(times(shift(0.0, -36.0 * (side * tread).max(0.0)), place), |i| {
            part(i, PANTS, RED, EDGE);
            leather(i, BOOT, (410.0, 760.0));
            i.line((346.0, 801.0), &[[(380.0, 804.0), (430.0, 803.0), (462.0, 798.0)]], 7.0, LEATHER_EDGE);
            fur(i, CUFF);
        });
    }
    cloth(i, COAT, (500.0, 470.0), 190.0);
    fur(i, TRIM);
    fur(i, HEM);
    i.line((484.0, 575.0), &[[(484.0, 590.0), (484.0, 605.0), (486.0, 618.0)]], 5.0, FUR_SHADE);
    i.line((535.0, 575.0), &[[(535.0, 590.0), (535.0, 605.0), (533.0, 618.0)]], 5.0, FUR_SHADE);
    belt(i, BELT, BUCKLE);
    on_hip(i);
    // He waves as long as he is well: calmly, and wildly when there is a reason.
    if pose.smile > 0.4 {
        let glad = pose.sparkle.max(pose.hearts).max(pose.notes).clamp(0.0, 1.0);
        waving(i, 5.0 * (t * 1.3).sin() + 14.0 * glad * (t * 9.0).sin());
    } else {
        i.within(stand(-1.0, 1.0, 0.0, 1010.0, 0.0), on_hip);
    }

    for x in [378.0, 630.0] {
        i.dot(x, 275.0, 22.0, 29.0, SKIN_EDGE);
        i.dot(x, 275.0, 17.5, 24.5, EAR);
    }
    i.fill(FACE.0, FACE.1, i.plain(SKIN));
    let open = pose.eyes.clamp(0.0, 1.0) * m.blink;
    for x in [434.0, 578.0] {
        i.dot(x, 268.0, 24.0, 13.0, faded(CHEEK, 0.4 + 0.6 * pose.blush));
    }
    for x in [465.0, 547.0] {
        eye(i, (x, 240.0), (21.0, 24.0), open, pose.joy, m.gaze);
    }
    brow(i, (441.0, 205.0), [(448.0, 193.0), (462.0, 190.0), (476.0, 195.0)]);
    brow(i, (535.0, 195.0), [(549.0, 190.0), (563.0, 193.0), (570.0, 205.0)]);
    fur(i, BEARD);
    locks(i, &[
        ((402.0, 300.0), [(400.0, 330.0), (408.0, 352.0), (420.0, 366.0)]),
        ((440.0, 350.0), [(446.0, 378.0), (456.0, 392.0), (470.0, 402.0)]),
        ((608.0, 300.0), [(610.0, 330.0), (602.0, 352.0), (590.0, 366.0)]),
        ((570.0, 350.0), [(564.0, 378.0), (554.0, 392.0), (540.0, 402.0)]),
        ((502.0, 362.0), [(500.0, 385.0), (502.0, 405.0), (504.0, 420.0)]),
    ]);
    let gape = gape(pose);
    if gape > 0.12 {
        i.within(about(0.0, 292.0, gape, 0.0), |i| {
            i.fill(MOUTH.0, MOUTH.1, i.plain(LIPS));
            i.dot(502.0, 325.0, 20.0, 8.0, TONGUE);
        });
    }
    fur(i, TACHE);
    i.dot(507.0, 262.0, 28.0, 20.0, SKIN_EDGE);
    i.dot(507.0, 262.0, 24.0, 16.5, NOSE);
    i.dot(500.0, 256.0, 8.0, 4.5, NOSE_LIGHT);
    cloth(i, HAT, (500.0, 120.0), 170.0);
    i.line((395.0, 122.0), &[[(375.0, 145.0), (362.0, 175.0), (350.0, 205.0)]], 6.0, FOLD);
    fur(i, BRIM);
    puff(i, 317.0, 247.0, 33.0, 33.0);
}

/// The arm at the left, its hand on the hip.
fn on_hip(i: &Ink) {
    let sleeve = [[(325.0, 415.0), (285.0, 455.0), (335.0, 490.0)]];
    i.line((388.0, 408.0), &sleeve, 85.0, EDGE);
    i.line((388.0, 408.0), &sleeve, 76.0, RED);
    i.dot(366.0, 522.0, 46.0, 40.0, EDGE);
    i.dot(366.0, 522.0, 41.5, 35.5, MITTEN);
    i.within(stand(1.0, 1.0, -22.0, 338.0, 484.0), |i| puff(i, 0.0, 0.0, 45.0, 29.0));
}

/// The other arm, held up; below the elbow it is turned by `degrees`.
fn waving(i: &Ink, degrees: f32) {
    const FINGERS: [(f32, f32); 5] = [(697.0, 252.0), (727.0, 246.0), (754.0, 256.0), (771.0, 284.0), (668.0, 292.0)];
    let upper = [[(640.0, 425.0), (668.0, 432.0), (692.0, 420.0)]];
    let lower = [[(698.0, 405.0), (704.0, 390.0), (706.0, 375.0)]];
    let palm = (722.0, 318.0);
    let elbow = about(690.0, 418.0, 1.0, degrees);
    i.line((612.0, 408.0), &upper, 81.0, EDGE);
    i.within(elbow, |i| {
        i.line((690.0, 418.0), &lower, 81.0, EDGE);
        FINGERS.iter().for_each(|f| i.line(palm, &[[palm, *f, *f]], 32.0, EDGE));
        i.dot(palm.0, palm.1, 43.0, 44.0, EDGE);
        FINGERS.iter().for_each(|f| i.line(palm, &[[palm, *f, *f]], 23.0, RED));
        i.dot(palm.0, palm.1, 38.0, 39.0, RED);
        i.line((690.0, 418.0), &lower, 72.0, RED);
    });
    i.line((612.0, 408.0), &upper, 72.0, RED);
    i.within(elbow, |i| i.within(stand(1.0, 1.0, 18.0, 706.0, 364.0), |i| puff(i, 0.0, 0.0, 44.0, 27.0)));
}

fn walk(i: &Ink, pose: &Pose, m: &Moment) {
    let g = m.gait;
    // Highest as one leg passes the other; the head follows a little later.
    let bob = |later: f32| (5.0 + 7.0 * g.run) * (2.0 * TAU * (g.phase + later) + 0.9).cos();
    let up = bob(0.0);
    // Each arm swings against the leg on its side.
    let swing = (TAU * g.phase).cos() * (30.0 + 14.0 * g.run);
    arm(i, (1385.0, 425.0 - up), -swing, true);
    leg(i, (1300.0, 600.0 - up), boot(g.phase + 0.5, g.run), true);
    leg(i, (1280.0, 600.0 - up), boot(g.phase, g.run), false);
    i.within(shift(0.0, -up), |i| {
        cloth(i, W_COAT, (1290.0, 470.0), 190.0);
        fur(i, W_TRIM);
        fur(i, W_HEM);
        i.line((1337.0, 585.0), &[[(1335.0, 598.0), (1333.0, 608.0), (1333.0, 617.0)]], 5.0, FUR_SHADE);
        belt(i, W_BELT, W_BUCKLE);
    });
    arm(i, (1222.0, 412.0 - up), swing, false);
    let nod = times(about(1300.0, 380.0, 1.0, 1.6 * (TAU * g.phase).sin()), shift(0.0, -bob(-0.07)));
    i.within(nod, |i| walking_head(i, pose, m));
}

/// A leg from the hip to a boot (see `boot`).
fn leg(i: &Ink, hip: (f32, f32), (ahead, high, tip): (f32, f32, f32), far: bool) {
    let (x, y) = (hip.0 + ahead, 815.0 - high);
    // It tips over its toes or its heel, whichever is on the ground.
    let over = if tip > 0.0 { 88.0 } else { -45.0 };
    let (s, c) = (tip * PI / 180.0).sin_cos();
    let at = |up: f32| (x + over - over * c + up * s, y - over * s - up * c);
    let (ankle, sole) = (at(100.0), at(0.0));
    let knee = ((hip.0 + ankle.0) / 2.0 + 14.0 + high * 0.5, (hip.1 + ankle.1) / 2.0);
    let limb = [[(knee.0, knee.1 - 15.0), (knee.0, knee.1 + 15.0), ankle]];
    i.line(hip, &limb, 97.0, EDGE);
    i.line(hip, &limb, 88.0, if far { FAR_RED } else { RED });
    i.within(stand(1.0, 1.0, tip, sole.0, sole.1), |i| {
        if far { part(i, W_BOOT, FAR_LEATHER, LEATHER_EDGE) } else { leather(i, W_BOOT, (10.0, -50.0)) }
        i.line((-42.0, -7.0), &[[(0.0, -5.0), (40.0, -5.0), (84.0, -8.0)]], 7.0, LEATHER_EDGE);
        fur(i, W_CUFF);
    });
}

/// An arm that hangs from `shoulder`, turned by `degrees`: below 0 to the front,
/// where the elbow bends more.
fn arm(i: &Ink, shoulder: (f32, f32), degrees: f32, far: bool) {
    let (sleeve, mitten) = if far { (FAR_RED, FAR_MITTEN) } else { (RED, MITTEN) };
    let elbow = stand(1.0, 1.0, -(24.0 + 40.0 * (-degrees / 44.0).max(0.0)), 0.0, 52.0);
    let upper = [[(-4.0, 20.0), (-4.0, 35.0), (0.0, 52.0)]];
    let lower = [[(0.0, 10.0), (0.0, 20.0), (0.0, 28.0)]];
    i.within(stand(1.0, 1.0, degrees, shoulder.0, shoulder.1), |i| {
        i.line((0.0, 0.0), &upper, 83.0, EDGE);
        i.within(elbow, |i| {
            i.line((0.0, 0.0), &lower, 83.0, EDGE);
            i.dot(3.0, 78.0, 41.0, 40.0, EDGE);
            i.dot(3.0, 78.0, 36.5, 35.5, mitten);
            i.line((0.0, 0.0), &lower, 74.0, sleeve);
        });
        i.line((0.0, 0.0), &upper, 74.0, sleeve);
        i.within(elbow, |i| puff(i, 0.0, 40.0, 43.0, 24.0));
    });
}

fn walking_head(i: &Ink, pose: &Pose, m: &Moment) {
    fur(i, W_HAIR);
    i.fill(W_FACE.0, W_FACE.1, i.plain(SKIN));
    let blush = faded(CHEEK, 0.4 + 0.6 * pose.blush);
    i.dot(1270.0, 266.0, 22.0, 12.0, blush);
    i.dot(1396.0, 240.0, 9.0, 9.0, blush);
    let open = pose.eyes.clamp(0.0, 1.0) * m.blink;
    let gaze = (m.gaze.0 * m.gait.facing.signum(), m.gaze.1);
    eye(i, (1295.0, 231.0), (19.0, 24.0), open, pose.joy, gaze);
    eye(i, (1366.0, 218.0), (14.0, 22.0), open, pose.joy, gaze);
    brow(i, (1263.0, 196.0), [(1270.0, 184.0), (1284.0, 179.0), (1297.0, 183.0)]);
    brow(i, (1352.0, 170.0), [(1361.0, 165.0), (1372.0, 167.0), (1379.0, 175.0)]);
    fur(i, W_BEARD);
    locks(i, &[
        ((1236.0, 300.0), [(1234.0, 335.0), (1244.0, 358.0), (1258.0, 372.0)]),
        ((1282.0, 350.0), [(1290.0, 378.0), (1302.0, 392.0), (1318.0, 400.0)]),
        ((1415.0, 310.0), [(1422.0, 335.0), (1418.0, 355.0), (1408.0, 370.0)]),
        ((1365.0, 350.0), [(1374.0, 372.0), (1378.0, 392.0), (1378.0, 410.0)]),
    ]);
    i.dot(1192.0, 285.0, 24.0, 30.0, SKIN_EDGE);
    i.dot(1192.0, 285.0, 19.5, 25.5, EAR);
    let gape = gape(pose);
    if gape > 0.12 {
        i.within(about(0.0, 288.0, gape, 0.0), |i| {
            i.fill(W_MOUTH.0, W_MOUTH.1, i.plain(LIPS));
            i.dot(1347.0, 306.0, 14.0, 7.0, TONGUE);
        });
    }
    fur(i, W_TACHE);
    i.dot(1353.0, 245.0, 25.0, 19.5, SKIN_EDGE);
    i.dot(1353.0, 245.0, 21.0, 16.0, NOSE);
    i.dot(1347.0, 239.0, 7.0, 4.0, NOSE_LIGHT);
    cloth(i, W_HAT, (1230.0, 110.0), 170.0);
    i.line((1150.0, 105.0), &[[(1125.0, 135.0), (1110.0, 170.0), (1098.0, 210.0)]], 6.0, FOLD);
    fur(i, W_BRIM);
    // The ball at the hat's tip swings with his steps.
    let swing = 6.0 * (2.0 * TAU * m.gait.phase - 0.8).sin();
    puff(i, 1070.0 + swing * 0.5, 266.0 + swing, 38.0, 38.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_boot_on_the_ground_stays_where_it_is() {
        for run in [0.0, 0.5, 1.0] {
            let mut down = 0;
            for n in 0..100 {
                let (a, b) = (boot(n as f32 / 100.0, run), boot((n + 1) as f32 / 100.0, run));
                assert!((a.0 - b.0).abs() < 8.0 && (a.1 - b.1).abs() < 7.0 && (a.2 - b.2).abs() < 5.0, "no boot jumps: {a:?} {b:?}");
                if a.1 == 0.0 && b.1 == 0.0 && n < 44 {
                    down += 1;
                    assert!(((a.0 - b.0) * UNIT - round(run) / 100.0).abs() < 0.001, "it slides");
                }
            }
            assert!(down > 40);
        }
    }

    #[test]
    fn one_boot_is_always_down() {
        for n in 0..100 {
            let at = n as f32 / 100.0;
            assert!(boot(at, 0.0).1.min(boot(at + 0.5, 0.0).1) == 0.0);
        }
    }
}
