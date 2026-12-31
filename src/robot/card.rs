//! What the robot says: a speech bubble of its own beside it, with its tail
//! towards the robot, who it is from, when it came and quick answers.

use std::time::{Duration, Instant};

use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Foundation::TimeSpan;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionDrawingSurface, SpriteVisual};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::DirectWrite::{DWRITE_TEXT_METRICS, IDWriteTextLayout};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, HWND_TOPMOST, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ShowWindow};
use windows::core::{HSTRING, Interface, Result};

use super::words::{Button, Card as Words};
use crate::config::{Rgba, Theme};
use crate::layout::{RectF, RectI};
use crate::render::device::RenderDevice;
use crate::ui::hover::animations_on;
use crate::ui::painter::{Align, Painter, TextCache, TextStyle, draw_on};
use crate::window::overlay::set_click_through;

/// Around the bubble, for its shadow and its tail (DIP).
pub const MARGIN: f32 = 12.0;
/// How far the tail reaches out of the bubble.
pub const TAIL: f32 = 9.0;
/// The words are as wide as they need to be, up to this.
const MOST_W: f32 = 250.0;
const LEAST_W: f32 = 132.0;
/// What a coding agent would do is wider, in letters of one width.
const CODE_W: f32 = 312.0;
const CODE_SIZE: f32 = 12.0;
const CODE_ROW: f32 = 16.0;
const CODE_PAD: f32 = 7.0;
/// So many lines of a message; a longer one ends with "…".
const LINES: usize = 8;
/// The window's size at the most.
const ROOM: (f32, f32) = (CODE_W + 2.0 * (PAD_X + MARGIN), 308.0);
const RADIUS: f32 = 18.0;
const PAD_X: f32 = 15.0;
const PAD_Y: f32 = 11.0;
const FROM_H: f32 = 16.0;
const TITLE_H: f32 = 19.0;
const LINE_H: f32 = 18.0;
const BUTTON_H: f32 = 28.0;
/// A click this soon was meant for something else.
const TOO_SOON: Duration = Duration::from_millis(700);
/// It pops out of the tail.
const POP_MS: i64 = 240;
const FADE_MS: i64 = 140;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Button(Button),
    /// The words: opens what they are about.
    Words,
}

/// The bubble as drawn: the window's size (DIP) and what can be pressed.
#[derive(Clone, Debug, Default)]
struct Drawn {
    size: (f32, f32),
    hits: Vec<(RectF, Hit)>,
}

pub struct Card {
    pub hwnd: HWND,
    _target: DesktopWindowTarget,
    visual: SpriteVisual,
    surface: CompositionDrawingSurface,
    /// What it says, and whether the robot is to its right.
    said: Option<(Words, bool)>,
    drawn: Drawn,
    lit: Option<usize>,
    at: RectI,
    pub seen: bool,
    /// Since when it has said this.
    since: Instant,
}

