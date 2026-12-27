//! Lite Editor library root.
//!
//! Organized into strict layers:
//! - [`core`] — pure, GUI-agnostic domain logic
//! - [`config`] — persistent settings and CLI parsing
//! - [`platform`] — OS-specific integrations (Windows)
//! - [`ui`] — stateless iced view builders
//! - [`app`] — application state machine and orchestration

pub mod app;
pub mod config;
pub mod core;
pub mod platform;
pub mod ui;
