//! Cova çekirdeği.
//!
//! Bu crate bilinçli olarak Tauri, `windows` veya ağ kodu içermez; yalnızca saf
//! mantık ve veri tipleri vardır. Böylece her platformda `cargo test` ile test
//! edilebilir. Mimari için `ARCHITECTURE.md` §4 ve §6'ya bakın.

pub mod ai;
pub mod arbiter;
pub mod bridge;
pub mod clipboard;
pub mod diag;
pub mod dock;
pub mod error;
pub mod focus;
pub mod focus_log;
pub mod fsutil;
pub mod fullscreen;
pub mod hud;
pub mod island;
pub mod license;
pub mod links;
pub mod model;
pub mod palette;
pub mod polar;
pub mod settings;
pub mod shelf;
pub mod shortcut;
pub mod text_transform;
pub mod update;

pub use error::CoreError;
