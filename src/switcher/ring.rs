//! What the wheel shows and what is chosen on it (pure): the open windows,
//! most recent first, grouped by app; a slice for each app, the first at the
//! top and the rest clockwise.

use std::f32::consts::TAU;

use windows::Foundation::Numerics::Vector2;

use crate::layout::RectF;
use crate::taskbar::tasks::{TaskWindow, window_key};

/// The wheel's size (DIP) with up to `ROOMY` apps; more make it grow.
const SIZE: f32 = 500.0;
const ROOMY: usize = 16;
const GROW: f32 = 12.0;
const LARGEST: f32 = 600.0;
const SMALLEST: f32 = 320.0;
/// Space kept between the wheel and the screen's edges.
const MARGIN: f32 = 24.0;
/// The centre's part of the radius: a window's picture has to be made out.
const CENTRE: f32 = 0.56;
/// The picture in it, as parts of the centre's radius: half its width, and
/// its top and bottom from the middle.
const PICTURE: (f32, f32, f32) = (0.74, -0.54, 0.36);
/// An icon's size, and how much of its slice it takes at the most.
const ICON: f32 = 44.0;
const ICON_LEAST: f32 = 16.0;
const ICON_SHARE: f32 = 0.66;
/// How many windows are remembered in the order they were used.
const REMEMBERED: usize = 256;

/// Which windows were in front, the latest first. Windows' own order doesn't
/// say: one that is always on top comes first there, however old.
#[derive(Default)]
pub struct Recent(Vec<isize>);

impl Recent {
    pub fn new(windows: Vec<isize>) -> Recent {
        Recent(windows)
    }

    pub fn note(&mut self, h: isize) {
        if self.0.first() != Some(&h) {
            self.0.retain(|w| *w != h);
            self.0.insert(0, h);
            self.0.truncate(REMEMBERED);
        }
    }

    pub fn latest(&self) -> Option<isize> {
        self.0.first().copied()
    }

    /// `windows` by when they were last used. As with Windows' Alt+Tab the
    /// minimised ones come last; one never seen in front keeps its place
    /// after those that were.
    pub fn sort(&self, windows: &mut [TaskWindow], minimised: impl Fn(isize) -> bool) {
        windows.sort_by_cached_key(|w| (minimised(w.hwnd), self.0.iter().position(|h| *h == w.hwnd).unwrap_or(usize::MAX)));
    }
}

/// An app and its windows, the most recent first.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub key: String,
    pub windows: Vec<TaskWindow>,
}

/// The apps of `windows`, in the order of their most recent window.
pub fn by_app(windows: Vec<TaskWindow>) -> Vec<App> {
    let mut apps: Vec<App> = Vec::new();
    for w in windows {
        let key = window_key(&w);
        match apps.iter_mut().find(|a| a.key == key) {
            Some(a) => a.windows.push(w),
            None => apps.push(App { key, windows: vec![w] }),
        }
    }
    apps
}

fn turned(at: usize, by: isize, n: usize) -> usize {
    (at as isize + by).rem_euclid(n.max(1) as isize) as usize
}

/// The app chosen, and for each app which of its windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub app: usize,
    window: Vec<usize>,
    count: Vec<usize>,
}

impl Choice {
    /// What the first press of Tab chooses: the window used before the one in
    /// front, though it is the same app's, or with Shift the last app. When
    /// what is in front has no place on the wheel (the desktop), the most
    /// recent window. `windows` is every window in order, `front` the one in
    /// front.
    pub fn first(apps: &[App], windows: &[isize], front: Option<isize>, back: bool) -> Choice {
        let count: Vec<usize> = apps.iter().map(|a| a.windows.len()).collect();
        let mut c = Choice { app: 0, window: vec![0; count.len()], count };
        let here = front.is_some() && windows.first().copied() == front;
        if back {
            c.step(-1);
            return c;
        }
        let want = if here && windows.len() > 1 { windows.get(1) } else { windows.first() };
        let place = |h: &isize| apps.iter().enumerate().find_map(|(i, a)| Some((i, a.windows.iter().position(|w| w.hwnd == *h)?)));
        if let Some((app, window)) = want.and_then(place) {
            c.app = app;
            c.window[app] = window;
        }
        c
    }

    /// On to the next app, or back. An app alone goes through its windows.
    pub fn step(&mut self, by: isize) {
        if self.count.len() == 1 {
            return self.turn(by);
        }
        self.app = turned(self.app, by, self.count.len());
    }

