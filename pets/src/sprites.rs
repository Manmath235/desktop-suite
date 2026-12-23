//! The frames, as art/pack.py wrote them, and drawing them at any size.
use crate::clips::CLIPS;
use crate::world::{Ball, Pet, Sign};

static DATA: &[u8] = include_bytes!("../res/pets.bin");

struct Cut {
    at: usize,
    len: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}
struct Set {
    pal: Vec<[f32; 4]>,
    cuts: Vec<Cut>,
}
/// The kitten, the puppy, and the small things: signs and ball.
pub struct Art {
    sets: Vec<Set>,
    body: &'static [u8],
}

/// A picture in premultiplied BGRA.
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

/// The room about a pet, in frame pixels: its foot stands at FOOT.
pub const ROOM: (f32, f32) = (240., 300.);
pub const FOOT: (f32, f32) = (120., 275.);
pub const BALL: f32 = 54.;

fn u32_at(d: &[u8], i: usize) -> usize {
    u32::from_le_bytes(d[i..i + 4].try_into().unwrap()) as usize
}
fn u16_at(d: &[u8], i: usize) -> usize {
    u16::from_le_bytes(d[i..i + 2].try_into().unwrap()) as usize
}

impl Default for Art {
    fn default() -> Self {
        Self::new()
    }
}

