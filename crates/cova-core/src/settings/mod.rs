//! Ayarlar: şema, göçler ve atomik dosya deposu (ARCHITECTURE.md §12.1).

mod backup;
mod migrate;
mod schema;
mod store;

pub use backup::{BACKUP_FORMAT, MAX_BACKUP_BYTES, backup_file_name, export_backup, import_backup};
pub use migrate::migrate;
pub use schema::*;
pub use store::{LoadOutcome, SettingsStore, apply_patch};