impl Drop for Card {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn faint(c: Rgba, a: u8) -> Rgba {
    Rgba(c.0, c.1, c.2, a)
}

fn is_light(c: Rgba) -> bool {
    0.299 * f32::from(c.0) + 0.587 * f32::from(c.1) + 0.114 * f32::from(c.2) > 140.0
}

/// Black or white, whichever reads better on `c`.
fn on(c: Rgba) -> Rgba {
    if is_light(c) { Rgba(0x10, 0x10, 0x12, 0xFF) } else { Rgba(0xFF, 0xFF, 0xFF, 0xFF) }
}

/// The outline of the bubble `r`, its tail at the bottom right, or left.
fn outline(r: RectF, tail_right: bool) -> Vec<Vector2> {
    // Worked out with the tail at the right; `x` counts from the other side.
    let (w, h) = (r.w, r.h);
    let mut pts: Vec<(f32, f32)> = Vec::with_capacity(64);
    let arc = |pts: &mut Vec<(f32, f32)>, cx: f32, cy: f32, from: f32, to: f32| {
        for i in 0..=12 {
            let a = (from + (to - from) * i as f32 / 12.0).to_radians();
            pts.push((cx + RADIUS * a.cos(), cy + RADIUS * a.sin()));
        }
    };
    let curve = |pts: &mut Vec<(f32, f32)>, a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)| {
        for i in 1..=12 {
            let t = i as f32 / 12.0;
            let u = 1.0 - t;
            let at = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
            pts.push((at(a.0, b.0, c.0, d.0), at(a.1, b.1, c.1, d.1)));
        }
    };
    arc(&mut pts, RADIUS, RADIUS, 180.0, 270.0);
    arc(&mut pts, w - RADIUS, RADIUS, 270.0, 360.0);
    let (side, tip) = ((w, h - RADIUS), (w + TAIL, h));
    pts.push(side);
    curve(&mut pts, side, (w, h - 8.0), (w + 2.5, h - 2.5), tip);
    let back = (w - RADIUS + RADIUS * 58f32.to_radians().cos(), h - RADIUS + RADIUS * 58f32.to_radians().sin());
    curve(&mut pts, tip, (w + 3.0, h + 0.8), (w - 3.5, h - 0.4), back);
    arc(&mut pts, w - RADIUS, h - RADIUS, 58.0, 90.0);
    arc(&mut pts, RADIUS, h - RADIUS, 90.0, 180.0);
    pts.into_iter().map(|(x, y)| Vector2 { x: r.x + if tail_right { x } else { w - x }, y: r.y + y }).collect()
}

/// Words on up to so many lines, with "…" at the end if there are more.
struct Lines<'a> {
    text: &'a str,
    style: TextStyle,
    laid: Option<IDWriteTextLayout>,
    h: f32,
}

impl<'a> Lines<'a> {
    fn new(p: &Painter, text: &'a str, w: f32, line: f32, most: usize, style: TextStyle) -> Lines<'a> {
        if text.is_empty() {
            return Lines { text, style, laid: None, h: 0.0 };
        }
        let fits = |s: &str| {
            let mut m = DWRITE_TEXT_METRICS::default();
            let l = p.lines(s, w, &style).filter(|l| unsafe { l.GetMetrics(&mut m) }.is_ok())?;
            (m.height <= most as f32 * line + 2.0).then_some((l, m.height.max(line)))
        };
        let laid = fits(text).or_else(|| {
            // As much as there is room for; far more than that is never tried.
            let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).take(most * 90).collect();
            let cut = |n: usize| format!("{}…", text[..ends[n]].trim_end());
            let n = (1..ends.len()).collect::<Vec<_>>().partition_point(|n| fits(&cut(*n)).is_some());
            fits(&cut(n))
        });
        let (laid, h) = laid.map_or((None, line), |(l, h)| (Some(l), h));
        Lines { text, style, laid, h }
    }

    fn draw(&self, p: &mut Painter, x: f32, y: f32, w: f32) {
        match &self.laid {
            Some(l) => p.draw_lines(l, x, y, self.style.color),
            None => p.text(self.text, RectF { x, y, w, h: self.h }, &self.style),
        }
    }
}

