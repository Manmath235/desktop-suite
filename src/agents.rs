//! Local read-only coding activity: the opt-in hooks write minimal session
//! snapshots. A background reader publishes changes to the native UI thread.
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender, RecvTimeoutError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use crate::config::Rgba;
use crate::events::{AppEvent, EventSender};
use crate::i18n::{tr, trf};
use crate::layout::RectF;
use crate::panels::{Ctx, Panel, PanelId, StripIndicator};
use crate::popups::PopupKind;
use crate::ui::hit::{Action, HitRegion};
use crate::ui::painter::{Align, Painter, TextStyle};

pub const GLYPH: char = '\u{E943}';
const ACTIVE: Rgba = Rgba(0x82, 0xE6, 0xC3, 0xFF);
const WAIT: Rgba = Rgba(0xFF, 0xC4, 0x7E, 0xFF);
const ERROR: Rgba = Rgba(0xF8, 0x72, 0x86, 0xFF);
const DONE: Rgba = Rgba(0xA8, 0xAD, 0xD0, 0xFF);
const HOUR: u64 = 3_600_000;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Agent { Claude, Codex }
impl Agent {
    fn name(self) -> &'static str { match self { Self::Claude => "Claude Code", Self::Codex => "Codex" } }
    /// As its desktop app is called.
    pub fn short_name(self) -> &'static str { match self { Self::Claude => "Claude", Self::Codex => "Codex" } }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum State { Working, Waiting, Done, Ended }
impl State {
    fn label(self) -> &'static str {
        match self { Self::Working => tr("Working"), Self::Waiting => tr("Needs attention"), Self::Done => tr("Done"), Self::Ended => tr("Ended") }
    }
    fn color(self) -> Rgba { match self { Self::Working => ACTIVE, Self::Waiting => WAIT, Self::Done | Self::Ended => DONE } }
    fn ttl(self) -> u64 {
        match self { Self::Working => 2 * HOUR, Self::Waiting => HOUR, Self::Done => 10 * 60_000, Self::Ended => 0 }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub agent: Agent,
    pub project: String,
    pub state: State,
    pub activity: String,
    pub at: u64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

fn folder() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").filter(|s| !s.is_empty())
        .map(PathBuf::from).or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("AppData").join("Local")))?;
    Some(local.join("AsterDock").join("agent-activity"))
}

fn clean(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(max).collect()
}

fn normalize(s: Session, time: u64) -> Option<Session> {
    if s.id.len() != 64 || !s.id.bytes().all(|b| b.is_ascii_hexdigit())
        || s.state == State::Ended || s.at > time.saturating_add(60_000)
        || time.saturating_sub(s.at) > s.state.ttl() { return None; }
    let mut s = s;
    s.project = clean(&s.project, 70);
    s.activity = clean(&s.activity, 90);
    Some(s)
}

/// Prefer waiting sessions, then recent ones. An ended or old snapshot will
/// disappear automatically even if a terminal was closed without its last hook.
fn collect(dir: &std::path::Path, time: u64) -> Vec<Session> {
    let Ok(entries) = fs::read_dir(dir) else { return vec![] };
    let mut files: Vec<_> = entries.flatten().take(1024).filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.len() != 69 || !name.ends_with(".json") || !name.as_bytes()[..64].iter().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        if !e.file_type().ok()?.is_file() { return None; }
        let md = e.metadata().ok()?;
        if md.len() > 8192 { return None; }
        Some((md.modified().ok()?, e.path(), name[..64].to_string()))
    }).collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let mut unique = HashMap::new();
    for (_, path, id) in files.into_iter().take(128) {
        let Ok(file) = fs::File::open(path) else { continue };
        let mut data = vec![];
        if file.take(8193).read_to_end(&mut data).is_err() || data.len() > 8192 { continue; }
        let Ok(s) = serde_json::from_slice::<Session>(&data) else { continue };
        if s.id != id { continue; }
        if let Some(s) = normalize(s, time) {
            unique.insert(s.id.clone(), s);
        }
    }
    let mut sessions: Vec<_> = unique.into_values().collect();
    sessions.sort_by(|a, b| (b.state == State::Waiting).cmp(&(a.state == State::Waiting))
        .then_with(|| b.at.cmp(&a.at)).then_with(|| a.id.cmp(&b.id)));
    sessions.truncate(5);
    sessions
}

