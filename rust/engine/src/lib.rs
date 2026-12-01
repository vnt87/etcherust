//! The engine: drive listing and access, image sources, the write and verify sink, the write job,
//! and the settings file shared with the original app (ADR-005). No UI code is here: the iced app
//! (rust/app) and the GPUI app (rust/gpui-app) both use it.

pub mod job;
pub mod settings;
pub mod sink;
pub mod source;
pub mod win;
