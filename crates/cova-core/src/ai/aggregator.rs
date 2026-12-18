//! AI kullanım birleştirici (ARCHITECTURE.md §8.A).
//!
//! Aynı sağlayıcı, pencere ve etiket için birden çok kaynaktan okuma gelebilir.
//! Öncelik: tarayıcı köprüsü (kesin) > Admin API > yerel CLI (tahmini) > mock.
//! 15 dakikadan eski ya da yenilenme anı geçmiş okumalar bayat sayılır: başka taze
//! okuma varsa ona yenilir, yoksa soluk gösterilir ve uyarı üretmez.
//!
//! Kesin yüzde yoksa ve kullanıcı 5 saatlik token bütçesi tanımladıysa yüzde
//! bütçeden tahmin edilir (`confidence = Estimated`, arayüzde `~` ön ekiyle).

use super::plan::Budget;
use crate::model::{
    AiAlert, AiSourceStatus, AiState, AiUsage, AlertLevel, CliSession, CliStatus, Confidence,
    DataSource, EpochMs, UsageWindowKind,
};

/// Bu süreden eski okumalar bayat sayılır.
pub const STALE_AFTER_MS: u64 = 15 * 60 * 1000;

fn source_rank(source: DataSource) -> u8 {
    match source {
        DataSource::BrowserBridge => 4,
        DataSource::AdminApi => 3,
        DataSource::LocalCli => 2,
        DataSource::Mock => 1,
    }
}

fn window_rank(w: UsageWindowKind) -> u8 {
    match w {
        UsageWindowKind::Session5h => 0,
        UsageWindowKind::Weekly => 1,
        UsageWindowKind::WeeklyModel => 2,
        UsageWindowKind::Monthly => 3,
    }
}

/// Uyarı eşikleri (yüzde).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlertThresholds {
    pub warn_pct: f32,
    pub critical_pct: f32,
}

impl Default for AlertThresholds {
    fn default() -> Self {
        Self {
            warn_pct: 80.0,
            critical_pct: 95.0,
        }
    }
}

fn is_stale(r: &AiUsage, now_ms: EpochMs) -> bool {
    now_ms.saturating_sub(r.observed_at_ms) > STALE_AFTER_MS
        || r.resets_at_ms.is_some_and(|t| t <= now_ms)
}

fn clamp_pct(p: Option<f32>) -> Option<f32> {
    p.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 100.0))
}

/// Her (sağlayıcı, pencere, etiket) için en iyi okumayı seçer ve `stale` alanını doldurur.
/// Sonuç pencere sırasına göre dizilir (oturum, haftalık, model, aylık).
#[must_use]
pub fn merge(readings: &[AiUsage], now_ms: EpochMs) -> Vec<AiUsage> {
    let mut best: Vec<AiUsage> = Vec::new();
    for r in readings {
        let mut r = r.clone();
        r.stale = is_stale(&r, now_ms);
        r.used_pct = clamp_pct(r.used_pct);
        let same =
            |b: &AiUsage| b.provider == r.provider && b.window == r.window && b.label == r.label;
        match best.iter_mut().find(|b| same(b)) {
            None => best.push(r),
            Some(current) => {
                let better = match (r.stale, current.stale) {
                    (false, true) => true,
                    (true, false) => false,
                    _ => {
                        let (a, b) = (source_rank(r.source), source_rank(current.source));
                        a > b || (a == b && r.observed_at_ms > current.observed_at_ms)
                    }
                };
                if better {
                    *current = r;
                }
            }
        }
    }
    best.sort_by(|a, b| {
        a.provider
            .cmp(&b.provider)
            .then(window_rank(a.window).cmp(&window_rank(b.window)))
            .then(a.label.cmp(&b.label))
    });
    best
}

/// Kesin yüzdesi olmayan 5 saatlik okumalara bütçeden tahmini yüzde ekler.
pub fn apply_budget(usages: &mut [AiUsage], budget: Option<Budget>) {
    let Some(budget) = budget.filter(|b| b.tokens > 0) else {
        return;
    };
    for u in usages
        .iter_mut()
        .filter(|u| u.window == UsageWindowKind::Session5h && u.used_pct.is_none())
    {
        if let Some(t) = u.tokens {
            u.used_pct = Some(budget.pct(&t));
            u.confidence = Confidence::Estimated;
        }
    }
}

pub(crate) fn level_of(pct: f32, t: AlertThresholds) -> AlertLevel {
    if pct >= t.critical_pct {
        AlertLevel::Red
    } else if pct >= t.warn_pct {
        AlertLevel::Amber
    } else {
        AlertLevel::None
    }
}