    /// On to the app's next window, or back.
    pub fn turn(&mut self, by: isize) {
        if let (Some(at), Some(n)) = (self.window.get_mut(self.app), self.count.get(self.app)) {
            *at = turned(*at, by, *n);
        }
    }

    /// Which of the chosen app's windows it is.
    pub fn window(&self) -> usize {
        self.window.get(self.app).copied().unwrap_or(0)
    }
}

/// The wheel's shape (DIP, from its window's corner).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub slices: usize,
    pub size: f32,
    /// The radius of the centre.
    pub inner: f32,
    pub icon: f32,
}

/// What is at a point of the wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Slice(usize),
    Centre,
    Outside,
}

impl Ring {
    /// For `slices` apps on a screen whose shorter side is `room` long.
    pub fn new(slices: usize, room: f32) -> Ring {
        let size = (SIZE + GROW * slices.saturating_sub(ROOMY) as f32).min(LARGEST).min(room - 2.0 * MARGIN).max(SMALLEST);
        let mut ring = Ring { slices, size, inner: size / 2.0 * CENTRE, icon: 0.0 };
        let slice = TAU * ring.middle() / slices.max(1) as f32;
        ring.icon = (slice * ICON_SHARE).min(ICON * size / SIZE).clamp(ICON_LEAST, ICON);
        ring
    }

    pub fn outer(&self) -> f32 {
        self.size / 2.0
    }

    /// Where the chosen window's picture goes, inside the centre.
    pub fn picture(&self) -> RectF {
        let (c, r, (half, top, bottom)) = (self.outer(), self.inner, PICTURE);
        RectF { x: c - half * r, y: c + top * r, w: 2.0 * half * r, h: (bottom - top) * r }
    }

    /// How wide the centre is `y` from the wheel's top.
    pub fn width_at(&self, y: f32) -> f32 {
        let d = y - self.outer();
        2.0 * (self.inner * self.inner - d * d).max(0.0).sqrt()
    }

    /// The radius the icons are at.
    pub fn middle(&self) -> f32 {
        (self.outer() + self.inner) / 2.0
    }

    /// A slice's angle.
    fn width(&self) -> f32 {
        TAU / self.slices.max(1) as f32
    }

    /// The point `r` from the centre at `angle`, clockwise from the top.
    pub fn at(&self, angle: f32, r: f32) -> Vector2 {
        let c = self.outer();
        Vector2 { x: c + r * angle.sin(), y: c - r * angle.cos() }
    }

    /// The middle of slice `i`, where its icon goes.
    pub fn slot(&self, i: usize) -> Vector2 {
        self.at(self.width() * i as f32, self.middle())
    }

    /// Where slice `i` begins and ends.
    pub fn span(&self, i: usize) -> (f32, f32) {
        let mid = self.width() * i as f32;
        (mid - self.width() / 2.0, mid + self.width() / 2.0)
    }

    /// Points along the circle of radius `r`.
    pub fn arc(&self, (from, to): (f32, f32), r: f32) -> Vec<Vector2> {
        let n = ((to - from).abs() / TAU * 180.0).ceil().max(1.0) as usize;
        (0..=n).map(|i| self.at(from + (to - from) * i as f32 / n as f32, r)).collect()
    }

    /// The outline of slice `i`.
    pub fn slice(&self, i: usize) -> Vec<Vector2> {
        let (from, to) = self.span(i);
        let mut pts = self.arc((from, to), self.outer());
        pts.extend(self.arc((to, from), self.inner));
        pts
    }

    pub fn place(&self, x: f32, y: f32) -> Place {
        let (dx, dy) = (x - self.outer(), y - self.outer());
        let r = dx.hypot(dy);
        if r > self.outer() || self.slices == 0 {
            return Place::Outside;
        }
        if r < self.inner {
            return Place::Centre;
        }
        let angle = dx.atan2(-dy).rem_euclid(TAU);
        Place::Slice((angle / self.width() + 0.5) as usize % self.slices)
    }
}