impl Art {
    pub fn new() -> Art {
        let head = u32_at(DATA, 0);
        let mut i = 4;
        let mut sets = vec![];
        for _ in 0..3 {
            let n = u32_at(DATA, i);
            i += 4;
            let pal = DATA[i..i + 1024].chunks(4).map(|c| [c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32]).collect();
            i += 1024;
            let mut cuts = vec![];
            for _ in 0..n {
                cuts.push(Cut { at: u32_at(DATA, i), len: u32_at(DATA, i + 4), x: u16_at(DATA, i + 8), y: u16_at(DATA, i + 10), w: u16_at(DATA, i + 12), h: u16_at(DATA, i + 14) });
                i += 16;
            }
            sets.push(Set { pal, cuts });
        }
        Art { sets, body: &DATA[4 + head..] }
    }
    pub fn frames(&self, set: usize) -> usize {
        self.sets[set].cuts.len()
    }
    /// Draws a frame with its corner at x, y (frame pixels) and `s` screen
    /// pixels to one of its own, each the mean of what it covers.
    #[allow(clippy::too_many_arguments)]
    fn put(&self, c: &mut Canvas, set: usize, n: usize, x: f32, y: f32, s: f32, flip: Option<f32>, alpha: f32) {
        let set = &self.sets[set];
        let k = &set.cuts[n];
        let idx = miniz_oxide::inflate::decompress_to_vec_zlib(&self.body[k.at..k.at + k.len]).expect("a frame");
        let left = match flip {
            Some(w) => x + w - (k.x + k.w) as f32,
            None => x + k.x as f32,
        } * s;
        let top = (y + k.y as f32) * s;
        // what each screen pixel covers, across and down
        let spans = |from: f32, n: usize, max: usize| -> Vec<(usize, Vec<(usize, f32)>)> {
            let a = from.floor().max(0.) as usize;
            let b = ((from + n as f32 * s).ceil().max(0.) as usize).min(max);
            (a..b)
                .map(|p| {
                    let (u, v) = ((p as f32 - from) / s, (p as f32 + 1. - from) / s);
                    let mut o = vec![];
                    for q in u.floor().max(0.) as usize..(v.ceil().max(0.) as usize).min(n) {
                        let part = (v.min(q as f32 + 1.) - u.max(q as f32)) * s;
                        if part > 0.001 {
                            o.push((q, part));
                        }
                    }
                    (p, o)
                })
                .collect()
        };
        let across = spans(left, k.w, c.w);
        for (py, rows) in spans(top, k.h, c.h) {
            for (px, cols) in &across {
                let mut a = [0f32; 4];
                for &(r, wr) in &rows {
                    for &(q, wq) in cols {
                        let q = if flip.is_some() { k.w - 1 - q } else { q };
                        let i = idx[r * k.w + q] as usize;
                        if i > 0 {
                            for z in 0..4 {
                                a[z] += set.pal[i][z] * wr * wq;
                            }
                        }
                    }
                }
                if a[3] > 0.4 {
                    let o = (py * c.w + px) * 4;
                    let under = 1. - (a[3] * alpha / 255.).min(1.);
                    for z in 0..4 {
                        c.px[o + z] = (a[z] * alpha + c.px[o + z] as f32 * under + 0.5).min(255.) as u8;
                    }
                }
            }
        }
    }
    /// A pet and its signs in its room.
    pub fn pet(&self, which: usize, p: &Pet, s: f32) -> Canvas {
        let mut c = canvas(ROOM.0, ROOM.1, s);
        let n = CLIPS[..p.clip].iter().map(|c| c.n).sum::<usize>() + p.frame;
        let (x, flip) = if p.dir > 0. { (FOOT.0 - 110., None) } else { (FOOT.0 - 114., Some(224.)) };
        self.put(&mut c, which, n, x, FOOT.1 - 204., s, flip, 1.);
        let low = ["sleep", "lie", "doze"].contains(&CLIPS[p.clip].name);
        for m in &p.marks {
            let k = match m.sign {
                Sign::Heart => 0,
                Sign::Z => 1,
                Sign::Bang => 2,
                Sign::Note => 3,
                Sign::Spark => 4,
            };
            let (w, h) = (self.sets[2].cuts[k].w as f32, self.sets[2].cuts[k].h as f32);
            let (x, y) = if m.sign == Sign::Spark {
                (p.dir * 74., 60. + 20. * m.age)
            } else {
                (p.dir * 30. + m.side * (18. + 6. * (m.age * 4.).sin()), if low { 125. } else { 180. } + 34. * m.age)
            };
            let alpha = ((1.8 - m.age) * 2.5).min(m.age * 8.).clamp(0., 1.);
            self.put(&mut c, 2, k, FOOT.0 + x - w / 2., FOOT.1 - y - h, s, None, alpha);
        }
        c
    }
    pub fn ball(&self, b: &Ball, s: f32) -> Canvas {
        let mut c = canvas(BALL, BALL, s);
        let k = 5 + ball_frame(b);
        self.put(&mut c, 2, k, 1., 1., s, None, b.alpha.clamp(0., 1.));
        c
    }
}
pub fn ball_frame(b: &Ball) -> usize {
    ((b.turn / (std::f32::consts::TAU / 8.)).round() as i32).rem_euclid(8) as usize
}
fn canvas(w: f32, h: f32, s: f32) -> Canvas {
    let (w, h) = ((w * s).ceil() as usize, (h * s).ceil() as usize);
    Canvas { w, h, px: vec![0; w * h * 4] }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_frame_of_every_clip_is_there() {
        let a = Art::new();
        let n: usize = CLIPS.iter().map(|c| c.n).sum();
        assert_eq!((a.frames(0), a.frames(1), a.frames(2)), (n, n, 13));
    }
    /// Nothing is cut off at the edge of a pet's window, at any size or side.
    #[test]
    fn every_frame_fits_in_its_room() {
        let a = Art::new();
        let mut w = crate::world::World::new(900., 1);
        for (which, dir) in [(0, 1.), (0, -1.), (1, 1.), (1, -1.)] {
            for (k, c) in CLIPS.iter().enumerate() {
                for f in 0..c.n {
                    let p = &mut w.pets[which];
                    (p.clip, p.frame, p.dir) = (k, f, dir);
                    let c = a.pet(which, p, 0.35);
                    let mut edge = (0..c.w).flat_map(|x| [x, (c.h - 1) * c.w + x]).chain((0..c.h).flat_map(|y| [y * c.w, y * c.w + c.w - 1]));
                    assert!(edge.all(|i| c.px[i * 4 + 3] < 12), "{} {f} of {which}", CLIPS[k].name);
                    assert!(c.px.chunks(4).all(|p| p[0].max(p[1]).max(p[2]) <= p[3].saturating_add(1)));
                }
            }
        }
    }
    /// Every size on every scaling of Windows, 100 to 350 %.
    #[test]
    fn draws_at_any_size() {
        let a = Art::new();
        let w = crate::world::World::new(900., 1);
        for size in [0.45, 0.62, 0.8, 1.05] {
            for dpi in [1., 1.25, 1.5, 1.75, 2., 2.5, 3., 3.5] {
                let c = a.pet(1, &w.pets[1], size * dpi);
                assert_eq!(c.px.len(), c.w * c.h * 4);
                let full = c.px.chunks(4).filter(|p| p[3] > 250).count() as f32 / (c.w * c.h) as f32;
                assert!((0.2..0.45).contains(&full), "{full} at {size} x {dpi}");
            }
        }
    }
}
