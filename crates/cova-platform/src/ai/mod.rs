//! Claude kullanım kaynakları (ARCHITECTURE.md §8.A).
//!
//! - `cli_watcher`: yerel Claude Code günlükleri (LocalCli, tahmini).
//! - `admin_api`: Anthropic Admin API (AdminApi).
//! - `claude`: kaynakları zamanlayan ve tarayıcı köprüsünün okumalarını ekleyen
//!   `AiProvider`.
//!
//! Öncelik, bayatlık ve uyarı hesabı `cova_core::ai::aggregator` içindedir.

pub mod admin_api;
pub mod claude;
pub mod cli_watcher;

pub use claude::{ClaudeEnv, ClaudeProvider};