/// Draws the bubble; `lit`: the button under the pointer.
fn draw(p: &mut Painter, c: &Words, icon: Option<&ID2D1Bitmap1>, lit: Option<usize>, tail_right: bool) -> Drawn {
    let theme = p.theme.clone();
    let dark = is_light(theme.text);
    let from = TextStyle { size: 11.5, weight: 650, color: theme.accent, ..TextStyle::default() };
    let when = TextStyle { size: 11.0, color: theme.subtext, ..TextStyle::default() };
    let title = TextStyle { size: 14.0, weight: 600, color: theme.text, ..TextStyle::default() };
    let body = TextStyle { size: 13.0, color: if c.title.is_empty() { theme.text } else { faint(theme.text, 0xD0) }, ..TextStyle::default() };
    let label = |ink| TextStyle { size: 12.5, weight: 600, color: ink, align: Align::Center, ..TextStyle::default() };

    // As wide as the widest of its parts.
    let whens = p.text_width(&c.time, &when).ceil();
    let froms = p.text_width(&c.from, &from).ceil() + 20.0;
    let wide: Vec<f32> = c.buttons.iter().map(|b| (p.text_width(b.label(), &label(theme.text)).ceil() + 26.0).max(58.0)).collect();
    let row = wide.iter().sum::<f32>() + 8.0 * wide.len().saturating_sub(1) as f32;
    let long = c.text.lines().map(|l| p.text_width(l, &body).ceil() + 1.0).fold(0.0, f32::max);
    let w = [froms + whens + 14.0, p.text_width(&c.title, &title).ceil() + 1.0, long, row].into_iter().fold(LEAST_W, f32::max).min(MOST_W);
    // Much to read is wider, too.
    let much = c.text.lines().map(|l| (p.text_width(l, &body) / MOST_W).ceil().max(1.0)).sum::<f32>() > 3.0;
    let w = if !c.code.is_empty() || (much && long > MOST_W) { CODE_W } else { w };
    let code_h = if c.code.is_empty() { 0.0 } else { 5.0 + 2.0 * CODE_PAD + CODE_ROW * c.code.len() as f32 + if c.text.is_empty() { 0.0 } else { 4.0 } };
    let (title, body) = (Lines::new(p, &c.title, w, TITLE_H, 2, title), Lines::new(p, &c.text, w, LINE_H, LINES, body));
    let words_h = FROM_H + 4.0 + title.h + code_h + if body.h > 0.0 { 1.0 + body.h } else { 0.0 };
    let h = 2.0 * PAD_Y + words_h + if c.buttons.is_empty() { 0.0 } else { 9.0 + BUTTON_H };
    let bubble = RectF { x: MARGIN, y: MARGIN, w: w + 2.0 * PAD_X, h };

    let mut edge = outline(bubble, tail_right);
    let fill = if dark { Rgba(0x2D, 0x30, 0x39, 0xFF) } else { Rgba(0xFF, 0xFF, 0xFF, 0xFF) };
    // The shadow is the bubble's alone: the tail's would end at the window's edge.
    for i in 1..=8 {
        let out = 1.25 * i as f32;
        let r = RectF { y: bubble.y + 1.5, ..bubble }.inset(-out);
        p.round_rect_stroke(r, RADIUS + out, 2.0 * out, Rgba(0, 0, 0, 0x06));
    }
    p.fill_polygon(&edge, fill);
    edge.extend(edge.first().copied());
    p.stroke(&edge, 1.0, faint(theme.text, if dark { 0x2E } else { 0x1C }));

    // Who it is from, and when it came.
    let (x, mut y) = (bubble.x + PAD_X, bubble.y + PAD_Y);
    let pic = RectF { x, y, w: FROM_H, h: FROM_H };
    match icon {
        Some(bmp) => p.scaled_image(bmp, pic),
        None => p.icon(c.glyph, pic, 13.0, theme.accent),
    }
    p.text(&c.from, RectF { x: x + 21.0, y, w: (w - 21.0 - whens - 8.0).max(0.0), h: FROM_H }, &from);
    p.text(&c.time, RectF { x: x + w - whens - 1.0, y, w: whens + 1.0, h: FROM_H }, &when);
    y += FROM_H + 4.0;
    title.draw(p, x, y, w);
    y += title.h + 1.0;
    if !c.code.is_empty() {
        let code = TextStyle { size: CODE_SIZE, color: theme.text, mono: true, ..TextStyle::default() };
        let r = RectF { x, y: y + 4.0, w, h: 2.0 * CODE_PAD + CODE_ROW * c.code.len() as f32 };
        p.round_rect(r, 8.0, faint(theme.text, 0x12));
        for (i, row) in c.code.iter().enumerate() {
            p.text(row, RectF { x: x + CODE_PAD, y: r.y + CODE_PAD + CODE_ROW * i as f32, w: w - CODE_PAD, h: CODE_ROW }, &code);
        }
        y += code_h;
    }
    if body.h > 0.0 {
        body.draw(p, x, y, w);
    }

    let mut hits = Vec::new();
    let (mut at, end) = (x, x + w);
    let y = bubble.y + h - PAD_Y - BUTTON_H;
    for (i, b) in c.buttons.iter().enumerate() {
        let r = RectF { x: at, y, w: wide[i].min(end - at).max(0.0), h: BUTTON_H };
        let ink = if i == 0 { on(theme.accent) } else { theme.text };
        if i == 0 {
            p.round_rect(r, BUTTON_H / 2.0, theme.accent);
        } else {
            p.round_rect_stroke(r, BUTTON_H / 2.0, 1.2, faint(theme.text, 0x55));
        }
        if lit == Some(i) {
            p.round_rect(r, BUTTON_H / 2.0, faint(ink, 0x24));
        }
        p.text(b.label(), r, &label(ink));
        hits.push((r, Hit::Button(*b)));
        at += r.w + 8.0;
    }
    if c.buttons.iter().any(|b| matches!(b, Button::Open | Button::Review)) {
        hits.push((RectF { h: PAD_Y + words_h + 4.0, ..bubble }, Hit::Words));
    }
    Drawn { size: (bubble.w + 2.0 * MARGIN, h + 2.0 * MARGIN), hits }
}

