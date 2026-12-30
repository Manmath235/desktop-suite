//! A tile for everything the user keeps here (#27), with drag-to-reorder.
//! "Add" finds any app on this PC by its name; meanwhile each tile has a cross.

use std::collections::HashMap;
use std::time::Instant;

use super::{Face, LINKS, MAX_NAME, MAX_TILES, Tile, from_typed, matching, named, reordered, tiles};
use crate::config::{AiApp, Rgba, Theme};
use crate::controls::system;
use crate::events::AppEvent;
use crate::i18n::tr;
use crate::layout::RectF;
use crate::panels::{Ctx, Panel, PanelId};
use crate::ui::brand::Brands;
use crate::ui::field::Field;
use crate::ui::hit::{Action, HitRegion};
use crate::ui::painter::{Align, Painter, TextStyle};

const COLUMNS: usize = 7;
/// Few tiles don't grow past this; they stay together in the middle.
const MOST_W: f32 = 132.0;
const MOST_H: f32 = 116.0;
/// The line a link is typed in, and the button at its end.
const WRITE_H: f32 = 34.0;
const KEEP_W: f32 = 64.0;
/// The cross that takes a tile away.
const CROSS: f32 = 20.0;
/// The most apps shown for what is typed: two rows.
const MOST_FOUND: usize = 14;
/// Links are longer than what is usually typed.
const MOST_TEXT: usize = 300;
const CTRL_V: char = '\u{16}';
const GAP: f32 = 6.0;
const RADIUS: f32 = 16.0;
const TILE_ALPHA: u8 = 0x12;
const LOGO: f32 = 30.0;
const LABEL_H: f32 = 16.0;
/// Between a logo and its name.
const SPACE: f32 = 10.0;

/// A website's tile and an app's until its icon is read.
const GLYPH_SITE: char = '\u{E774}';
const GLYPH_APP: char = '\u{E71D}';
const GLYPH_ADD: char = '\u{E710}';
const GLYPH_REMOVE: char = '\u{E711}';
const GLYPH_NAME: char = '\u{E70F}';

/// Pointer travel (DIP) before a press turns into a reorder drag.
const DRAG_START_DIP: f32 = 6.0;
const SLOT_INSET: f32 = 2.0;
const OVERFLOW_DIP: f32 = 6.0;
const LIFT_GROW: f32 = 2.5;

/// Critically damped spring rates (1/s): framerate-independent.
const OMEGA_SLOT: f32 = 22.0;
const OMEGA_FOLLOW: f32 = 55.0;
const OMEGA_DROP: f32 = 24.0;
const OMEGA_LIFT: f32 = 26.0;
const MAX_DT: f32 = 0.05;
const REST_POS: f32 = 0.15;
const REST_VEL: f32 = 3.0;
const REST_LIFT: f32 = 0.005;
const REST_LIFT_VEL: f32 = 0.05;
const FRAME_MS: u32 = 16;

#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    pos: f32,
    vel: f32,
}

impl Spring {
    fn at(pos: f32) -> Self {
        Self { pos, vel: 0.0 }
    }

    fn snap(&mut self, target: f32) {
        self.pos = target;
        self.vel = 0.0;
    }

    fn step(&mut self, target: f32, omega: f32, dt: f32, rest_dist: f32, rest_vel: f32) -> bool {
        let dt = dt.clamp(0.0, MAX_DT);
        let decay = (-omega * dt).exp();
        let from = self.pos - target;
        let carry = (self.vel + omega * from) * dt;
        self.pos = target + (from + carry) * decay;
        self.vel = (self.vel - omega * carry) * decay;
        let moving = (self.pos - target).abs() > rest_dist || self.vel.abs() > rest_vel;
        if !moving {
            self.snap(target);
        }
        moving
    }
}

#[derive(Clone, Copy, Debug)]
struct Motion {
    x: Spring,
    y: Spring,
    lift: Spring,
}

impl Motion {
    fn at(x: f32, y: f32) -> Self {
        Self { x: Spring::at(x), y: Spring::at(y), lift: Spring::at(0.0) }
    }
}

struct Drag {
    key: String,
    index: usize,
    before: Vec<String>,
    origin: (f32, f32),
    grab: (f32, f32),
    pointer: (f32, f32),
    active: bool,
}

pub struct ToolsPanel {
    brands: Brands,
    tiles: Vec<Tile>,
    area: Option<RectF>,
    drag: Option<Drag>,
    floating: Option<String>,
    motion: HashMap<String, Motion>,
    last_step: Option<Instant>,
    animating: bool,
    /// Something is being added; the tiles can be taken away meanwhile.
    adding: bool,
    field: Field,
    /// The apps on this PC not here yet; None while they are being read.
    apps: Option<Vec<AiApp>>,
    /// Those that fit what is typed, in place of the tiles.
    found: Vec<Tile>,
    /// What is wrong with what was typed.
    said: Option<&'static str>,
    /// The app or link that is getting its name in the field now.
    naming: Option<AiApp>,
}

impl Default for ToolsPanel {
    fn default() -> Self {
        Self {
            brands: Brands::default(),
            tiles: tiles(&Default::default()),
            area: None,
            drag: None,
            floating: None,
            motion: HashMap::new(),
            last_step: None,
            animating: false,
            adding: false,
            field: Field::with_room(MOST_TEXT),
            apps: None,
            found: Vec::new(),
            said: None,
            naming: None,
        }
    }
}

