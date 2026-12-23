//! Portable builds must not register the upstream package or trust its certificate.
use std::path::Path;
use windows::core::{Error, HRESULT, Result};
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome { Done, Declined, Failed(String) }
fn unavailable() -> Outcome { Outcome::Failed("Windows notification mirroring requires a separately signed application package.".into()) }
pub fn belonging(program: &[u8], _app: bool) -> std::result::Result<Vec<u8>, String> { Ok(program.to_vec()) }
pub fn trusted() -> bool { false }
pub fn trust(_on: bool) -> Result<()> { Err(Error::new(HRESULT(0x80004001u32 as i32), "Portable preview has no package identity")) }
pub fn register(_dir: &Path, _ask: bool) -> Outcome { unavailable() }
pub fn set_up(_exe: &Path) -> Outcome { unavailable() }
pub fn refresh(_dir: &Path) {}
pub fn unregister() {}
