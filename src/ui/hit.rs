//! Clickable regions recorded while drawing, and hit testing (pure).

use crate::layout::RectF;
use crate::panels::PanelId;

/// Something the user can do by clicking. Panel tasks add their own variants.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    SelectTab(PanelId),
    /// Put the fetched update in place.
    Update,
    Clip(crate::clipboard::panel::ClipAction),
    Notif(crate::notifications::panel::NotifAction),
    Ctl(crate::controls::panel::CtlAction),
    Cal(crate::calendar::panel::CalAction),
    Todo(crate::todo::panel::TodoAction),
    Widget(crate::widgets::panel::WidgetAction),
    Search(crate::search::panel::SearchAction),
    Tool(crate::screenshots::panel::ToolAction),
    Shelf(crate::shelf::panel::ShelfAction),
    /// Opens something from the Tools tab.
    Ai(usize),
    /// Something of the user's own for the Tools tab: show or put away its field.
    AiAdd,
    /// Type in it.
    AiWrite,
    /// Keep what is typed there.
    AiKeep,
    /// Add app number `n` of those found.
    AiPick(usize),
    /// Take tile number `n` away.
    AiRemove(usize),
    /// Gives one of the user's own tiles another name.
    AiName(usize),
}

/// A clickable rectangle (DIPs, relative to the island content) and what it does.
#[derive(Clone, Debug, PartialEq)]
pub struct HitRegion {
    pub rect: RectF,
    pub action: Action,
    /// The region can start a drag (clipboard drag-out).
    pub drag: bool,
}

/// What a drag on a `drag` region reports at fraction `f` across it;
/// `done` on release. None: that region doesn't slide.
pub fn drag_action(base: &Action, f: f32, done: bool) -> Option<Action> {
    use crate::controls::panel::CtlAction;
    match base {
        Action::Ctl(CtlAction::Slider(s)) => Some(Action::Ctl(CtlAction::Slide(*s, f, done))),
        _ => None,
    }
}

/// What holding and moving a region does instead of its click: dragging
/// something out of the island.
pub fn drag_out(a: &Action) -> Option<Action> {
    use crate::clipboard::panel::ClipAction;
    use crate::shelf::panel::ShelfAction;
    match a {
        Action::Clip(ClipAction::Copy(id)) => Some(Action::Clip(ClipAction::DragStart(*id))),
        Action::Shelf(ShelfAction::Show(path)) => Some(Action::Shelf(ShelfAction::Drag(path.clone()))),
        Action::Shelf(ShelfAction::All) => Some(Action::Shelf(ShelfAction::DragAll)),
        _ => None,
    }
}

/// The region under a point; the last drawn (topmost) wins.
pub fn hit_test(regions: &[HitRegion], x: f32, y: f32) -> Option<&HitRegion> {
    regions.iter().rev().find(|r| r.rect.contains(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::RectF;
    use crate::panels::PanelId;

    fn region(x: f32, id: PanelId) -> HitRegion {
        HitRegion { rect: RectF { x, y: 0.0, w: 10.0, h: 10.0 }, action: Action::SelectTab(id), drag: false }
    }

    #[test]
    fn hit_test_last_drawn_wins_and_misses_return_none() {
        let regions = [region(0.0, PanelId::Search), region(5.0, PanelId::Clipboard)];
        assert_eq!(hit_test(&regions, 7.0, 5.0).unwrap().action, Action::SelectTab(PanelId::Clipboard));
        assert_eq!(hit_test(&regions, 2.0, 5.0).unwrap().action, Action::SelectTab(PanelId::Search));
        assert!(hit_test(&regions, 50.0, 5.0).is_none());
    }

    #[test]
    fn dragging_a_control_slider_reports_that_slider() {
        use crate::controls::panel::{CtlAction, Slider};
        let vol = Action::Ctl(CtlAction::Slider(Slider::Volume));
        assert_eq!(drag_action(&vol, 0.4, false), Some(Action::Ctl(CtlAction::Slide(Slider::Volume, 0.4, false))));
        assert_eq!(drag_action(&vol, 0.7, true), Some(Action::Ctl(CtlAction::Slide(Slider::Volume, 0.7, true))));
        assert_eq!(drag_action(&Action::AiAdd, 0.3, true), None);
    }
}