/// Tile number `i` of `n`: up to seven a row, fewer in the middle.
fn tile(i: usize, n: usize, area: RectF) -> RectF {
    let cols = n.clamp(1, COLUMNS);
    let rows = n.div_ceil(cols).max(1);
    let w = ((area.w - GAP * (cols - 1) as f32) / cols as f32).min(MOST_W);
    let h = ((area.h - GAP * (rows - 1) as f32) / rows as f32).min(MOST_H);
    let all = (cols as f32 * (w + GAP) - GAP, rows as f32 * (h + GAP) - GAP);
    let area = RectF { x: area.x + (area.w - all.0) / 2.0, y: area.y + (area.h - all.1) / 2.0, ..area };
    RectF { x: area.x + (i % cols) as f32 * (w + GAP), y: area.y + (i / cols) as f32 * (h + GAP), w, h }
}

fn drag_top_left(pointer: (f32, f32), grab: (f32, f32), size: (f32, f32), area: RectF) -> (f32, f32) {
    let min_x = area.x - OVERFLOW_DIP;
    let max_x = (area.x + area.w - size.0 + OVERFLOW_DIP).max(min_x);
    let min_y = area.y - OVERFLOW_DIP;
    let max_y = (area.y + area.h - size.1 + OVERFLOW_DIP).max(min_y);
    ((pointer.0 - grab.0).clamp(min_x, max_x), (pointer.1 - grab.1).clamp(min_y, max_y))
}

fn target_slot(cx: f32, cy: f32, current: usize, count: usize, area: RectF) -> usize {
    if count <= 1 {
        return 0;
    }
    if let Some(idx) = (0..count).find(|&idx| tile(idx, count, area).inset(SLOT_INSET).contains(cx, cy)) {
        return idx;
    }
    let last = tile(count - 1, count, area);
    if cy >= last.y && cx >= last.x + last.w {
        return count - 1;
    }
    if !area.contains(cx, cy) {
        return (0..count)
            .min_by(|&a, &b| {
                let dist = |idx| {
                    let rect = tile(idx, count, area);
                    (rect.x + rect.w / 2.0 - cx).powi(2) + (rect.y + rect.h / 2.0 - cy).powi(2)
                };
                dist(a).total_cmp(&dist(b))
            })
            .unwrap_or(current);
    }
    current
}

fn same_area(a: RectF, b: RectF) -> bool {
    (a.x - b.x).abs() < 0.5 && (a.y - b.y).abs() < 0.5 && (a.w - b.w).abs() < 0.5 && (a.h - b.h).abs() < 0.5
}

impl ToolsPanel {
    fn open_tile(&self, index: usize, ctx: &mut Ctx) {
        if let Some(item) = self.tiles.get(index) {
            if let Some(link) = LINKS.iter().find(|l| l.id == item.key) {
                super::open_link(link);
            } else if super::is_site(&item.target) {
                system::open(&item.target);
            } else if super::opens(&item.target) && !crate::taskbar::pins::invoke_item(&item.target) {
                crate::log::debug("ai: the app did not start");
            }
            ctx.tx.send(AppEvent::CloseIsland);
        }
    }

    /// The tiles there are, and the one to add another with.
    fn slots(&self) -> usize {
        self.tiles.len() + usize::from(self.tiles.len() < MAX_TILES)
    }

    /// Writes `ai.<key>` and shows what it makes; false when it can't be kept.
    fn keep(&mut self, key: &str, value: &str, ctx: &mut Ctx) -> bool {
        match crate::settings::edit::save_key("ai", key, value) {
            Ok(cfg) => {
                self.show(&cfg.ai, ctx);
                crate::settings::window::reread();
                ctx.tx.send(AppEvent::ConfigChanged);
                true
            }
            Err(e) => {
                crate::log::debug(&e.to_string());
                false
            }
        }
    }

    fn show(&mut self, cfg: &crate::config::AiCfg, ctx: &mut Ctx) {
        self.drag = None;
        self.reset_motion();
        self.tiles = tiles(cfg);
        if self.adding || self.tiles.iter().any(|item| matches!(item.face, Face::App(_))) {
            crate::ui::app_icons::start(ctx.tx.clone());
        }
        if self.adding && self.naming.is_none() {
            self.apps = super::to_add(cfg);
            self.find(cfg);
        }
    }

    fn find(&mut self, cfg: &crate::config::AiCfg) {
        let apps = self.apps.as_deref().unwrap_or_default();
        self.found = matching(cfg, apps, &self.field.text, MOST_FOUND);
    }

    fn start_adding(&mut self, ctx: &mut Ctx) {
        self.adding = true;
        self.field.focus(ctx.hwnd);
        self.show(&ctx.cfg.ai, ctx);
    }

    fn stop_adding(&mut self) {
        self.field.release();
        self.field.text.clear();
        self.adding = false;
        self.said = None;
        self.naming = None;
        self.apps = None;
        self.found.clear();
    }

    /// Adds one of those found: an app, or a built-in tile that was taken away.
    fn pick(&mut self, index: usize, ctx: &mut Ctx) {
        let Some(t) = self.found.get(index) else { return };
        if LINKS.iter().any(|l| l.id == t.key) {
            let left = super::hidden_after(&ctx.cfg.ai, &t.key, true).unwrap_or_default();
            let kept = self.keep("hidden", &crate::settings::edit::toml_array(&left), ctx);
            self.added(kept);
        } else {
            self.ask_name(AiApp { name: t.name.clone(), target: t.target.clone() });
            self.field.focus(ctx.hwnd);
        }
    }

