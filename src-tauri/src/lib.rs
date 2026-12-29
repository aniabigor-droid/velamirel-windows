//! Vela Mirel for Windows — platform layer shared by the Tauri shell and tests.
//!
//! `proxy` (system proxy), `wfp` (kill switch) and `core` (C ABI loader) carry no
//! Tauri dependency, so they are unit-testable with `--no-default-features`.
#![deny(warnings)]

pub mod core;

#[cfg(windows)]
pub mod proxy;
#[cfg(windows)]
pub mod wfp;

#[cfg(feature = "app")]
pub mod autostart;
#[cfg(feature = "app")]
pub mod commands;
