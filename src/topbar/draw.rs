//! The pills' pictures: glass comes from the compositor, the rest from here.
//! Each drawing says how wide its pill is and what can be clicked in it.

use super::data::{Links, Next, Sky};
use crate::config::{Rgba, TempUnit};
use crate::i18n::tr;
use crate::layout::RectF;
use crate::panels::PanelId;
use crate::taskbar::bar::{Net, net_look};
use crate::ui::painter::{Align, Painter, TextStyle};
use crate::widgets::sky;
use crate::widgets::weather::{Trouble, degrees_unit, fahrenheit};

/// Heights of the status pill and of the two with two lines (DIP).
pub const STATUS_H: f32 = 40.0;
pub const INFO_H: f32 = 52.0;
pub const INFO_R: f32 = 18.0;
/// The widest any pill gets (DIP): its drawing has room for it.
pub const MOST_W: f32 = 600.0;

pub const GREEN: Rgba = Rgba(0x5F, 0xE0, 0x8A, 0xFF);
const RED: Rgba = Rgba(0xFF, 0x7A, 0x7A, 0xFF);
/// At or under this the battery is red.
const LOW: u8 = 20;

const TEXT: f32 = 12.5;
const SIDE: f32 = 16.0;
const ICON: f32 = 14.0;
/// Between two things of one group, and around the line between groups.
const GAP: f32 = 10.0;
const LINE_GAP: f32 = 11.0;
const EVENT_TEXT_MOST: f32 = 190.0;

const GLYPH_BLUETOOTH: char = '\u{E702}';
const GLYPH_BOLT: char = '\u{E945}';
const GLYPH_CALENDAR: char = '\u{E787}';

/// What a click opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Tab(PanelId),
    Controls,
    /// Windows' own Task Manager.
    TaskManager,
    /// The meeting of the event shown.
    Join,
}

/// A drawn pill.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub w: f32,
    /// How wide it would be with all the room it wants.
    pub full: f32,
    pub hits: Vec<(RectF, Hit)>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Status {
    pub time: String,
    pub date: Option<String>,
    pub net: Option<Net>,
    pub bluetooth: Option<bool>,
    pub battery: Option<(u8, bool)>,
    pub cpu: Option<u8>,
    pub ram: Option<u8>,
}

impl Status {
    pub fn links(&mut self, l: Option<Links>, network: bool, bluetooth: bool) {
        self.net = l.filter(|_| network).map(|l| l.net);
        self.bluetooth = l.filter(|_| bluetooth).and_then(|l| l.bluetooth);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Date,
    Time,
    Net,
    Bluetooth,
    Battery,
    Cpu,
    Ram,
}

impl Part {
    fn group(self) -> u8 {
        match self {
            Part::Date => 0,
            Part::Time => 1,
            Part::Net | Part::Bluetooth | Part::Battery => 2,
            Part::Cpu | Part::Ram => 3,
        }
    }