    /// The field asks for the name of `one` next; Enter keeps the usual one.
    fn ask_name(&mut self, one: AiApp) {
        self.field.suggest(&one.name);
        self.found.clear();
        self.naming = Some(one);
    }

    /// What is typed is its name; left empty, it keeps the one it had.
    fn typed_name(&self, one: &AiApp) -> String {
        let name: String = self.field.text.trim().chars().take(MAX_NAME).collect();
        if name.is_empty() { one.name.clone() } else { name }
    }

    /// Keeps the app or link with the name typed.
    fn keep_named(&mut self, ctx: &mut Ctx) {
        let Some(one) = self.naming.clone() else { return };
        let list = named(&ctx.cfg.ai.apps, AiApp { name: self.typed_name(&one), ..one });
        let kept = self.keep("apps", &super::apps_toml(&list), ctx);
        self.added(kept);
    }

    /// Another name for one of the user's own tiles.
    fn rename(&mut self, index: usize, ctx: &mut Ctx) {
        let Some(key) = self.tiles.get(index).map(|t| t.key.as_str()) else { return };
        if let Some(one) = ctx.cfg.ai.apps.iter().find(|a| super::app_order_key(&a.target) == key).cloned() {
            self.ask_name(one);
            self.field.focus(ctx.hwnd);
        }
    }

    fn added(&mut self, kept: bool) {
        if kept {
            self.stop_adding();
        } else {
            self.said = Some(k!("It couldn't be saved"));
        }
    }

    /// Enter or "Add": the link typed, else the first app found.
    fn add_typed(&mut self, ctx: &mut Ctx) {
        if self.naming.is_some() {
            return self.keep_named(ctx);
        }
        let typed = self.field.text.trim();
        if typed.is_empty() {
            return;
        }
        let link = from_typed(typed).filter(|_| typed.contains("://") || self.found.is_empty());
        let Some(new) = link else {
            if self.found.is_empty() {
                self.said = Some(k!("No such app or link"));
            } else {
                self.pick(0, ctx);
            }
            return;
        };
        if ctx.cfg.ai.apps.iter().any(|a| a.target.eq_ignore_ascii_case(&new.target)) {
            self.said = Some(k!("It is here already"));
            return;
        }
        self.ask_name(new);
    }

    /// Takes a tile away: the user's own for good, a built-in one until it is
    /// added again. The last one stays.
    fn remove(&mut self, index: usize, ctx: &mut Ctx) {
        let Some(key) = self.tiles.get(index).map(|t| t.key.clone()) else { return };
        let ai = &ctx.cfg.ai;
        if LINKS.iter().any(|l| l.id == key) {
            if let Some(hidden) = super::hidden_after(ai, &key, false) {
                self.keep("hidden", &crate::settings::edit::toml_array(&hidden), ctx);
            }
            return;
        }
        let list: Vec<AiApp> = ai.apps.iter().filter(|a| super::app_order_key(&a.target) != key).cloned().collect();
        if list.len() < ai.apps.len() && self.tiles.len() > 1 {
            self.keep("apps", &super::apps_toml(&list), ctx);
        }
    }

    fn draw_write(&self, p: &mut Painter, r: RectF, hits: &mut Vec<HitRegion>) {
        let theme = p.theme.clone();
        p.round_rect(r, r.h / 2.0, Rgba(theme.text.0, theme.text.1, theme.text.2, 0x20));
        let keep = RectF { x: r.x + r.w - KEEP_W - 4.0, y: r.y + 4.0, w: KEEP_W, h: r.h - 8.0 };
        let said = self.said.map(tr);
        let st = TextStyle { size: 11.5, color: theme.subtext, align: Align::Right, ..TextStyle::default() };
        let said_w = said.map_or(0.0, |s| p.text_width(s, &st).ceil() + 12.0);
        let text = RectF { x: r.x + 16.0, w: keep.x - r.x - 26.0 - said_w, ..r };
        let hint = if self.naming.is_some() { tr("Give it a name") } else { tr("Type an app's name, or paste a link") };
        self.field.draw(p, text, hint, 12.5);
        if self.field.active() && self.field.text.is_empty() {
            p.text(hint, RectF { x: text.x + 5.0, ..text }, &TextStyle { size: 12.5, color: theme.subtext, ..TextStyle::default() });
        }
        if let Some(s) = said {
            p.text(s, RectF { x: keep.x - said_w - 6.0, w: said_w, ..r }, &st);
        }
        hits.push(HitRegion { rect: r, action: Action::AiWrite, drag: false });
        p.round_rect(keep, keep.h / 2.0, theme.accent);
        p.text(if self.naming.is_some() { tr("Save") } else { tr("Add") }, keep, &TextStyle { size: 11.5, weight: 700, color: Rgba(0x10, 0x10, 0x12, 0xFF), align: Align::Center, ..TextStyle::default() });
        hits.push(HitRegion { rect: keep, action: Action::AiKeep, drag: false });
    }