fn room(scale: f32) -> (i32, i32) {
    ((ROOM.0 * scale).ceil() as i32, (ROOM.1 * scale).ceil() as i32)
}

impl Card {
    pub fn new(hwnd: HWND, dev: &RenderDevice, scale: f32) -> Result<Card> {
        let made = (|| {
            let interop: ICompositorDesktopInterop = dev.compositor.cast()?;
            let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, true)? };
            let visual = dev.compositor.CreateSpriteVisual()?;
            target.SetRoot(&visual)?;
            let surface = super::new_surface(dev, &visual, room(scale))?;
            visual.SetOpacity(0.0)?;
            Ok((target, visual, surface))
        })();
        match made {
            Ok((_target, visual, surface)) => Ok(Card { hwnd, _target, visual, surface, said: None, drawn: Drawn::default(), lit: None, at: RectI::default(), seen: false, since: Instant::now() }),
            Err(e) => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                Err(e)
            }
        }
    }

    /// Drawn anew with the next words: the colours or the language are others.
    pub fn stale(&mut self) {
        self.said = None;
    }

    /// The app whose picture it shows.
    pub fn app(&self) -> Option<&str> {
        self.said.as_ref()?.0.app.as_deref()
    }

    pub fn rescale(&mut self, dev: &RenderDevice, scale: f32) {
        match super::new_surface(dev, &self.visual, room(scale)) {
            Ok(s) => self.surface = s,
            Err(e) => crate::log::debug(&format!("sizing the robot's message failed: {e}")),
        }
        (self.said, self.at) = (None, RectI::default());
    }

    /// Its window's size (px).
    pub fn size(&self, scale: f32) -> (i32, i32) {
        ((self.drawn.size.0 * scale).round() as i32, (self.drawn.size.1 * scale).round() as i32)
    }

    /// Says `words`, with the robot to the right of it or to the left.
    pub fn say(&mut self, words: &Words, robot_right: bool, dev: &RenderDevice, text: &TextCache, theme: &Theme, scale: f32) -> Result<()> {
        if self.said.as_ref().is_some_and(|(w, r)| w == words && *r == robot_right) {
            return Ok(());
        }
        let new = self.said.as_ref().is_none_or(|(w, _)| w.title != words.title);
        self.lit = None;
        self.since = Instant::now();
        self.said = Some((words.clone(), robot_right));
        self.paint(dev, text, theme, scale)?;
        if new && self.seen { self.pop(scale) } else { Ok(()) }
    }

    fn paint(&mut self, dev: &RenderDevice, text: &TextCache, theme: &Theme, scale: f32) -> Result<()> {
        let Some((words, right)) = &self.said else { return Ok(()) };
        let icon = words.app.as_deref().and_then(crate::ui::app_icons::get);
        let (lit, mut out) = (self.lit, Drawn::default());
        let done = draw_on(&self.surface, &dev.dwrite, text, theme, scale, |p| out = draw(p, words, icon.as_ref(), lit, *right));
        if done.is_err() {
            self.said = None;
        }
        self.drawn = out;
        done
    }

    pub fn place(&mut self, r: RectI) -> Result<()> {
        if r == self.at {
            return Ok(());
        }
        self.at = r;
        unsafe { SetWindowPos(self.hwnd, None, r.left, r.top, r.width(), r.height(), SWP_NOACTIVATE | SWP_NOZORDER) }
    }

    /// Grows out of the end of its tail.
    fn pop(&self, scale: f32) -> Result<()> {
        if !animations_on() {
            return self.visual.SetScale(Vector3 { x: 1.0, y: 1.0, z: 1.0 });
        }
        let right = self.said.as_ref().is_some_and(|s| s.1);
        let x = if right { self.drawn.size.0 - MARGIN + TAIL } else { MARGIN - TAIL };
        self.visual.SetCenterPoint(Vector3 { x: x * scale, y: (self.drawn.size.1 - MARGIN) * scale, z: 0.0 })?;
        let a = self.visual.Compositor()?.CreateVector3KeyFrameAnimation()?;
        for (at, v) in [(0.0, 0.55), (0.65, 1.025), (1.0, 1.0)] {
            a.InsertKeyFrame(at, Vector3 { x: v, y: v, z: 1.0 })?;
        }
        a.SetDuration(TimeSpan { duration: POP_MS * 10_000 })?;
        self.visual.StartAnimation(&HSTRING::from("Scale"), &a)
    }

    fn fade(&self, to: f32) -> Result<()> {
        if !animations_on() {
            self.visual.StopAnimation(&HSTRING::from("Opacity"))?;
            return self.visual.SetOpacity(to);
        }
        let a = self.visual.Compositor()?.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, to)?;
        a.SetDuration(TimeSpan { duration: FADE_MS * 10_000 })?;
        self.visual.StartAnimation(&HSTRING::from("Opacity"), &a)
    }

    /// Shows it or fades it out; `gone` puts the window away afterwards.
    pub fn see(&mut self, on: bool, scale: f32) {
        if on == self.seen {
            return;
        }
        self.seen = on;
        self.since = Instant::now();
        set_click_through(self.hwnd, !on);
        let _ = self.fade(if on { 1.0 } else { 0.0 });
        if on {
            let _ = self.pop(scale);
            unsafe {
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), self.at.left, self.at.top, self.at.width(), self.at.height(), SWP_NOACTIVATE);
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }

    pub fn gone(&self) {
        if !self.seen {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    /// There long enough to have been read.
    pub fn settled(&self) -> bool {
        self.since.elapsed() >= TOO_SOON
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.drawn.hits.iter().find(|h| h.0.contains(x, y)).map(|h| h.1)
    }

    /// Lights the button the pointer (DIP) is over.
    pub fn light(&mut self, at: Option<(f32, f32)>, dev: &RenderDevice, text: &TextCache, theme: &Theme, scale: f32) {
        let over = |h: &(RectF, Hit)| at.is_some_and(|(x, y)| h.0.contains(x, y)) && matches!(h.1, Hit::Button(_));
        let lit = self.drawn.hits.iter().position(over);
        if lit != std::mem::replace(&mut self.lit, lit)
            && let Err(e) = self.paint(dev, text, theme, scale)
        {
            crate::log::debug(&format!("drawing the robot's message failed: {e}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mind::Alert;
    use super::super::words;
    use super::*;
    use crate::calendar::meeting::Step;

    fn asks(text: &str, whole: bool) -> Alert {
        let ask = super::super::ask::tests::ask(text, whole);
        Alert::Approval { key: "ask:1".into(), agent: "Claude".into(), about: ask.project.clone(), aumid: None, at_ms: 0, ask: Some(ask) }
    }

    /// Every kind of card, drawn into pictures (see `shot`).
    pub fn all() -> Vec<(&'static str, Alert)> {
        let mail = |text: &str| Alert::Mail { id: 1, at: 0, from: "Priya".into(), text: text.into(), aumid: String::new(), app: "Mail".into() };
        let message = |title: &str, text: &str| Alert::Message { ids: vec![1], at: 0, app: "WhatsApp".into(), title: title.into(), text: text.into(), aumid: String::new() };
        let long = "The client has moved the review to Thursday, so we need the new screens and the numbers for November by Wednesday evening. ";
        vec![
            ("meeting", Alert::Meeting { what: "Design review with the whole product team".into(), at: 1005, link: Some("https://zoom.us/j/1".into()), step: Step::Soon }),
            ("approval", Alert::Approval { key: "a".into(), agent: "Claude".into(), about: "desktop-suite".into(), aumid: None, at_ms: 0, ask: None }),
            ("ask", asks("git push origin main", true)),
            ("ask-long", asks("cargo build --locked --release --target x86_64-pc-windows-msvc && cp target/release/asterdock.exe dist/\ngit status --short\n漢字のファイル名をもつ長い行もここに入ります、二行になります", true)),
            ("ask-more", asks(&"W".repeat(900), true)),
            ("ask-hidden", asks("ls \\u{202e}txt.exe", false)),
            ("mail", mail("December invoice")),
            ("mail-long", mail("December invoice\nHi, please find the invoice for December attached. It is due on the 15th; let me know if anything is missing.")),
            ("message", message("Amit", "Are you coming?")),
            ("message-chat", message("Design team", "Amit: Hello\nAmit: Are you there?\nPriya: One moment, still in the other call")),
            ("message-long", message("Amit", long.repeat(2).trim())),
            ("message-more", message("A group with a very long name that says what all of it is about and more", &long.repeat(6))),
            ("message-word", message("Amit", &"W".repeat(900))),
            ("message-lines", message("Amit", &"漢字\n".repeat(30))),
            ("todo", Alert::Todo { text: "Pay rent".into(), key: 1 }),
            ("hello", words::hello(9 * 60, &[630, 700, 800], 1, None)),
            ("done", Alert::Finished { agent: "Claude".into(), project: "desktop-suite".into(), note: None }),
        ]
    }

    #[test]
    fn every_message_fits_and_its_buttons_can_be_pressed() {
        for (name, a) in all() {
            let c = words::Card { time: "12:05".into(), ..words::card(&a, 1000) };
            assert!(!c.from.is_empty() && !c.title.is_empty(), "{name}");
            for right in [true, false] {
                let mut d = Drawn::default();
                let side = if right { "" } else { "-left" };
                crate::ui::painter::shot::take(&format!("robot-card-{name}{side}"), ROOM.0 as u32, ROOM.1 as u32, |p| d = draw(p, &c, None, None, right));
                let (w, h) = d.size;
                assert!(w <= ROOM.0 && h <= ROOM.1, "{name}: {w} x {h}");
                // Yes only to what is seen in full.
                assert_eq!(c.buttons.contains(&Button::Allow), matches!(name, "ask" | "ask-long"), "{name}");
                for (r, hit) in &d.hits {
                    assert!(r.x >= MARGIN && r.x + r.w <= w - MARGIN && r.y + r.h <= h - MARGIN, "{name}: {hit:?} {r:?}");
                }
                let buttons: Vec<Button> = d.hits.iter().filter_map(|h| if let Hit::Button(b) = h.1 { Some(b) } else { None }).collect();
                assert_eq!(buttons, c.buttons, "{name}");
            }
        }
    }

    #[test]
    fn the_tail_points_at_the_robot() {
        let r = RectF { x: MARGIN, y: MARGIN, w: 200.0, h: 80.0 };
        let far = |right: bool| {
            let pts = outline(r, right);
            let x = |pick: fn(f32, f32) -> f32, from| pts.iter().map(|p| p.x).fold(from, pick);
            (x(f32::min, f32::MAX), x(f32::max, f32::MIN))
        };
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
        assert!(near(far(true), (r.x, r.x + r.w + TAIL)));
        assert!(near(far(false), (r.x - TAIL, r.x + r.w)));
    }
}
