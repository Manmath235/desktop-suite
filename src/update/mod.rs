//! Fork update isolation: no upstream download, automatic or manual.
use std::cell::RefCell;
use crate::events::{AppEvent, EventSender};
use crate::window::tray::TrayCommand;
#[derive(Clone, Debug, PartialEq)]
pub struct Offer { pub version: String }
pub const PAGE: &str = "https://github.com/Rover1218/PixelPerch";
pub const CHANNEL: &str = "https://www.youtube.com/@Rover_Op";
pub const SPONSOR: &str = "https://github.com/sponsors/Rover1218";
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Status { #[default] Unknown, Looking, Latest, Ready(Offer), Trouble }
thread_local! { static TO_APP: RefCell<Option<EventSender>> = const { RefCell::new(None) }; }
pub fn sync(_by_itself: bool, tx: &EventSender) { TO_APP.set(Some(tx.clone())); }
pub fn status() -> Status { Status::Unknown }
pub fn check_now() {}
pub fn ask_install() {}
pub fn ask_restart() {
    TO_APP.with_borrow(|t| { if let Some(tx) = t { tx.send(AppEvent::Run(TrayCommand::Restart)); } });
}
pub fn note(_now: Status) -> bool { false }
pub fn install() -> Result<(), String> { Err("Manual fork updates only".into()) }
#[derive(Debug, PartialEq)]
pub enum Finished { New, Not }
pub fn finish() -> Option<Finished> { None }