    fn draw_add(&self, p: &mut Painter, slot: RectF, hits: &mut Vec<HitRegion>) {
        let theme = p.theme.clone();
        p.round_rect_stroke(slot, RADIUS, 1.25, Rgba(theme.text.0, theme.text.1, theme.text.2, 0x30));
        let y = slot.y + (slot.h - LOGO - SPACE - LABEL_H) / 2.0;
        let (glyph, word) = if self.adding { (GLYPH_REMOVE, tr("Done")) } else { (GLYPH_ADD, tr("Add")) };
        p.icon(glyph, RectF { x: slot.x, y, w: slot.w, h: LOGO }, 18.0, theme.subtext);
        let name = TextStyle { size: 11.0, weight: 600, color: theme.subtext, align: Align::Center, ..TextStyle::default() };
        p.text(word, RectF { y: y + LOGO + SPACE, h: LABEL_H, ..slot }, &name);
        hits.push(HitRegion { rect: slot, action: Action::AiAdd, drag: false });
    }

    fn reset_motion(&mut self) {
        self.floating = None;
        self.motion.clear();
        self.last_step = None;
        self.animating = false;
    }

    fn restore_order(&mut self, before: &[String]) {
        self.tiles.sort_by_key(|item| before.iter().position(|key| key == &item.key).unwrap_or(usize::MAX));
    }

    fn cancel_drag(&mut self) {
        if let Some(drag) = self.drag.take()
            && drag.active
        {
            self.restore_order(&drag.before);
        }
    }

    fn update_drag_order(&mut self, area: RectF) {
        let (count, slots) = (self.tiles.len(), self.slots());
        let Some(drag) = self.drag.as_mut().filter(|drag| drag.active) else { return };
        let sample = tile(0, slots, area);
        let (tx, ty) = drag_top_left(drag.pointer, drag.grab, (sample.w, sample.h), area);
        let next = target_slot(tx + sample.w / 2.0, ty + sample.h / 2.0, drag.index, slots, area).min(count.saturating_sub(1));
        if next != drag.index && drag.index < count && next < count {
            let moved = self.tiles.remove(drag.index);
            self.tiles.insert(next, moved);
            drag.index = next;
        }
    }

    fn step_motion(&mut self, area: RectF, dt: f32, animate: bool) {
        let count = self.tiles.len();
        let dragging_key = self.drag.as_ref().filter(|drag| drag.active).map(|drag| drag.key.as_str());
        if count == 0 || (dragging_key.is_none() && self.motion.is_empty()) {
            self.reset_motion();
            return;
        }
        let slots = self.slots();
        let sample = tile(0, slots, area);
        let drag_target = self.drag.as_ref().filter(|drag| drag.active).map(|drag| {
            drag_top_left(drag.pointer, drag.grab, (sample.w, sample.h), area)
        });
        let mut any_moving = dragging_key.is_some();

        for (idx, item) in self.tiles.iter().enumerate() {
            let slot = tile(idx, slots, area);
            let is_dragged = dragging_key == Some(item.key.as_str());
            let (tx, ty, target_lift, omega) = if is_dragged {
                let (dx, dy) = drag_target.unwrap_or((slot.x, slot.y));
                (dx, dy, 1.0, OMEGA_FOLLOW)
            } else if self.floating.as_deref() == Some(item.key.as_str()) {
                (slot.x, slot.y, 0.0, OMEGA_DROP)
            } else {
                (slot.x, slot.y, 0.0, OMEGA_SLOT)
            };
            let state = self.motion.entry(item.key.clone()).or_insert_with(|| Motion::at(slot.x, slot.y));
            if !animate {
                state.x.snap(tx);
                state.y.snap(ty);
                state.lift.snap(target_lift);
            } else {
                any_moving |= state.x.step(tx, omega, dt, REST_POS, REST_VEL);
                any_moving |= state.y.step(ty, omega, dt, REST_POS, REST_VEL);
                any_moving |= state.lift.step(target_lift, OMEGA_LIFT, dt, REST_LIFT, REST_LIFT_VEL);
            }
        }

        self.motion.retain(|key, _| self.tiles.iter().any(|item| &item.key == key));
        self.animating = animate && any_moving;
        if !any_moving {
            self.reset_motion();
        }
    }

