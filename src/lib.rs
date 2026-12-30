//! Lite Editor library root.
//!
//! Organized into strict layers:
//! - [`core`] — pure, GUI-agnostic domain logic
//! - [`plugins`] — declarative, data-only language packs and registry (`F8.1`)
//! - [`syntax`] — lazy, viewport-bounded Tree-sitter syntax highlighting (`F5`)
//! - [`config`] — persistent settings and CLI parsing
//! - [`platform`] — OS-specific integrations (Windows)
//! - [`ui`] — stateless iced view builders
//! - [`app`] — application state machine and orchestration

pub mod app;
pub mod config;
pub mod core;
pub mod platform;
pub mod plugins;
pub mod syntax;
pub mod ui;