/// Tells of every change until the answer is dropped.
pub fn watch(tx: EventSender) -> Sender<()> {
    let (stop, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut previous = vec![];
        loop {
            let time = now();
            let dir = folder().filter(|d| d.is_dir());
            // Without the hooks there is nothing to look at often.
            let wait = Duration::from_secs(if dir.is_some() { 2 } else { 30 });
            let next = dir.map(|dir| collect(&dir, time)).unwrap_or_default();
            if next != previous {
                tx.send(AppEvent::AgentActivity(next.clone()));
                previous = next;
            }
            match rx.recv_timeout(wait) {
                Err(RecvTimeoutError::Timeout) => {}
                _ => break,
            }
        }
    });
    stop
}

pub struct AgentPanel {
    sessions: Vec<Session>,
    _stop: Option<Sender<()>>,
    popups: Vec<PopupKind>,
    primed: bool,
    scroll: f32,
}
impl AgentPanel {
    pub fn new(tx: EventSender) -> Self {
        Self { sessions: vec![], _stop: Some(watch(tx)), popups: vec![], primed: false, scroll: 0.0 }
    }
    fn change(&mut self, next: &[Session]) -> bool {
        if self.sessions.as_slice() == next { return false; }
        // The robot says it when it is there.
        if self.primed && !crate::robot::is_on() {
            for s in next.iter().filter(|s| s.state == State::Waiting) {
                if !self.sessions.iter().any(|old| old.id == s.id && old.state == State::Waiting) {
                    self.popups.push(PopupKind::Note { glyph: GLYPH, title: format!("{} · {}", s.agent.name(), tr("Needs attention")), detail: tr("Review in desktop dialog or coding tool").to_owned() });
                }
            }
        }
        self.primed = true;
        self.sessions = next.to_vec();
        true
    }
}
fn text(p: &mut Painter, s: &str, r: RectF, size: f32, weight: u16, color: Rgba, align: Align) {
    p.text(s, r, &TextStyle { size, weight, color, align, ..TextStyle::default() });
}
fn faint(c: Rgba, alpha: u8) -> Rgba { Rgba(c.0, c.1, c.2, alpha) }