    fn draw_tile(&mut self, p: &mut Painter, theme: &Theme, item: &Tile, base: RectF, lift: f32) {
        let lift = lift.clamp(0.0, 1.0);
        let (rect, radius) = if lift > 0.01 {
            let grow = LIFT_GROW * lift;
            (RectF { x: base.x - grow, y: base.y - grow, w: base.w + 2.0 * grow, h: base.h + 2.0 * grow }, RADIUS + lift)
        } else {
            (base, RADIUS)
        };
        if lift > 0.01 {
            let ambient = RectF { x: rect.x - 1.5 * lift, y: rect.y + 5.0 * lift, w: rect.w + 3.0 * lift, h: rect.h + 2.0 * lift };
            p.round_rect(ambient, radius + 1.0, Rgba(0, 0, 0, (24.0 * lift).round() as u8));
            p.round_rect(RectF { y: rect.y + 2.5 * lift, ..rect }, radius, Rgba(0, 0, 0, (42.0 * lift).round() as u8));
            p.round_rect(rect, radius, Rgba(theme.tint.0, theme.tint.1, theme.tint.2, (220.0 * lift).round() as u8));
            let alpha = (TILE_ALPHA as f32 + 22.0 * lift).round() as u8;
            p.round_rect(rect, radius, Rgba(theme.text.0, theme.text.1, theme.text.2, alpha));
            p.sheen(rect, radius, theme.text, (24.0 * lift).round() as u8);
            p.round_rect_stroke(rect, radius, 1.0, Rgba(theme.accent.0, theme.accent.1, theme.accent.2, (130.0 * lift).round() as u8));
        } else {
            p.round_rect(rect, radius, Rgba(theme.text.0, theme.text.1, theme.text.2, TILE_ALPHA));
        }

        let logo_size = LOGO + 2.0 * lift;
        let y = rect.y + (rect.h - logo_size - SPACE - LABEL_H) / 2.0;
        let logo = RectF { x: rect.x + (rect.w - logo_size) / 2.0, y, w: logo_size, h: logo_size };
        match &item.face {
            Face::Brand(brand) => self.brands.draw(p, *brand, logo),
            Face::App(source) => match crate::ui::app_icons::get(source) {
                Some(bmp) => p.scaled_image(&bmp, logo),
                None => p.icon(GLYPH_APP, logo, 22.0 + lift, theme.subtext),
            },
            Face::Site => p.icon(GLYPH_SITE, logo, 22.0 + lift, theme.text),
        }
        let name = TextStyle { size: 11.0, weight: 600, color: theme.text, align: Align::Center, ..TextStyle::default() };
        p.text(&item.name, RectF { y: y + logo_size + SPACE, h: LABEL_H, ..rect }, &name);
    }
}

impl Panel for ToolsPanel {
    fn id(&self) -> PanelId {
        PanelId::Tools
    }

    fn on_open(&mut self, ctx: &mut Ctx) {
        self.show(&ctx.cfg.ai, ctx);
        let tx = ctx.tx.clone();
        super::look_ahead(move || tx.send(AppEvent::AppsListed));
    }

    fn on_close(&mut self, _ctx: &mut Ctx) {
        self.cancel_drag();
        self.reset_motion();
        self.stop_adding();
    }

    fn tick_ms(&self) -> Option<u32> {
        self.animating.then_some(FRAME_MS)
    }

    fn holds_open(&self) -> bool {
        self.drag.as_ref().is_some_and(|drag| drag.active) || self.field.has_keyboard()
    }

    fn on_press(&mut self, x: f32, y: f32, _ctx: &mut Ctx) -> bool {
        // While adding, a press may be on a tile's cross.
        if self.adding || self.tiles.len() <= 1 || crate::ui::touch::from_finger() {
            return false;
        }
        let Some(area) = self.area else { return false };
        let count = self.slots();
        let Some(index) = (0..self.tiles.len()).find(|&idx| tile(idx, count, area).contains(x, y)) else { return false };
        let key = self.tiles[index].key.clone();
        let slot = tile(index, count, area);
        let (rx, ry) = self.motion.get(&key).map_or((slot.x, slot.y), |state| (state.x.pos, state.y.pos));
        let before = self.tiles.iter().map(|item| item.key.clone()).collect();
        self.drag = Some(Drag { key, index, before, origin: (x, y), grab: (x - rx, y - ry), pointer: (x, y), active: false });
        true
    }

    fn on_press_move(&mut self, x: f32, y: f32) {
        let Some(area) = self.area else { return };
        let Some(drag) = self.drag.as_mut() else { return };
        drag.pointer = (x, y);
        if !drag.active && (x - drag.origin.0).hypot(y - drag.origin.1) >= DRAG_START_DIP {
            drag.active = true;
            let key = drag.key.clone();
            let count = self.slots();
            for (idx, item) in self.tiles.iter().enumerate() {
                let slot = tile(idx, count, area);
                self.motion.entry(item.key.clone()).or_insert_with(|| Motion::at(slot.x, slot.y));
            }
            self.floating = Some(key);
            self.last_step = Some(Instant::now());
            self.animating = crate::ui::hover::animations_on();
        }
        self.update_drag_order(area);
    }

    fn on_press_end(&mut self, let_go: bool, ctx: &mut Ctx) -> bool {
        let Some(drag) = self.drag.take() else { return false };
        if !drag.active {
            if let_go
                && let Some(area) = self.area
                && tile(drag.index, self.slots(), area).contains(drag.pointer.0, drag.pointer.1)
            {
                self.open_tile(drag.index, ctx);
            }
            return false;
        }
        let animate = crate::ui::hover::animations_on();
        self.floating = Some(drag.key);
        if animate {
            self.last_step.get_or_insert_with(Instant::now);
        } else {
            self.last_step = None;
        }
        self.animating = animate;
        if !let_go {
            self.restore_order(&drag.before);
            return true;
        }
        let shown: Vec<String> = self.tiles.iter().map(|item| item.key.clone()).collect();
        if shown != drag.before {
            let order = reordered(&ctx.cfg.ai.order, &shown);
            let toml = crate::settings::edit::toml_array(&order);
            match crate::settings::edit::save_key("ai", "order", &toml) {
                Ok(_) => {
                    crate::settings::window::reread();
                    ctx.tx.send(AppEvent::ConfigChanged);
                }
                Err(err) => crate::log::debug(&err.to_string()),
            }
        }
        true
    }

