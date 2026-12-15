//! Ayarlar: şema, göçler ve atomik dosya deposu (ARCHITECTURE.md §12.1).

mod migrate;
mod schema;
mod store;

pub use migrate::migrate;
pub use schema::*;
pub use store::{LoadOutcome, SettingsStore, apply_patch};