impl Panel for AgentPanel {
    fn id(&self) -> PanelId { PanelId::Agents }
    fn on_open(&mut self, _ctx: &mut Ctx) { self.primed = true; }
    fn on_close(&mut self, _ctx: &mut Ctx) {}
    fn on_action(&mut self, _a: &Action, _ctx: &mut Ctx) -> bool { false }
    fn on_event(&mut self, e: &AppEvent, _ctx: &mut Ctx) -> bool {
        if let AppEvent::AgentActivity(next) = e { self.change(next) } else { false }
    }
    fn take_popups(&mut self) -> Vec<PopupKind> { std::mem::take(&mut self.popups) }
    fn strip_indicator(&self) -> Option<StripIndicator> {
        let waiting = self.sessions.iter().filter(|s| s.state == State::Waiting).count();
        let running = self.sessions.iter().filter(|s| s.state == State::Working).count();
        (waiting + running > 0).then(|| StripIndicator {
            glyph: GLYPH, color: if waiting > 0 { WAIT } else { ACTIVE },
            badge: Some((waiting + running).to_string()),
        })
    }
    fn smooth_wheel(&self) -> bool { true }
    fn on_wheel(&mut self, delta: i32) -> bool {
        self.scroll = (self.scroll - delta as f32 / 120.0 * 47.0).max(0.0);
        true
    }
    fn set_scroll(&mut self, offset: f32) { self.scroll = offset; }
    fn draw(&mut self, p: &mut Painter, area: RectF, _hits: &mut Vec<HitRegion>) {
        let t = p.theme.clone();
        let left = area.x + 3.0;
        let width = area.w - 6.0;
        let heading = RectF { x: left, y: area.y, w: width, h: 25.0 };
        text(p, tr("Coding activity"), heading, 19.0, 650, t.text, Align::Left);
        let working = self.sessions.iter().filter(|s| s.state == State::Working).count();
        let waiting = self.sessions.iter().filter(|s| s.state == State::Waiting).count();
        let subtitle = if self.sessions.is_empty() { tr("Local activity from Claude Code and Codex").to_owned() }
            else { trf("{} working · {} waiting", &[&working, &waiting]) };
        text(p, &subtitle, RectF { y: area.y+26.0, h: 20.0, ..heading }, 12.0, 400, t.subtext, Align::Left);

        let body = RectF { x: left, y: area.y+54.0, w: width, h: (area.h-80.0).max(0.0) };
        if self.sessions.is_empty() {
            let card = RectF { h: body.h, ..body };
            p.round_rect(card, 16.0, faint(t.text, 0x0C));
            let cy = body.y + body.h / 2.0;
            text(p, tr("No recent sessions"), RectF { x: body.x+12.0, y: cy-24.0, h: 25.0, w: body.w-24.0 }, 15.0, 600, t.text, Align::Center);
            text(p, tr("Run the optional hook setup, then start a coding session."), RectF { x: body.x+12.0, y: cy+2.0, h: 20.0, w: body.w-24.0 }, 12.0, 400, t.subtext, Align::Center);
        } else {
            let step = 53.0;
            let total = self.sessions.len() as f32 * step - 5.0;
            self.scroll = self.scroll.clamp(0.0, (total-body.h).max(0.0));
            crate::ui::scroll::report(body, self.scroll, total, false, step);
            p.push_clip(body);
            for (n, s) in self.sessions.iter().enumerate() {
                let y = body.y+n as f32*step-self.scroll;
                let r = RectF { x: body.x, y, w: body.w-4.0, h: 48.0 };
                if y+r.h < body.y || y > body.y+body.h { continue; }
                let c = s.state.color();
                p.round_rect(r, 13.0, faint(t.text, 0x11));
                p.round_rect_stroke(r, 13.0, 1.0, faint(c, 0x38));
                let icon = RectF { x: r.x+9.0, y: r.y+9.0, w: 30.0, h: 30.0 };
                p.round_rect(icon, 9.0, faint(c, 0x22));
                p.icon(GLYPH, icon, 14.0, c);
                let title = format!("{} · {}", s.agent.name(), if s.project.is_empty() { tr("Project") } else { &s.project });
                let left = r.x+48.0;
                let w = (r.w-164.0).max(20.0);
                text(p, &title, RectF { x:left, y:r.y+4.0,w,h:22.0 }, 13.0, 600, t.text, Align::Left);
                let activity_color = if s.activity.ends_with("failed") { ERROR } else { t.subtext };
                text(p, &s.activity, RectF { x:left, y:r.y+25.0,w,h:17.0 }, 11.5, 400, activity_color, Align::Left);
                let pill = RectF { x:r.x+r.w-107.0,y:r.y+13.0,w:98.0,h:22.0 };
                p.round_rect(pill, 11.0, faint(c, 0x20));
                text(p, s.state.label(), pill.inset(1.0), 11.0, 600, c, Align::Center);
            }
            p.pop_clip();
        }
        text(p, tr("Local activity · Review permissions in desktop dialog or terminal"), RectF { x:left,y:area.y+area.h-22.0,w:width,h:20.0 }, 11.0, 400, t.subtext, Align::Left);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn session(state: State, at: u64) -> Session {
        Session { id: "a".repeat(64), agent: Agent::Claude, project: "project".into(), state, activity: "Working".into(), at }
    }
    #[test] fn ended_and_stale_sessions_are_hidden() {
        let t=10*HOUR;
        assert!(normalize(session(State::Working,t-2*HOUR-1),t).is_none());
        assert!(normalize(session(State::Ended,t),t).is_none());
        assert!(normalize(session(State::Waiting,t-1000),t).is_some());
        assert!(normalize(session(State::Working,t+60_001),t).is_none());
    }
    #[test] fn trims_display_fields() {
        let mut s=session(State::Done,HOUR);
        s.project="a\n".repeat(200);
        assert_eq!(normalize(s,HOUR).unwrap().project, "a".repeat(70));
    }
    #[test] #[ignore] fn picture_agents() {
        let mut panel=AgentPanel { sessions: vec![session(State::Working,now()),Session { id:"b".repeat(64),agent:Agent::Codex,project:"Desktop client".into(),state:State::Waiting,activity:"Permission requested".into(),at:now() }],_stop:None,popups:vec![],primed:true,scroll:0.0 };
        crate::ui::painter::shot::tab(PanelId::Agents, |p,area,hits| panel.draw(p,area,hits));
    }
}