    fn draw(&mut self, p: &mut Painter, mut area: RectF, hits: &mut Vec<HitRegion>) {
        if self.adding {
            self.draw_write(p, RectF { h: WRITE_H, ..area }, hits);
            area = RectF { y: area.y + WRITE_H + 10.0, h: area.h - WRITE_H - 10.0, ..area };
        }
        if let Some(one) = self.naming.clone() {
            // As it will look, with the name typed so far.
            let item = super::app_tile(&AiApp { name: self.typed_name(&one), ..one });
            let theme = p.theme.clone();
            return self.draw_tile(p, &theme, &item, tile(0, 1, area), 0.0);
        }
        if self.adding && !self.found.is_empty() {
            let (theme, n) = (p.theme.clone(), self.found.len());
            for i in 0..n {
                let (item, slot) = (self.found[i].clone(), tile(i, n, area));
                self.draw_tile(p, &theme, &item, slot, 0.0);
                hits.push(HitRegion { rect: slot, action: Action::AiPick(i), drag: false });
            }
            return;
        }
        if self.area.is_some_and(|prev| !same_area(prev, area)) {
            self.motion.clear();
            self.floating = self.drag.as_ref().filter(|drag| drag.active).map(|drag| drag.key.clone());
        }
        self.area = Some(area);

        let animate = crate::ui::hover::animations_on();
        let now = Instant::now();
        let dt = self.last_step.map_or(0.0, |prev| now.duration_since(prev).as_secs_f32());
        self.step_motion(area, dt, animate);
        self.last_step = self.animating.then_some(now);

        let theme = p.theme.clone();
        let (count, slots) = (self.tiles.len(), self.slots());
        if slots > count {
            self.draw_add(p, tile(count, slots, area), hits);
        }
        let is_dragging = self.drag.as_ref().is_some_and(|drag| drag.active);
        let floating_key = self.floating.clone();

        if let Some(drag) = self.drag.as_ref().filter(|drag| drag.active) {
            let lift = self.motion.get(&drag.key).map_or(1.0, |state| state.lift.pos).clamp(0.0, 1.0);
            if lift > 0.01 && drag.index < count {
                let slot = tile(drag.index, slots, area);
                p.round_rect(slot, RADIUS, Rgba(theme.accent.0, theme.accent.1, theme.accent.2, (16.0 * lift).round() as u8));
                p.round_rect_stroke(slot, RADIUS, 1.25, Rgba(theme.accent.0, theme.accent.1, theme.accent.2, (96.0 * lift).round() as u8));
            }
        }

        let mut floating_draw: Option<(usize, RectF, f32)> = None;
        for idx in 0..count {
            let slot = tile(idx, slots, area);
            let key = &self.tiles[idx].key;
            let (rect, lift) = match self.motion.get(key) {
                Some(state) => (RectF { x: state.x.pos, y: state.y.pos, w: slot.w, h: slot.h }, state.lift.pos),
                None => (slot, 0.0),
            };
            if floating_key.as_deref() == Some(key.as_str()) {
                floating_draw = Some((idx, rect, lift));
            } else {
                let item = self.tiles[idx].clone();
                self.draw_tile(p, &theme, &item, rect, lift);
            }
            if !is_dragging {
                hits.push(HitRegion { rect: slot, action: Action::Ai(idx), drag: false });
            }
            if self.adding && count > 1 {
                let x = RectF { x: slot.x + slot.w - CROSS - 5.0, y: slot.y + 5.0, w: CROSS, h: CROSS };
                p.round_rect(x, CROSS / 2.0, Rgba(theme.text.0, theme.text.1, theme.text.2, 0x24));
                p.icon(GLYPH_REMOVE, x, 8.0, theme.text);
                hits.push(HitRegion { rect: x, action: Action::AiRemove(idx), drag: false });
            }
            if self.adding && !LINKS.iter().any(|l| l.id == self.tiles[idx].key) {
                let x = RectF { x: slot.x + 5.0, y: slot.y + 5.0, w: CROSS, h: CROSS };
                p.round_rect(x, CROSS / 2.0, Rgba(theme.text.0, theme.text.1, theme.text.2, 0x24));
                p.icon(GLYPH_NAME, x, 9.0, theme.text);
                hits.push(HitRegion { rect: x, action: Action::AiName(idx), drag: false });
            }
        }

        if let Some((idx, rect, lift)) = floating_draw {
            let item = self.tiles[idx].clone();
            self.draw_tile(p, &theme, &item, rect, lift);
        }
    }

    fn on_action(&mut self, action: &Action, ctx: &mut Ctx) -> bool {
        match action {
            Action::Ai(index) => {
                self.open_tile(*index, ctx);
                return false;
            }
            Action::AiWrite => self.field.focus(ctx.hwnd),
            Action::AiAdd if self.adding => self.stop_adding(),
            Action::AiAdd => self.start_adding(ctx),
            Action::AiPick(index) => self.pick(*index, ctx),
            Action::AiKeep => self.add_typed(ctx),
            Action::AiRemove(index) => self.remove(*index, ctx),
            Action::AiName(index) => self.rename(*index, ctx),
            _ => return false,
        }
        true
    }

    fn on_event(&mut self, event: &AppEvent, ctx: &mut Ctx) -> bool {
        if matches!(event, AppEvent::AppsListed) {
            if self.adding && self.naming.is_none() {
                self.apps = super::to_add(&ctx.cfg.ai);
                self.find(&ctx.cfg.ai);
            }
            return self.adding;
        }
        // Changed in Settings meanwhile.
        let changed = matches!(event, AppEvent::ConfigChanged) && self.drag.is_none() && self.tiles != tiles(&ctx.cfg.ai);
        if changed {
            self.show(&ctx.cfg.ai, ctx);
        }
        changed
    }