/// En yüksek uyarıyı ve onu belirleyen pencereyi bulur. Bayat okumalar sayılmaz.
#[must_use]
pub fn alert_for(usages: &[AiUsage], t: AlertThresholds) -> AiAlert {
    let top = usages
        .iter()
        .filter(|u| !u.stale)
        .filter_map(|u| u.used_pct.map(|p| (p, u)))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    match top {
        Some((pct, u)) if level_of(pct, t) != AlertLevel::None => AiAlert {
            level: level_of(pct, t),
            window: Some(u.window),
            used_pct: Some(pct),
            estimated: u.confidence == Confidence::Estimated,
            resets_at_ms: u.resets_at_ms,
        },
        _ => AiAlert {
            level: AlertLevel::None,
            window: None,
            used_pct: None,
            estimated: false,
            resets_at_ms: None,
        },
    }
}

/// Yalnızca seviye.
#[must_use]
pub fn alert_level(usages: &[AiUsage], t: AlertThresholds) -> AlertLevel {
    alert_for(usages, t).level
}

/// `build_state` girdisi.
#[derive(Debug, Clone, Default)]
pub struct StateInput<'a> {
    pub readings: &'a [AiUsage],
    pub active: bool,
    pub cli: Option<CliSession>,
    pub plan: Option<String>,
    pub sources: Vec<AiSourceStatus>,
    pub budget: Option<Budget>,
    /// Claude Code oturumunun son olaydan çıkarılan durumu.
    pub cli_status: Option<CliStatus>,
}

