//! The wheel's face: the apps' icons round it, a line between each two, the
//! chosen slice lit with the accent along its edge, and in the darker centre
//! the chosen window's title.

use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use super::ring::{Ring, wrapped};
use crate::config::Rgba;
use crate::i18n::tr;
use crate::layout::RectF;
use crate::ui::painter::{Align, Painter, TextStyle};

const APP_GLYPH: char = '\u{ECAA}';
const LINE: u8 = 0x1E;
const LIT: u8 = 0x26;
/// The accent along the chosen slice: its width, and how far it keeps from
/// the wheel's edge and the slice's ends.
const ARC: f32 = 3.5;
const ARC_IN: f32 = 4.0;
const DOT: f32 = 2.25;
/// From an icon to the middle of what is under it.
const UNDER: f32 = 9.0;
const COUNT: f32 = 11.5;
const COUNT_H: f32 = 16.0;
const TITLE: f32 = 13.0;
const TITLE_H: f32 = 18.0;
const TITLE_LINES: usize = 3;

/// An app on the wheel.
pub struct Face {
    pub icon: Option<ID2D1Bitmap1>,
    pub windows: usize,
}

/// What is chosen: which app, and its window's title and number (from 0).
pub struct Chosen<'a> {
    pub app: usize,
    pub title: &'a str,
    pub window: usize,
}

fn with(c: Rgba, a: u8) -> Rgba {
    Rgba(c.0, c.1, c.2, a)
}

/// Light words are on dark glass.
fn is_dark(text: Rgba) -> bool {
    u32::from(text.0) + u32::from(text.1) + u32::from(text.2) > 3 * 0x80
}

pub fn draw(p: &mut Painter, ring: &Ring, faces: &[Face], chosen: &Chosen) {
    let theme = p.theme.clone();
    let c = ring.outer();

    p.fill_polygon(&ring.slice(chosen.app), with(theme.text, LIT));
    if ring.slices > 1 {
        for i in 0..ring.slices {
            let (from, _) = ring.span(i);
            p.stroke(&[ring.at(from, ring.inner), ring.at(from, c)], 1.0, with(theme.text, LINE));
        }
    }
    // Its round ends stay inside the slice.
    let r = c - ARC_IN;
    let (from, to) = ring.span(chosen.app);
    let end = if ring.slices > 1 { (ARC + 2.0) / r } else { 0.0 };
    p.stroke(&ring.arc((from + end, to - end), r), ARC, theme.accent);

    p.circle(c, c, ring.inner, if is_dark(theme.text) { Rgba(0, 0, 0, 0x5C) } else { Rgba(0xFF, 0xFF, 0xFF, 0x8C) });

    let count = TextStyle { size: COUNT, weight: 600, color: theme.text, align: Align::Center, ..TextStyle::default() };
    for (i, f) in faces.iter().enumerate() {
        let at = ring.slot(i);
        // The icon and what is under it are in the middle together.
        let slot = RectF { x: at.x - ring.icon / 2.0, y: at.y - ring.icon / 2.0 - UNDER / 2.0, w: ring.icon, h: ring.icon };
        match &f.icon {
            Some(icon) => p.crisp_image(icon, slot),
            None => p.icon(APP_GLYPH, slot, ring.icon * 0.7, theme.subtext),
        }
        let y = slot.y + slot.h + UNDER;
        if f.windows > 1 {
            p.text(&f.windows.to_string(), RectF { x: at.x - 20.0, y: y - COUNT_H / 2.0, w: 40.0, h: COUNT_H }, &count);
        } else {
            p.circle(at.x, y, DOT, theme.accent);
        }
    }

    // The title in the centre, and which of the app's windows it is.
    let several = faces.get(chosen.app).filter(|f| f.windows > 1).map(|f| format!("{} / {}", chosen.window + 1, f.windows));
    let title = TextStyle { size: TITLE, weight: 600, color: theme.text, align: Align::Center, ellipsis: true, ..TextStyle::default() };
    let words = if chosen.title.trim().is_empty() { tr("Untitled window") } else { chosen.title };
    // As wide as the circle is at the block's top and bottom.
    let half = (TITLE_LINES as f32 * TITLE_H + if several.is_some() { COUNT_H + 4.0 } else { 0.0 }) / 2.0;
    let w = 2.0 * (ring.inner * ring.inner - half * half).max(0.0).sqrt() - 8.0;
    let lines = wrapped(words, TITLE_LINES, |s| p.text_width(s, &title) <= w);
    let h = lines.len() as f32 * TITLE_H + if several.is_some() { COUNT_H + 4.0 } else { 0.0 };
    let mut y = c - h / 2.0;
    for l in &lines {
        p.text(l, RectF { x: c - w / 2.0, y, w, h: TITLE_H }, &title);
        y += TITLE_H;
    }
    if let Some(s) = several {
        p.text(&s, RectF { x: c - w / 2.0, y: y + 4.0, w, h: COUNT_H }, &TextStyle { size: COUNT, color: theme.subtext, align: Align::Center, ..TextStyle::default() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::painter::shot;

    fn wheel(name: &str, windows: &[usize], chosen: Chosen) {
        let ring = Ring::new(windows.len(), 1080.0);
        let looks = [('\u{E774}', 0x2B7CD3), ('\u{E8A5}', 0x185ABD), ('\u{E715}', 0xC43E1C), ('\u{E8D6}', 0x1DB954), ('\u{E8B7}', 0xE8A33D), ('\u{E943}', 0x7B4FD0), ('\u{E8F1}', 0x2F8F83)];
        shot::take(name, ring.size as u32, ring.size as u32, |p| {
            let px = crate::taskbar::icons::native_icon_px(ring.icon, 2.0) as u32;
            let faces: Vec<Face> = windows
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    let (glyph, c): (char, u32) = looks[i % looks.len()];
                    let colour = Rgba((c >> 16) as u8, (c >> 8) as u8, c as u8, 0xFF);
                    // The last has none to show.
                    Face { icon: (i + 1 < windows.len() || i == 0).then(|| shot::app_icon(p, px, glyph, colour)), windows: *n }
                })
                .collect();
            // The glass itself, which the window gives.
            p.circle(ring.outer(), ring.outer(), ring.outer(), Rgba(0x3A, 0x40, 0x48, 0xFF));
            draw(p, &ring, &faces, &chosen);
        });
    }

    /// NP_SHOTS=folder writes them there.
    #[test]
    fn pictures() {
        wheel("wheel-seven", &[2, 1, 1, 1, 3, 1, 1], Chosen { app: 1, title: "Budget for next year.docx - Word", window: 0 });
        wheel("wheel-several", &[2, 1, 1, 1, 3, 1, 1], Chosen { app: 4, title: "Holiday pictures from the mountains and the sea - File Explorer", window: 1 });
        wheel("wheel-one", &[1], Chosen { app: 0, title: "", window: 0 });
        wheel("wheel-two", &[1, 12], Chosen { app: 1, title: "Inbox", window: 9 });
        wheel("wheel-many", &[1; 24], Chosen { app: 7, title: "Song", window: 0 });
    }
}
