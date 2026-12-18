//! AI kullanım motoru (ARCHITECTURE.md §8.A).
//!
//! Bu modül yalnızca saf mantık içerir: dosya okuma, ağ ve süreç taraması
//! `cova-platform` içindedir. Böylece her parça sabit girdilerle test edilebilir.
//!
//! - [`aggregator`]: kaynakları önceliğe göre birleştirir, bayatlığı ve tahmini
//!   yüzdeyi hesaplar, uyarı seviyesini belirler.
//! - [`jsonl`]: Claude Code oturum dosyalarının toleranslı satır ayrıştırıcısı.
//! - [`blocks`]: 5 saatlik kullanım blokları ve etkin oturum özeti.
//! - [`claude_dir`]: `.claude` dizininin seçimi (özel yol > `CLAUDE_CONFIG_DIR` > varsayılan).
//! - [`admin`]: Anthropic Admin API anahtar sınıflandırması ve yanıt ayrıştırma.
//! - [`plan`]: abonelik planları ve tahmini 5 saatlik bütçe (Aşama 2).
//! - [`history`]: günlük/haftalık/aylık token geçmişi (saatlik kovalar).
//! - [`pricing`]: model başına tahmini API liste fiyatı.
//! - [`status`]: Claude Code oturum durumu (çalışıyor / onay bekliyor / tamamlandı).
//! - [`notify`]: %80, %95 ve yenilenme masaüstü bildirimleri.
//! - [`time`]: RFC 3339 zaman damgası okuma/yazma (dış bağımlılık yok).

pub mod admin;
pub mod aggregator;
pub mod blocks;
pub mod claude_dir;
pub mod history;
pub mod jsonl;
pub mod notify;
pub mod plan;
pub mod pricing;
pub mod status;
pub mod time;

pub use plan::{Budget, BudgetBasis, ClaudePlan, plan_budget};

pub use aggregator::{
    AlertThresholds, STALE_AFTER_MS, StateInput, alert_for, alert_level, apply_budget, build_state,
    merge,
};

/// Claude sağlayıcısının kimliği; okumalarda `provider` alanı.
pub const CLAUDE_PROVIDER: &str = "claude";