/// Okumalardan arayüze gidecek durumu üretir.
#[must_use]
pub fn build_state(input: StateInput<'_>, now_ms: EpochMs, t: AlertThresholds) -> AiState {
    let mut usages = merge(input.readings, now_ms);
    apply_budget(&mut usages, input.budget);
    let alert = alert_level(&usages, t);
    let cli = input.cli.filter(|c| c.resets_at_ms > now_ms);
    AiState {
        active: input.active,
        usages,
        alert,
        cli,
        plan: input.plan,
        sources: input.sources,
        budget: input.budget,
        cli_status: input.cli_status,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::plan::BudgetBasis;
    use crate::model::TokenCounts;

    fn reading(source: DataSource, pct: Option<f32>, at: u64) -> AiUsage {
        let mut u = AiUsage::new(
            "claude",
            UsageWindowKind::Session5h,
            source,
            Confidence::Exact,
            at,
        );
        u.used_pct = pct;
        u
    }

    #[test]
    fn bridge_beats_admin_beats_local_cli_when_fresh() {
        let now = 1_000_000;
        let merged = merge(
            &[
                reading(DataSource::LocalCli, Some(40.0), now),
                reading(DataSource::BrowserBridge, Some(72.0), now - 1000),
                reading(DataSource::AdminApi, None, now),
            ],
            now,
        );
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].source, DataSource::BrowserBridge);
        let merged = merge(
            &[
                reading(DataSource::LocalCli, None, now),
                reading(DataSource::AdminApi, None, now - 5),
            ],
            now,
        );
        assert_eq!(merged[0].source, DataSource::AdminApi);
    }

    #[test]
    fn stale_after_fifteen_minutes() {
        let now = 10 * STALE_AFTER_MS;
        let merged = merge(
            &[
                reading(
                    DataSource::BrowserBridge,
                    Some(72.0),
                    now - STALE_AFTER_MS - 1,
                ),
                reading(DataSource::LocalCli, Some(40.0), now),
            ],
            now,
        );
        assert_eq!(merged[0].source, DataSource::LocalCli);
        assert!(!merged[0].stale);
        let only_old = merge(
            &[reading(
                DataSource::BrowserBridge,
                Some(99.0),
                now - STALE_AFTER_MS - 1,
            )],
            now,
        );
        assert!(only_old[0].stale);
        assert_eq!(
            alert_level(&only_old, AlertThresholds::default()),
            AlertLevel::None
        );
        let at_edge = merge(
            &[reading(
                DataSource::BrowserBridge,
                Some(1.0),
                now - STALE_AFTER_MS,
            )],
            now,
        );
        assert!(!at_edge[0].stale);
    }

    #[test]
    fn passed_reset_makes_reading_stale() {
        let mut r = reading(DataSource::BrowserBridge, Some(99.0), 100);
        r.resets_at_ms = Some(150);
        assert!(!merge(&[r.clone()], 149)[0].stale);
        assert!(merge(&[r], 150)[0].stale);
    }

    #[test]
    fn windows_and_labels_are_kept_apart_and_sorted() {
        let now = 5;
        let mut weekly = reading(DataSource::Mock, Some(10.0), now);
        weekly.window = UsageWindowKind::Weekly;
        let mut opus = reading(DataSource::BrowserBridge, Some(30.0), now);
        opus.window = UsageWindowKind::WeeklyModel;
        opus.label = Some("Opus".into());
        let mut sonnet = opus.clone();
        sonnet.label = Some("Sonnet".into());
        let merged = merge(
            &[
                sonnet,
                opus,
                weekly,
                reading(DataSource::Mock, Some(50.0), now),
            ],
            now,
        );
        let order: Vec<_> = merged.iter().map(|u| (u.window, u.label.clone())).collect();
        assert_eq!(
            order,
            [
                (UsageWindowKind::Session5h, None),
                (UsageWindowKind::Weekly, None),
                (UsageWindowKind::WeeklyModel, Some("Opus".into())),
                (UsageWindowKind::WeeklyModel, Some("Sonnet".into())),
            ]
        );
    }

    #[test]
    fn percentages_are_clamped() {
        let merged = merge(&[reading(DataSource::Mock, Some(140.0), 0)], 0);
        assert_eq!(merged[0].used_pct, Some(100.0));
        let nan = merge(&[reading(DataSource::Mock, Some(f32::NAN), 0)], 0);
        assert_eq!(nan[0].used_pct, None);
    }

    #[test]
    fn budget_estimate_only_without_exact_pct() {
        let mut cli = reading(DataSource::LocalCli, None, 0);
        cli.confidence = Confidence::Estimated;
        cli.tokens = Some(TokenCounts {
            input: 100_000,
            output: 50_000,
            cache_creation: 50_000,
            cache_read: 9_000_000,
        });
        let mut exact = reading(DataSource::BrowserBridge, Some(12.0), 0);
        exact.window = UsageWindowKind::Weekly;
        let mut v = vec![cli, exact];
        apply_budget(
            &mut v,
            Some(Budget {
                tokens: 250_000,
                basis: BudgetBasis::Billable,
            }),
        );
        assert_eq!(v[0].used_pct, Some(80.0), "önbellek okuması sayılmaz");
        assert_eq!(v[0].confidence, Confidence::Estimated);
        assert_eq!(v[1].used_pct, Some(12.0));
        let mut none = vec![reading(DataSource::LocalCli, None, 0)];
        apply_budget(
            &mut none,
            Some(Budget {
                tokens: 0,
                basis: BudgetBasis::Billable,
            }),
        );
        assert_eq!(none[0].used_pct, None);
    }

    #[test]
    fn alert_thresholds_and_detail() {
        let t = AlertThresholds::default();
        assert_eq!(
            alert_level(&merge(&[reading(DataSource::Mock, Some(79.9), 0)], 0), t),
            AlertLevel::None
        );
        assert_eq!(
            alert_level(&merge(&[reading(DataSource::Mock, Some(80.0), 0)], 0), t),
            AlertLevel::Amber
        );
        assert_eq!(
            alert_level(&merge(&[reading(DataSource::Mock, Some(95.0), 0)], 0), t),
            AlertLevel::Red
        );
        assert_eq!(alert_level(&[], t), AlertLevel::None);

        let mut weekly = reading(DataSource::BrowserBridge, Some(96.0), 0);
        weekly.window = UsageWindowKind::Weekly;
        weekly.resets_at_ms = Some(10_000);
        let a = alert_for(
            &merge(
                &[reading(DataSource::BrowserBridge, Some(85.0), 0), weekly],
                0,
            ),
            t,
        );
        assert_eq!(a.level, AlertLevel::Red);
        assert_eq!(a.window, Some(UsageWindowKind::Weekly));
        assert_eq!(a.resets_at_ms, Some(10_000));
        assert!(!a.estimated);
    }

    #[test]
    fn build_state_estimates_and_drops_finished_cli_block() {
        let mut cli = reading(DataSource::LocalCli, None, 0);
        cli.tokens = Some(TokenCounts {
            input: 960,
            output: 0,
            cache_creation: 0,
            cache_read: 0,
        });
        let session = CliSession {
            block_started_at_ms: 0,
            resets_at_ms: 100,
            last_activity_ms: 0,
            tokens: TokenCounts::default(),
            messages: 1,
            model: None,
        };
        let s = build_state(
            StateInput {
                readings: &[cli],
                active: true,
                cli: Some(session.clone()),
                budget: Some(Budget {
                    tokens: 1000,
                    basis: BudgetBasis::InputOutput,
                }),
                ..StateInput::default()
            },
            50,
            AlertThresholds::default(),
        );
        assert_eq!(s.alert, AlertLevel::Red);
        assert!(s.cli.is_some());
        let later = build_state(
            StateInput {
                cli: Some(session),
                ..StateInput::default()
            },
            100,
            AlertThresholds::default(),
        );
        assert!(later.cli.is_none());
    }
}
