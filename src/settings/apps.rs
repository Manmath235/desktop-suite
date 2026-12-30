//! Settings' app pickers (#27): what the Tools tab shows, adding the user's
//! own.

use std::sync::atomic::{AtomicBool, Ordering};

use super::widgets::{self, INSET, Pointer, faint};
use crate::config::{AiApp, Config};
use crate::i18n::{tr, trf};
use crate::layout::RectF;
use crate::tools::{self, LINKS};
use crate::ui::painter::{Painter, TextStyle};

/// What a press does here.
#[derive(Clone, Debug, PartialEq)]
pub enum AppsHit {
    /// A built-in one shown (true) or hidden.
    Show(&'static str, bool),
    /// Takes the user's own number `n` away.
    Remove(usize),
    Add(AiApp),
    /// Shows all the apps on this PC, not only the first rows.
    All,
    Paste,
}

/// From the row's top to the first chip; chips' least width, height and gap.
const TOP: f32 = 60.0;
const CHIP_W: f32 = 150.0;
const CHIP_H: f32 = 42.0;
const GAP: f32 = 10.0;
const LINE_H: f32 = 20.0;
const BUTTON_H: f32 = 30.0;
/// Under the last thing in a row.
const BOTTOM: f32 = 20.0;

fn in_row(w: f32) -> usize {
    ((w - 2.0 * INSET + GAP) / (CHIP_W + GAP)).max(1.0) as usize
}

/// Chip number `i`, the chips sharing the card's width.
fn chip_at(r: RectF, top: f32, i: usize) -> RectF {
    let n = in_row(r.w);
    let w = (r.w - 2.0 * INSET - (n - 1) as f32 * GAP) / n as f32;
    RectF { x: r.x + INSET + (i % n) as f32 * (w + GAP), y: top + (i / n) as f32 * (CHIP_H + GAP), w, h: CHIP_H }
}

fn grid_h(count: usize, w: f32) -> f32 {
    if count == 0 { 0.0 } else { count.div_ceil(in_row(w)) as f32 * (CHIP_H + GAP) - GAP }
}

fn note(p: &mut Painter, r: RectF, y: f32, words: &str) {
    let st = TextStyle { size: 12.0, color: faint(0x80), ..TextStyle::default() };
    p.text(words, RectF { x: r.x + INSET, y, w: r.w - 2.0 * INSET, h: LINE_H }, &st);
}

// --- What the Tools tab shows -------------------------------------------

pub fn shown_height(cfg: &Config, w: f32) -> f32 {
    TOP + grid_h(LINKS.len() + cfg.ai.apps.len(), w) + BOTTOM
}

/// The built-in ones lit when shown, then the user's own with ×.
pub fn draw_shown(p: &mut Painter, ptr: &Pointer, r: RectF, cfg: &Config, hits: &mut Vec<(RectF, AppsHit)>) {
    let top = r.y + TOP;
    for (i, entry) in tools::ordered_entries(&cfg.ai).into_iter().enumerate() {
        let chip = chip_at(r, top, i);
        match entry {
            tools::Entry::BuiltIn(link) => {
                let shown = !tools::is_hidden(&cfg.ai, link.id);
                widgets::chip(p, ptr, chip, link.name, None, shown);
                hits.push((chip, AppsHit::Show(link.id, !shown)));
            }
            tools::Entry::Own(j, app) => {
                let kind = if tools::is_site(&app.target) { tr("Website") } else { tr("App") };
                widgets::own_chip(p, ptr, chip, &app.name, Some(kind));
                let x = RectF { x: chip.x + chip.w - 30.0, w: 26.0, ..chip };
                widgets::cross(p, ptr, x, 9.0);
                hits.push((x, AppsHit::Remove(j)));
            }
        }
    }
}

// --- Adding one's own ---------------------------------------------------

/// So many rows of apps show at first, the likely ones among them.
const ROWS: usize = 4;
static ALL: AtomicBool = AtomicBool::new(false);

/// The page opens: reads the apps on this PC again.
pub fn look_again() {
    ALL.store(false, Ordering::Relaxed);
    tools::look_ahead(|| {});
}

pub fn show_all() {
    ALL.store(true, Ordering::Relaxed);
}

/// What shows in the found part: the apps and how many more there are, or a
/// line saying why none.
enum Found {
    Apps(Vec<AiApp>, usize),
    Words(&'static str),
}

fn first_rows(mut list: Vec<AiApp>, all: bool, w: f32) -> Found {
    let most = if all { list.len() } else { ROWS * in_row(w) };
    let more = list.len().saturating_sub(most);
    list.truncate(most);
    Found::Apps(list, more)
}

fn found_part(cfg: &Config, w: f32) -> Found {
    if !tools::has_room(&cfg.ai) {
        return Found::Words(k!("The Tools tab is full: hide one to add another."));
    }
    match tools::to_add(&cfg.ai) {
        None if tools::looking() => Found::Words(k!("Looking for apps on this PC\u{2026}")),
        None => Found::Words(k!("No apps found on this PC.")),
        Some(list) if list.is_empty() => Found::Words(k!("No apps found on this PC.")),
        Some(list) => first_rows(list, ALL.load(Ordering::Relaxed), w),
    }
}

pub fn add_height(cfg: &Config, w: f32) -> f32 {
    let part = match found_part(cfg, w) {
        Found::Apps(list, more) => grid_h(list.len(), w) + if more > 0 { GAP + BUTTON_H } else { 0.0 },
        Found::Words(_) => LINE_H,
    };
    TOP + part + GAP + LINE_H + 8.0 + BUTTON_H + BOTTOM
}

/// The apps found on this PC, then Paste link; `said` is what the last
/// paste found wrong.
pub fn draw_add(p: &mut Painter, ptr: &Pointer, r: RectF, cfg: &Config, said: Option<&str>, hits: &mut Vec<(RectF, AppsHit)>) {
    let top = r.y + TOP;
    let mut y = top;
    match found_part(cfg, r.w) {
        Found::Apps(list, more) => {
            for (i, a) in list.iter().enumerate() {
                let chip = chip_at(r, top, i);
                widgets::chip(p, ptr, chip, &a.name, Some(tr("Click to add")), false);
                hits.push((chip, AppsHit::Add(a.clone())));
            }
            y += grid_h(list.len(), r.w);
            if more > 0 {
                y += GAP;
                hits.push((widgets::button(p, ptr, r.x + INSET, y, &trf("Show {} more", &[&more])), AppsHit::All));
                y += BUTTON_H;
            }
        }
        Found::Words(w) => {
            note(p, r, y, tr(w));
            y += LINE_H;
        }
    }
    y += GAP;
    note(p, r, y, tr("Or copy a website's link or a program's path, then press Paste link."));
    y += LINE_H + 8.0;
    if tools::has_room(&cfg.ai) {
        let b = widgets::button(p, ptr, r.x + INSET, y, tr("Paste link"));
        hits.push((b, AppsHit::Paste));
        if let Some(said) = said {
            let st = TextStyle { size: 12.0, color: faint(0xB0), ..TextStyle::default() };
            p.text(said, RectF { x: b.x + b.w + 12.0, y: y + 5.0, w: r.x + r.w - INSET - b.x - b.w - 12.0, h: LINE_H }, &st);
        }
    }
}

/// `ai.apps` with `new` added at the end, unless it is there already or
/// the tab is full.
pub fn apps_after_adding(cfg: &Config, new: AiApp) -> Option<Vec<AiApp>> {
    let there = cfg.ai.apps.iter().any(|a| a.target.eq_ignore_ascii_case(&new.target));
    (!there && tools::has_room(&cfg.ai) && tools::opens(&new.target)).then(|| cfg.ai.apps.iter().cloned().chain([new]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_rows_show_and_the_button_says_how_many_more() {
        let list: Vec<AiApp> = (0..40).map(|i| AiApp { name: format!("A{i}"), target: String::new() }).collect();
        let shown = |all| match first_rows(list.clone(), all, 600.0) {
            Found::Apps(l, more) => (l.len(), more),
            Found::Words(_) => (0, 0),
        };
        let first = ROWS * in_row(600.0);
        assert_eq!(shown(false), (first, 40 - first));
        assert_eq!(shown(true), (40, 0));
    }

    #[test]
    fn an_app_is_added_once_and_only_while_there_is_room() {
        let mut cfg = Config::default();
        let jan = AiApp { name: "Jan".into(), target: r"shell:AppsFolder\Jan.ai!App".into() };
        let list = apps_after_adding(&cfg, jan.clone()).expect("added");
        cfg.ai.apps = list;
        assert_eq!(apps_after_adding(&cfg, jan), None, "already there");
        cfg.ai.apps = (0..tools::MAX_TILES).map(|i| AiApp { name: format!("S{i}"), target: format!("https://s{i}.example.com/") }).collect();
        assert_eq!(apps_after_adding(&cfg, AiApp { name: "X".into(), target: "https://x.example.com/".into() }), None, "full");
        assert_eq!(apps_after_adding(&Config::default(), AiApp { name: "X".into(), target: "cmd /c x".into() }), None, "not openable");
    }

    #[test]
    fn chips_stay_inside_the_card_and_heights_grow_with_them() {
        let r = RectF { x: 0.0, y: 0.0, w: 600.0, h: 400.0 };
        for i in 0..20 {
            let c = chip_at(r, TOP, i);
            assert!(c.x >= INSET - 0.01 && c.x + c.w <= r.w - INSET + 0.01);
        }
        let mut cfg = Config::default();
        let before = shown_height(&cfg, r.w);
        cfg.ai.apps = (0..4).map(|i| AiApp { name: format!("S{i}"), target: format!("https://s{i}.example.com/") }).collect();
        assert!(shown_height(&cfg, r.w) > before);
    }
}