    fn hit(self) -> Hit {
        match self {
            Part::Date | Part::Time => Hit::Tab(PanelId::Calendar),
            Part::Net | Part::Bluetooth | Part::Battery => Hit::Controls,
            Part::Cpu | Part::Ram => Hit::TaskManager,
        }
    }
}

/// Where each part begins, and the pill's width.
fn arrange(parts: &[(Part, f32)]) -> (Vec<f32>, f32) {
    let mut x = SIDE;
    let mut at = Vec::with_capacity(parts.len());
    for (i, (part, w)) in parts.iter().enumerate() {
        if i > 0 {
            x += if parts[i - 1].0.group() == part.group() { GAP } else { 2.0 * LINE_GAP };
        }
        at.push(x);
        x += w;
    }
    (at, x + SIDE)
}

/// Leaves out what matters least until the pill is no wider than `most`. The
/// time always stays.
fn fit(mut parts: Vec<(Part, f32)>, most: f32) -> Vec<(Part, f32)> {
    for gone in [&[Part::Cpu, Part::Ram][..], &[Part::Bluetooth], &[Part::Date], &[Part::Battery], &[Part::Net]] {
        if arrange(&parts).1 <= most {
            break;
        }
        parts.retain(|(p, _)| !gone.contains(p));
    }
    parts
}

fn faint(c: Rgba, a: u8) -> Rgba {
    Rgba(c.0, c.1, c.2, a)
}

/// The thin light edge every pill has.
fn edge(p: &mut Painter, w: f32, h: f32, radius: f32) {
    let c = faint(p.theme.text, 0x26);
    p.round_rect_stroke(RectF { x: 0.0, y: 0.0, w, h }, radius, 1.0, c);
}

const BATTERY_W: f32 = 24.0;

/// A small battery, as full as it is.
fn battery(p: &mut Painter, x: f32, mid: f32, percent: u8, charging: bool) {
    let text = p.theme.text;
    let shell = RectF { x, y: mid - 5.5, w: BATTERY_W - 2.5, h: 11.0 };
    p.round_rect_stroke(shell, 3.2, 1.2, faint(text, 0xB0));
    p.round_rect(RectF { x: x + BATTERY_W - 1.8, y: mid - 2.0, w: 1.8, h: 4.0 }, 0.9, faint(text, 0xB0));
    let inner = shell.inset(2.3);
    let c = if charging { GREEN } else if percent <= LOW { RED } else { text };
    p.round_rect(RectF { w: (inner.w * f32::from(percent.min(100)) / 100.0).max(1.5), ..inner }, 1.4, c);
}

pub fn status(p: &mut Painter, s: &Status, most: f32) -> Drawn {
    let theme = p.theme.clone();
    let plain = TextStyle { size: TEXT, color: theme.text, ..TextStyle::default() };
    let bold = TextStyle { size: TEXT + 0.5, weight: 600, ..plain };
    let wide = |p: &Painter, t: &str, st: &TextStyle| p.text_width(t, st).ceil() + 1.0;
    let percent = |n: u8| format!("{n}%");
    let load = |name: &str, n: u8| format!("{name} {n}%");
    // Room for two digits, so the pill keeps its width as the number moves.
    let load_w = |p: &Painter, name: &str, n: u8| 12.0 + wide(p, &load(name, n), &plain).max(wide(p, &load(name, 88), &plain));

    let mut parts = Vec::new();
    if let Some(d) = &s.date {
        parts.push((Part::Date, wide(p, d, &plain)));
    }
    parts.push((Part::Time, wide(p, &s.time, &bold)));
    if s.net.is_some() {
        parts.push((Part::Net, ICON + 2.0));
    }
    if s.bluetooth.is_some() {
        parts.push((Part::Bluetooth, ICON));
    }
    if let Some((n, charging)) = s.battery {
        parts.push((Part::Battery, BATTERY_W + 5.0 + wide(p, &percent(n), &plain) + if charging { 13.0 } else { 0.0 }));
    }
    if let Some(n) = s.cpu {
        parts.push((Part::Cpu, load_w(p, tr("CPU"), n)));
    }
    if let Some(n) = s.ram {
        parts.push((Part::Ram, load_w(p, tr("RAM"), n)));
    }
    let full = arrange(&parts).1;
    let parts = fit(parts, most);
    let (at, w) = arrange(&parts);
    let mid = STATUS_H / 2.0;
    let mut hits: Vec<(RectF, Hit, u8)> = Vec::new();
    for (i, (&(part, pw), &x)) in parts.iter().zip(&at).enumerate() {
        let r = RectF { x, y: 0.0, w: pw, h: STATUS_H };
        match part {
            Part::Date => p.text(s.date.as_deref().unwrap_or_default(), r, &plain),
            Part::Time => p.text(&s.time, r, &bold),
            Part::Net => {
                if let Some(n) = s.net {
                    let (glyph, c) = net_look(n, &theme);
                    p.icon(glyph, r, ICON, c);
                    if n == Net::Offline {
                        p.stroke(&[v(x + 2.5, mid + 6.0), v(x + pw - 2.5, mid - 6.0)], 1.4, RED);
                    }
                }
            }
            Part::Bluetooth => p.icon(GLYPH_BLUETOOTH, r, ICON - 0.5, if s.bluetooth == Some(true) { theme.text } else { faint(theme.subtext, 0x80) }),
            Part::Battery => {
                if let Some((n, charging)) = s.battery {
                    battery(p, x, mid, n, charging);
                    let tx = x + BATTERY_W + 5.0;
                    p.text(&percent(n), RectF { x: tx, w: pw - BATTERY_W - 5.0, ..r }, &plain);
                    if charging {
                        p.icon(GLYPH_BOLT, RectF { x: x + pw - 11.0, w: 11.0, ..r }, 10.5, GREEN);
                    }
                }
            }
            Part::Cpu | Part::Ram => {
                let (name, n, c) = if part == Part::Cpu { (tr("CPU"), s.cpu, GREEN) } else { (tr("RAM"), s.ram, theme.accent) };
                p.circle(x + 3.0, mid + 0.5, 3.0, c);
                p.text(&load(name, n.unwrap_or(0)), RectF { x: x + 12.0, w: pw - 12.0, ..r }, &plain);
            }
        }
        if i > 0 && parts[i - 1].0.group() != part.group() {
            p.round_rect(RectF { x: x - LINE_GAP - 0.5, y: mid - 8.0, w: 1.0, h: 16.0 }, 0.0, faint(theme.text, 0x33));
        }
        // One light for a whole group.
        match hits.last_mut() {
            Some((h, _, g)) if *g == part.group() => h.w = x + pw + 7.0 - h.x,
            _ => hits.push((RectF { x: x - 7.0, y: 6.0, w: pw + 14.0, h: STATUS_H - 12.0 }, part.hit(), part.group())),
        }
    }
    edge(p, w, STATUS_H, STATUS_H / 2.0);
    Drawn { w, full, hits: hits.into_iter().map(|(r, h, _)| (r, h)).collect() }
}

fn v(x: f32, y: f32) -> windows::Foundation::Numerics::Vector2 {
    windows::Foundation::Numerics::Vector2 { x, y }
}

/// The least room for the words' part beside a button to join.
const JOIN_LEAST: f32 = 120.0;
const JOIN_H: f32 = 28.0;

fn join_style() -> TextStyle {
    TextStyle { size: 12.5, weight: 600, align: Align::Center, ..TextStyle::default() }
}

/// A picture and two lines beside it.
fn info(p: &mut Painter, title: &str, words: &str, colour: Rgba, most: f32, hit: Hit, picture: impl FnOnce(&mut Painter, RectF)) -> Drawn {
    info_with(p, title, words, colour, most, hit, 0.0, picture)
}

/// The same with a button to join, `chip` wide, at its end; 0: without.
#[allow(clippy::too_many_arguments)]
fn info_with(p: &mut Painter, title: &str, words: &str, colour: Rgba, most: f32, hit: Hit, chip: f32, picture: impl FnOnce(&mut Painter, RectF)) -> Drawn {
    const PICTURE: f32 = 28.0;
    const LEFT: f32 = 14.0;
    const BETWEEN: f32 = 11.0;
    let head = TextStyle { size: 13.0, weight: 600, color: p.theme.text, ..TextStyle::default() };
    let small = TextStyle { size: 11.5, color: colour, ..TextStyle::default() };
    let want = (p.text_width(title, &head).max(p.text_width(words, &small)).ceil() + 1.0).min(EVENT_TEXT_MOST);
    // The button sits as far from the end as from the top.
    let inset = (INFO_H - JOIN_H) / 2.0;
    let end = if chip > 0.0 { BETWEEN + chip + inset } else { SIDE };
    let around = LEFT + PICTURE + BETWEEN + end;
    let tw = want.min((most - around).max(0.0));
    let w = around + tw;
    picture(p, RectF { x: LEFT, y: (INFO_H - PICTURE) / 2.0, w: PICTURE, h: PICTURE });
    let x = LEFT + PICTURE + BETWEEN;
    p.text(title, RectF { x, y: 8.0, w: tw, h: 18.0 }, &head);
    p.text(words, RectF { x, y: 26.0, w: tw, h: 17.0 }, &small);
    edge(p, w, INFO_H, INFO_R);
    let mut hits = vec![(RectF { x: 0.0, y: 0.0, w, h: INFO_H }, hit)];
    if chip > 0.0 {
        let b = RectF { x: w - inset - chip, y: inset, w: chip, h: JOIN_H };
        p.round_rect(b, JOIN_H / 2.0, GREEN);
        p.text(tr("Join"), b, &TextStyle { color: Rgba(0x08, 0x24, 0x12, 0xFF), ..join_style() });
        hits[0].0.w = b.x - BETWEEN / 2.0;
        hits.push((b, Hit::Join));
    }
    Drawn { w, full: around + want, hits }
}

pub fn weather(p: &mut Painter, s: &Sky, units: TempUnit, most: f32) -> Drawn {
    let soft = p.theme.subtext;
    let (title, words) = match s {
        Sky::Is(r) => (degrees_unit(r.now, fahrenheit(units, &r.country)), tr(r.words)),
        Sky::Unknown(Trouble::NotLocated) => (tr("Weather").into(), tr("Choose your town")),
        Sky::Waiting => (tr("Weather").into(), tr("Looking outside…")),
        Sky::Unknown(Trouble::NoSuchPlace) => (tr("Weather").into(), tr("No place by that name")),
        Sky::Unknown(Trouble::Offline) => (tr("Weather").into(), tr("Unavailable")),
    };
    info(p, &title, words, soft, most, Hit::Tab(PanelId::Widgets), |p, r| match s {
        Sky::Is(w) => sky::draw(p, r, w.sky, w.is_day),
        // Not a sky that could be taken for today's.
        _ => p.icon('\u{E707}', r, 19.0, soft),
    })
}

pub fn event(p: &mut Painter, n: Option<&Next>, most: f32) -> Drawn {
    let (soft, accent) = (p.theme.subtext, p.theme.accent);
    let hit = Hit::Tab(PanelId::Calendar);
    let icon = |p: &mut Painter, r: RectF| p.icon(GLYPH_CALENDAR, r, 20.0, p.theme.text);
    match n {
        Some(n) => {
            let colour = if n.on { accent } else { soft };
            // Its room comes off the words' room, unless hardly any is left.
            let chip = p.text_width(tr("Join"), &join_style()).ceil() + 26.0;
            if n.link.is_none() || most < chip + JOIN_LEAST {
                return info(p, &n.title, &n.when, colour, most, hit, icon);
            }
            info_with(p, &n.title, &n.when, colour, most, hit, chip, icon)
        }
        None => info(p, tr("Nothing planned"), tr("In the next 7 days"), soft, most, hit, icon),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::painter::shot;
    use crate::widgets::sky::Sky as Picture;
    use crate::widgets::weather::Report;

    fn full() -> Status {
        Status { time: "09:41".into(), date: Some("Tue, 23 Dec".into()), net: Some(Net::Wifi(Some(4))), bluetooth: Some(true), battery: Some((82, false)), cpu: Some(6), ram: Some(41) }
    }

    fn drawn(w: u32, f: impl FnOnce(&mut Painter) -> Drawn) -> Drawn {
        let mut out = Drawn::default();
        shot::drawn(&shot::device(), (w, 60), 1.0, (0, 0), Rgba(0x15, 0x1D, 0x2D, 0xFF), |p| out = f(p));
        out
    }

    #[test]
    fn a_narrow_pill_keeps_the_time_and_loses_the_least_important_first() {
        let all = drawn(600, |p| status(p, &full(), MOST_W));
        assert_eq!(all.w, all.full);
        assert_eq!(all.hits.len(), 4, "date, time, connections, load");
        let less = drawn(600, |p| status(p, &full(), all.w - 1.0));
        assert_eq!((less.hits.len(), less.full), (3, all.full));
        assert!(!less.hits.iter().any(|h| h.1 == Hit::TaskManager));
        let least = drawn(600, |p| status(p, &full(), 10.0));
        assert_eq!(least.hits.len(), 1);
        assert!(least.w > 60.0 && least.w < 120.0);
    }

    #[test]
    fn what_the_pc_doesnt_have_is_left_out() {
        let bare = drawn(600, |p| status(p, &Status { time: "09:41".into(), ..Status::default() }, MOST_W));
        assert_eq!(bare.hits.len(), 1);
    }

    #[test]
    fn what_can_be_clicked_is_inside_the_pill_and_apart() {
        let d = drawn(600, |p| status(p, &full(), MOST_W));
        for (r, _) in &d.hits {
            assert!(r.x >= 0.0 && r.x + r.w <= d.w && r.y >= 0.0 && r.y + r.h <= STATUS_H, "{r:?}");
        }
        assert!(d.hits.windows(2).all(|w| w[0].0.x + w[0].0.w <= w[1].0.x));
    }

    #[test]
    fn the_pill_keeps_its_width_as_the_load_moves() {
        let w = |cpu| drawn(600, |p| status(p, &Status { cpu: Some(cpu), ..full() }, MOST_W)).w;
        assert_eq!(w(3), w(77));
    }

    #[test]
    fn a_long_title_is_cut_and_a_tight_place_cuts_more() {
        let n = Next { title: "A very long planning meeting about absolutely everything at once".into(), when: "Today · 11:00 – 11:30".into(), on: false, link: None };
        let d = drawn(600, |p| event(p, Some(&n), MOST_W));
        assert!(d.w <= EVENT_TEXT_MOST + 70.0);
        assert_eq!(drawn(600, |p| event(p, Some(&n), 150.0)).w, 150.0);
    }

    #[test]
    fn a_meeting_has_a_button_to_join_apart_from_the_rest() {
        let n = Next { title: "Team sync with a rather long name".into(), when: "Today · 11:00 – 11:30".into(), on: false, link: Some("https://zoom.us/j/1".into()) };
        for most in [MOST_W, 220.0] {
            let d = drawn(600, |p| event(p, Some(&n), most));
            assert!(d.w <= most);
            let [(rest, Hit::Tab(PanelId::Calendar)), (join, Hit::Join)] = d.hits[..] else { panic!("{:?}", d.hits) };
            assert!(rest.x + rest.w <= join.x && join.x + join.w < d.w && rest.w > 60.0);
        }
        // No room: the event is still there to click.
        assert_eq!(drawn(600, |p| event(p, Some(&n), 131.0)).hits.len(), 1);
    }

    #[test]
    fn pictures() {
        let report = |now, sky, words, is_day| Sky::Is(Box::new(Report { place: "Pune".into(), country: "IN".into(), now, feels: now, sky, words, is_day, days: Vec::new() }));
        shot::take("topbar", 640, 340, |p| {
            let ctx = p.ctx.clone();
            let mut at = windows_numerics(&ctx);
            let mut put = |p: &mut Painter, x: f32, y: f32, f: &mut dyn FnMut(&mut Painter) -> Drawn| {
                let was = at;
                at.m31 = was.m31 + x * was.m11;
                at.m32 = was.m32 + y * was.m22;
                unsafe { p.ctx.SetTransform(&at) };
                f(p);
                at = was;
                unsafe { p.ctx.SetTransform(&at) };
            };
            put(p, 10.0, 10.0, &mut |p| status(p, &full(), MOST_W));
            put(p, 10.0, 60.0, &mut |p| status(p, &Status { battery: Some((94, true)), bluetooth: Some(false), date: None, ..full() }, MOST_W));
            put(p, 10.0, 110.0, &mut |p| status(p, &Status { battery: Some((12, false)), net: Some(Net::Offline), time: "10:24 PM".into(), ..full() }, 300.0));
            put(p, 10.0, 160.0, &mut |p| weather(p, &report(14.0, Picture::Partly, "Partly cloudy", true), TempUnit::Auto, MOST_W));
            put(p, 200.0, 160.0, &mut |p| event(p, Some(&Next { title: "Team sync".into(), when: "Today · 11:00 – 11:30".into(), on: false, link: None }), MOST_W));
            put(p, 420.0, 160.0, &mut |p| event(p, Some(&Next { title: "Design review with everyone".into(), when: "Now · until 11:30".into(), on: true, link: None }), 200.0));
            put(p, 10.0, 220.0, &mut |p| weather(p, &Sky::Unknown(Trouble::NotLocated), TempUnit::Auto, MOST_W));
            put(p, 220.0, 220.0, &mut |p| event(p, None, MOST_W));
            put(p, 400.0, 220.0, &mut |p| event(p, Some(&Next { title: "Team sync".into(), when: "Today · 11:00 – 11:30".into(), on: false, link: Some("https://zoom.us/j/1".into()) }), 236.0));
            put(p, 10.0, 280.0, &mut |p| weather(p, &Sky::Unknown(Trouble::Offline), TempUnit::Auto, MOST_W));
            put(p, 220.0, 280.0, &mut |p| weather(p, &report(-3.0, Picture::Snow, "Snow", false), TempUnit::Auto, MOST_W));
        });
    }

    fn windows_numerics(ctx: &windows::Win32::Graphics::Direct2D::ID2D1DeviceContext) -> windows::Foundation::Numerics::Matrix3x2 {
        let mut m = Default::default();
        unsafe { ctx.GetTransform(&mut m) };
        m
    }
}