    fn on_char(&mut self, c: char, ctx: &mut Ctx) -> bool {
        if !self.field.active() {
            return false;
        }
        self.said = None;
        match c {
            '\r' => self.add_typed(ctx),
            CTRL_V => {
                // Only on these keys: the clipboard is read once and not kept.
                if let Some(t) = crate::clipboard::watch::read_text(ctx.hwnd) {
                    self.field.paste(&t);
                }
            }
            '\u{1b}' if self.naming.is_some() || self.field.text.is_empty() => self.stop_adding(),
            c => self.field.type_char(c),
        }
        if self.adding && self.naming.is_none() {
            self.find(&ctx.cfg.ai);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: RectF = RectF { x: 0.0, y: 0.0, w: 528.0, h: 202.0 };

    /// The built-in ones and `n` of the user's own.
    fn with_own(n: usize) -> ToolsPanel {
        let sites = ["https://gemini.google.com/", "https://www.perplexity.ai/", "https://www.phind.com/"];
        let apps = (0..n).map(|i| AiApp { name: format!("Site {i}"), target: sites.get(i).map_or(format!("https://s{i}.example.com/"), |s| s.to_string()) }).collect();
        ToolsPanel { tiles: tiles(&crate::config::AiCfg { apps, ..Default::default() }), ..ToolsPanel::default() }
    }

    #[test]
    fn every_tile_has_its_own_place_and_the_last_one_adds() {
        for n in [0, 1, 3, 9, MAX_TILES - LINKS.len()] {
            let (mut hits, mut panel) = (Vec::new(), with_own(n));
            crate::ui::painter::shot::take(&format!("tools-{n}"), 528, 202, |p| panel.draw(p, AREA, &mut hits));
            let full = n + LINKS.len() == MAX_TILES;
            assert_eq!(hits.len(), n + LINKS.len() + usize::from(!full), "{n}");
            assert_eq!(hits.iter().any(|h| h.action == Action::AiAdd), !full);
            for (i, a) in hits.iter().enumerate() {
                assert!(a.rect.x >= -0.01 && a.rect.y >= -0.01 && a.rect.x + a.rect.w <= AREA.w + 0.01 && a.rect.y + a.rect.h <= AREA.h + 0.01);
                assert!(hits[..i].iter().all(|b| !b.rect.inset(1.0).contains(a.rect.x + a.rect.w / 2.0, a.rect.y + a.rect.h / 2.0)));
            }
        }
    }

    #[test]
    fn while_adding_every_tile_has_a_cross_but_the_last_one_stays() {
        let (mut hits, mut panel) = (Vec::new(), with_own(3));
        panel.adding = true;
        panel.field = Field::typed("chat.deepseek.com");
        crate::ui::painter::shot::take("tools-adding", 528, 202, |p| panel.draw(p, AREA, &mut hits));
        let crosses: Vec<usize> = hits.iter().filter_map(|h| if let Action::AiRemove(i) = h.action { Some(i) } else { None }).collect();
        assert_eq!(crosses, [0, 1, 2, 3, 4, 5]);
        let names: Vec<usize> = hits.iter().filter_map(|h| if let Action::AiName(i) = h.action { Some(i) } else { None }).collect();
        assert_eq!(names, [3, 4, 5], "only the user's own can have another name");
        // The cross and the button lie over what they are on.
        for h in &hits {
            let hit = crate::ui::hit::hit_test(&hits, h.rect.x + h.rect.w / 2.0, h.rect.y + h.rect.h / 2.0).unwrap();
            assert_eq!(hit.action, h.action);
        }
        panel = with_own(0);
        panel.adding = true;
        panel.tiles.truncate(1);
        hits.clear();
        crate::ui::painter::shot::take("tools-one-left", 528, 202, |p| panel.draw(p, AREA, &mut hits));
        assert!(!hits.iter().any(|h| matches!(h.action, Action::AiRemove(_))));
    }

    #[test]
    fn what_is_added_gets_the_name_typed_or_keeps_its_own() {
        let (mut hits, mut panel) = (Vec::new(), with_own(3));
        panel.adding = true;
        panel.field = Field::typed("https://docs.example.com/plan");
        panel.ask_name(from_typed("https://docs.example.com/plan").unwrap());
        let one = panel.naming.clone().unwrap();
        assert_eq!((panel.field.text.as_str(), panel.typed_name(&one).as_str()), ("Example", "Example"));
        crate::ui::painter::shot::take("tools-naming", 528, 202, |p| panel.draw(p, AREA, &mut hits));
        assert!(hits.iter().all(|h| matches!(h.action, Action::AiWrite | Action::AiKeep)), "nothing else can be pressed meanwhile");
        // The first key takes the place of the suggestion.
        " Team plan ".chars().for_each(|c| panel.field.type_char(c));
        assert_eq!(panel.typed_name(&one), "Team plan");
        "x".repeat(80).chars().for_each(|c| panel.field.type_char(c));
        assert_eq!(panel.typed_name(&one).chars().count(), MAX_NAME);
        panel.field.text.clear();
        assert_eq!(panel.typed_name(&one), "Example");
        panel.stop_adding();
        assert!(panel.naming.is_none());
    }

    #[test]
    fn apps_that_fit_what_is_typed_stand_in_place_of_the_tiles() {
        let (mut hits, mut panel) = (Vec::new(), with_own(3));
        panel.adding = true;
        panel.field = Field::typed("s");
        let apps = ["Slack", "Spotify", "Microsoft Store", "Notepad"].map(|n| AiApp { name: n.into(), target: format!(r"shell:AppsFolder\{}!App", n.replace(' ', "")) });
        panel.apps = Some(apps.into());
        panel.find(&Default::default());
        crate::ui::painter::shot::take("tools-found", 528, 202, |p| panel.draw(p, AREA, &mut hits));
        assert_eq!(panel.found.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Slack", "Spotify", "Microsoft Store"]);
        assert_eq!(hits.iter().filter(|h| matches!(h.action, Action::AiPick(_))).count(), 3);
        assert!(!hits.iter().any(|h| matches!(h.action, Action::Ai(_) | Action::AiRemove(_))), "a press never opens or removes what isn't shown");
    }

    #[test]
    fn dragging_across_slots_reorders_tiles_and_keeps_gap_hysteresis() {
        let count = 14;
        let first = tile(0, count, AREA);
        let second = tile(1, count, AREA);
        let gap_x = first.x + first.w + GAP / 2.0;
        let mid_y = first.y + first.h / 2.0;
        assert_eq!(target_slot(gap_x, mid_y, 0, count, AREA), 0);
        assert_eq!(target_slot(second.x + second.w / 2.0, mid_y, 0, count, AREA), 1);

        let second_row = tile(COLUMNS + 2, count, AREA);
        assert_eq!(
            target_slot(second_row.x + second_row.w / 2.0, second_row.y + second_row.h / 2.0, 0, count, AREA),
            COLUMNS + 2
        );
        assert_eq!(target_slot(AREA.w + 40.0, AREA.h + 40.0, 0, count, AREA), count - 1);
        let last_partial = tile(14, 15, AREA);
        assert_eq!(target_slot(last_partial.x + last_partial.w + 50.0, last_partial.y + last_partial.h / 2.0, 0, 15, AREA), 14);
    }

    #[test]
    fn displaced_tiles_glide_smoothly_and_settle_to_rest() {
        let mut panel = with_own(4);
        panel.area = Some(AREA);
        let count = panel.slots();
        let first = tile(0, count, AREA);
        let third = tile(2, count, AREA);
        let start = (first.x + first.w / 2.0, first.y + first.h / 2.0);
        let before: Vec<String> = panel.tiles.iter().map(|item| item.key.clone()).collect();

        panel.drag = Some(Drag {
            key: before[0].clone(),
            index: 0,
            before: before.clone(),
            origin: start,
            grab: (first.w / 2.0, first.h / 2.0),
            pointer: start,
            active: false,
        });

        panel.on_press_move(start.0 + 2.0, start.1 + 1.0);
        assert!(!panel.drag.as_ref().unwrap().active);
        assert_eq!(panel.tiles[0].key, before[0]);

        panel.on_press_move(third.x + third.w / 2.0, third.y + third.h / 2.0);
        assert!(panel.drag.as_ref().unwrap().active);
        assert_eq!(panel.tiles[2].key, before[0]);
        assert_eq!(panel.tiles[0].key, before[1]);

        panel.step_motion(AREA, 0.016, true);
        let shifted = panel.motion.get(&before[1]).expect("spring tracked");
        assert!(shifted.x.pos > first.x && shifted.x.pos < tile(1, count, AREA).x);
        let lifted = panel.motion.get(&before[0]).expect("dragged spring tracked");
        assert!(lifted.lift.pos > 0.0 && lifted.lift.pos < 1.0);
        assert!(panel.tick_ms().is_some());

        panel.drag = None;
        for _ in 0..80 {
            panel.step_motion(AREA, 0.016, true);
        }
        assert!(panel.tick_ms().is_none());
        assert!(panel.floating.is_none());
        assert!(panel.motion.is_empty());
    }

    #[test]
    fn cancelling_a_drag_restores_the_previous_order() {
        let mut panel = with_own(4);
        panel.area = Some(AREA);
        let count = panel.slots();
        let first = tile(0, count, AREA);
        let second = tile(1, count, AREA);
        let before: Vec<String> = panel.tiles.iter().map(|item| item.key.clone()).collect();
        panel.drag = Some(Drag {
            key: before[0].clone(),
            index: 0,
            before: before.clone(),
            origin: (first.x + first.w / 2.0, first.y + first.h / 2.0),
            grab: (first.w / 2.0, first.h / 2.0),
            pointer: (first.x + first.w / 2.0, first.y + first.h / 2.0),
            active: false,
        });
        panel.on_press_move(second.x + second.w / 2.0, second.y + second.h / 2.0);
        assert_eq!(panel.tiles[1].key, before[0]);
        panel.cancel_drag();
        assert_eq!(panel.tiles.iter().map(|item| item.key.clone()).collect::<Vec<_>>(), before);
    }

    #[test]
    #[ignore = "a picture for the README"]
    fn picture_tools() {
        crate::ui::painter::shot::tab(PanelId::Tools, |p, area, hits| ToolsPanel::default().draw(p, area, hits));
    }
}