/// `title` on up to `most` lines, broken between words where it can be; the
/// last one is as long as it is. `fits`: whether a line is short enough.
pub fn wrapped(title: &str, most: usize, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut lines = Vec::new();
    let mut rest = title.trim();
    while !rest.is_empty() {
        if lines.len() + 1 >= most || fits(rest) {
            lines.push(rest.to_string());
            break;
        }
        // Where a line can end: before a space, else anywhere in the word.
        let ends = |spaces: bool| rest.char_indices().skip(1).filter(move |(_, c)| !spaces || c.is_whitespace()).map(|(i, _)| i);
        let longest = |spaces: bool| ends(spaces).take_while(|i| fits(&rest[..*i])).last();
        let end = longest(true).or_else(|| longest(false)).or_else(|| ends(false).next()).unwrap_or(rest.len());
        lines.push(rest[..end].trim_end().to_string());
        rest = rest[end..].trim_start();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(hwnd: isize, exe: &str) -> TaskWindow {
        TaskWindow { hwnd, title: format!("Window {hwnd}"), aumid: None, exe: exe.into() }
    }

    fn handles(w: &[TaskWindow]) -> Vec<isize> {
        w.iter().map(|w| w.hwnd).collect()
    }

    /// The window chosen.
    fn chosen(apps: &[App], c: &Choice) -> isize {
        apps[c.app].windows[c.window()].hwnd
    }

    /// Edge with two windows, then Word, then Mail.
    fn open() -> (Vec<App>, Vec<isize>) {
        let all = vec![window(1, "edge.exe"), window(2, "word.exe"), window(3, "Edge.exe"), window(4, "mail.exe")];
        let order = handles(&all);
        (by_app(all), order)
    }

    #[test]
    fn the_window_used_last_comes_first_and_the_minimised_ones_last() {
        let mut r = Recent::new(vec![1, 2, 3]);
        r.note(3);
        r.note(2);
        // 9 is always on top, so Windows lists it first; nobody has used it.
        let mut w = [9, 1, 2, 3].map(|h| window(h, "a.exe"));
        r.sort(&mut w, |_| false);
        assert_eq!(handles(&w), [2, 3, 1, 9]);
        r.sort(&mut w, |h| h == 3);
        assert_eq!(handles(&w), [2, 1, 9, 3]);
        assert_eq!(r.latest(), Some(2));
    }

    #[test]
    fn an_app_has_one_slice_however_many_windows_it_has() {
        let (apps, _) = open();
        assert_eq!(apps.len(), 3);
        assert_eq!(handles(&apps[0].windows), [1, 3]);
        assert_eq!(handles(&apps[1].windows), [2]);
    }

    #[test]
    fn one_press_goes_to_the_window_before() {
        let (apps, order) = open();
        assert_eq!(chosen(&apps, &Choice::first(&apps, &order, Some(1), false)), 2);
        // The window before is the same app's.
        let all = vec![window(1, "edge.exe"), window(3, "edge.exe"), window(2, "word.exe")];
        let order = handles(&all);
        let apps = by_app(all);
        let mut c = Choice::first(&apps, &order, Some(1), false);
        assert_eq!(chosen(&apps, &c), 3);
        c.step(1);
        assert_eq!(chosen(&apps, &c), 2);
    }

    #[test]
    fn from_the_desktop_one_press_goes_to_the_latest_window() {
        let (apps, order) = open();
        assert_eq!(chosen(&apps, &Choice::first(&apps, &order, Some(77), false)), 1);
        assert_eq!(chosen(&apps, &Choice::first(&apps, &order, None, false)), 1);
    }

    #[test]
    fn tab_goes_round_the_apps_and_shift_goes_back() {
        let (apps, order) = open();
        let mut c = Choice::first(&apps, &order, Some(1), false);
        c.step(1);
        assert_eq!(chosen(&apps, &c), 4);
        c.step(1);
        assert_eq!(chosen(&apps, &c), 1);
        c.step(-1);
        assert_eq!(chosen(&apps, &c), 4);
        assert_eq!(chosen(&apps, &Choice::first(&apps, &order, Some(1), true)), 4);
    }

    #[test]
    fn up_and_down_go_through_an_apps_windows() {
        let (apps, order) = open();
        let mut c = Choice::first(&apps, &order, Some(1), false);
        // Word has one.
        c.turn(1);
        assert_eq!(chosen(&apps, &c), 2);
        c.app = 0;
        c.turn(1);
        assert_eq!(chosen(&apps, &c), 3);
        c.turn(1);
        assert_eq!(chosen(&apps, &c), 1);
        c.turn(-1);
        assert_eq!(chosen(&apps, &c), 3);
    }

    #[test]
    fn an_app_alone_goes_through_its_windows_with_tab() {
        let all = vec![window(1, "edge.exe"), window(2, "edge.exe"), window(3, "edge.exe")];
        let order = handles(&all);
        let apps = by_app(all);
        let mut c = Choice::first(&apps, &order, Some(1), false);
        assert_eq!(chosen(&apps, &c), 2);
        c.step(1);
        assert_eq!(chosen(&apps, &c), 3);
        assert_eq!(chosen(&apps, &Choice::first(&apps, &order, Some(1), true)), 3);
    }

    #[test]
    fn one_window_alone_stays_chosen() {
        let apps = by_app(vec![window(1, "edge.exe")]);
        let mut c = Choice::first(&apps, &[1], Some(1), false);
        c.step(1);
        c.turn(-1);
        assert_eq!(chosen(&apps, &c), 1);
    }

    #[test]
    fn nothing_open_is_no_trouble() {
        let mut c = Choice::first(&[], &[], None, true);
        c.step(1);
        c.turn(1);
        assert_eq!((c.app, c.window()), (0, 0));
    }

    #[test]
    fn each_icon_is_in_its_own_slice() {
        for n in 1..=40 {
            let r = Ring::new(n, 1080.0);
            for i in 0..n {
                let at = r.slot(i);
                assert_eq!(r.place(at.x, at.y), Place::Slice(i), "{i} of {n}");
            }
        }
    }

    #[test]
    fn the_first_slice_is_at_the_top_and_the_next_to_its_right() {
        let r = Ring::new(8, 1080.0);
        let (top, next) = (r.slot(0), r.slot(1));
        assert!((top.x - r.outer()).abs() < 0.01 && top.y < r.outer());
        assert!(next.x > top.x && next.y > top.y);
    }

    #[test]
    fn the_centre_and_the_corners_are_no_slice() {
        let r = Ring::new(6, 1080.0);
        assert_eq!(r.place(r.outer(), r.outer()), Place::Centre);
        assert_eq!(r.place(2.0, 2.0), Place::Outside);
        assert_eq!(Ring::new(0, 1080.0).place(200.0, 60.0), Place::Outside);
    }

    #[test]
    fn many_apps_fit_without_their_icons_touching() {
        for n in 1..=40 {
            let r = Ring::new(n, 1080.0);
            let (a, b) = (r.slot(0), r.slot(1 % n));
            assert!(n == 1 || (a.x - b.x).hypot(a.y - b.y) > r.icon, "{n}");
            // Icon and count stay between the centre and the edge.
            assert!(r.outer() - r.inner > r.icon + 24.0, "{n}");
        }
    }

    #[test]
    fn the_picture_is_inside_the_centre_and_leaves_room_for_the_title() {
        for room in [300.0, 720.0, 1080.0] {
            let r = Ring::new(5, room);
            let p = r.picture();
            for (x, y) in [(p.x, p.y), (p.x + p.w, p.y), (p.x, p.y + p.h), (p.x + p.w, p.y + p.h)] {
                assert_eq!(r.place(x, y), Place::Centre, "{room}");
            }
            assert!(r.outer() + r.inner - (p.y + p.h) > 34.0, "{room}");
        }
        assert!(Ring::new(5, 1080.0).picture().w >= 200.0);
    }

    #[test]
    fn a_low_screen_makes_it_smaller() {
        assert_eq!(Ring::new(5, 1080.0).size, SIZE);
        assert_eq!(Ring::new(5, 380.0).size, 332.0);
        assert_eq!(Ring::new(60, 1080.0).size, LARGEST);
    }

    #[test]
    fn a_long_title_breaks_between_words() {
        let fits = |s: &str| s.chars().count() <= 10;
        assert_eq!(wrapped("Inbox", 3, fits), ["Inbox"]);
        assert_eq!(wrapped("Budget for next year - Excel", 3, fits), ["Budget for", "next year", "- Excel"]);
        // The last line keeps the rest; it is cut as it is drawn.
        assert_eq!(wrapped("Budget for next year - Excel", 2, fits), ["Budget for", "next year - Excel"]);
        // One long word, and writing without spaces.
        assert_eq!(wrapped("abcdefghijklmno", 3, fits), ["abcdefghij", "klmno"]);
        assert_eq!(wrapped("日本語のとても長い題名です", 2, fits), ["日本語のとても長い題", "名です"]);
        assert!(wrapped("  ", 3, fits).is_empty());
        // Nothing fits: still goes on, a letter at a time.
        assert_eq!(wrapped("abc", 3, |_| false), ["a", "b", "c"]);
    }
}
