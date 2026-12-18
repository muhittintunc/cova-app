//! AI kullanım bildirimleri (Aşama 2).
//!
//! Kullanım uyarı (varsayılan %80) ya da kritik (%95) eşiğini geçtiğinde ve 5
//! saatlik pencere yenilendiğinde bir kez bildirim üretir. Aynı pencere için aynı
//! eşik tekrar bildirilmez; pencerenin kimliği yenilenme zamanından (30 dakikalık
//! dilime yuvarlanmış) çıkarılır, çünkü tarayıcıdan okunan "x sa y dk sonra"
//! ifadesi her okumada birkaç dakika oynar.
//!
//! Yenilenme bildirimi yalnızca o pencerede uyarı eşiğine ulaşılmışsa gönderilir;
//! kullanıcının sınırla hiç karşılaşmadığı her 5 saatte bir bildirim gürültü olur.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::aggregator::{AlertThresholds, level_of};
use crate::model::{AiUsage, AlertLevel, EpochMs, UsageWindowKind};

/// Pencere kimliği için yenilenme zamanının yuvarlandığı dilim.
pub const RESET_SLOT_MS: EpochMs = 30 * 60 * 1000;

/// Masaüstüne ve adaya giden bildirim (`ai://notice`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum AiNotice {
    /// Kullanım bir eşiği geçti.
    Threshold {
        level: AlertLevel,
        window: UsageWindowKind,
        label: Option<String>,
        #[serde(rename = "usedPct")]
        used_pct: f32,
        estimated: bool,
        #[serde(rename = "resetsAtMs")]
        #[ts(type = "number | null")]
        resets_at_ms: Option<EpochMs>,
    },
    /// 5 saatlik pencere yenilendi.
    Reset,
}

type WindowKey = (UsageWindowKind, Option<String>, Option<EpochMs>);

#[derive(Debug, Default)]
pub struct AiNotifier {
    fired: BTreeMap<WindowKey, AlertLevel>,
    /// İzlenen 5 saatlik pencerenin yenilenme zamanı ve uyarıya ulaşıp ulaşmadığı.
    session: Option<(EpochMs, bool)>,
}

fn slot(ms: EpochMs) -> EpochMs {
    ms / RESET_SLOT_MS * RESET_SLOT_MS
}

impl AiNotifier {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Yeni okumaları değerlendirir; gönderilmesi gereken bildirimleri döndürür.
    pub fn observe(
        &mut self,
        usages: &[AiUsage],
        t: AlertThresholds,
        now_ms: EpochMs,
    ) -> Vec<AiNotice> {
        let mut out = Vec::new();
        // Önce biten pencereyi bildir: yeni pencerenin eşikleri ondan sonra gelir.
        if let Some((resets_at, warned)) = self.session
            && resets_at <= now_ms
        {
            if warned {
                out.push(AiNotice::Reset);
            }
            self.session = None;
        }

        let mut session_now: Option<(EpochMs, bool)> = None;
        for u in usages.iter().filter(|u| !u.stale) {
            let Some(pct) = u.used_pct else { continue };
            let level = level_of(pct, t);
            if u.window == UsageWindowKind::Session5h
                && let Some(r) = u.resets_at_ms.filter(|r| *r > now_ms)
            {
                let warned = level >= AlertLevel::Amber;
                session_now = Some(match session_now {
                    Some((r0, w0)) => (r0.max(r), w0 || warned),
                    None => (r, warned),
                });
            }
            let key = (u.window, u.label.clone(), u.resets_at_ms.map(slot));
            let prev = self.fired.get(&key).copied().unwrap_or(AlertLevel::None);
            if level > prev {
                self.fired.insert(key, level);
                out.push(AiNotice::Threshold {
                    level,
                    window: u.window,
                    label: u.label.clone(),
                    used_pct: pct,
                    estimated: u.confidence == crate::model::Confidence::Estimated,
                    resets_at_ms: u.resets_at_ms,
                });
            }
        }

        if let Some((r, warned)) = session_now {
            self.session = Some(match self.session {
                Some((r0, w0)) if r0.abs_diff(r) <= RESET_SLOT_MS => (r, w0 || warned),
                _ => (r, warned),
            });
        }
        // Bitmiş pencerelerin kayıtları bir gün sonra unutulur.
        let keep_after = now_ms.saturating_sub(24 * 60 * 60 * 1000);
        self.fired
            .retain(|(_, _, r), _| r.is_none_or(|r| r >= keep_after));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Confidence, DataSource};

    fn u(pct: f32, resets: EpochMs) -> AiUsage {
        let mut x = AiUsage::new(
            "claude",
            UsageWindowKind::Session5h,
            DataSource::BrowserBridge,
            Confidence::Exact,
            0,
        );
        x.used_pct = Some(pct);
        x.resets_at_ms = Some(resets);
        x
    }

    fn levels(n: &[AiNotice]) -> Vec<String> {
        n.iter()
            .map(|x| match x {
                AiNotice::Threshold { level, .. } => format!("{level:?}"),
                AiNotice::Reset => "Reset".into(),
            })
            .collect()
    }

    #[test]
    fn each_threshold_fires_once_per_window() {
        let t = AlertThresholds::default();
        let mut n = AiNotifier::new();
        let r = 5 * 3_600_000;
        assert!(n.observe(&[u(50.0, r)], t, 0).is_empty());
        assert_eq!(levels(&n.observe(&[u(81.0, r)], t, 1)), ["Amber"]);
        assert!(
            n.observe(&[u(85.0, r + 120_000)], t, 2).is_empty(),
            "dakika oynaması"
        );
        assert_eq!(levels(&n.observe(&[u(96.0, r)], t, 3)), ["Red"]);
        assert!(n.observe(&[u(97.0, r)], t, 4).is_empty());
    }

    #[test]
    fn jump_straight_to_red_fires_only_red() {
        let mut n = AiNotifier::new();
        let out = n.observe(&[u(99.0, 10_000_000)], AlertThresholds::default(), 0);
        assert_eq!(levels(&out), ["Red"]);
    }

    #[test]
    fn reset_is_announced_only_after_a_warning() {
        let t = AlertThresholds::default();
        let r = 3_600_000;
        let mut quiet = AiNotifier::new();
        quiet.observe(&[u(20.0, r)], t, 0);
        assert!(quiet.observe(&[], t, r + 1).is_empty());

        let mut n = AiNotifier::new();
        n.observe(&[u(90.0, r)], t, 0);
        assert_eq!(levels(&n.observe(&[], t, r + 1)), ["Reset"]);
        assert!(n.observe(&[], t, r + 2).is_empty(), "bir kez");
        // Yeni pencere: eşik yeniden bildirilir.
        let next = r + 5 * 3_600_000;
        assert_eq!(levels(&n.observe(&[u(82.0, next)], t, r + 3)), ["Amber"]);
    }

    #[test]
    fn stale_readings_are_ignored() {
        let mut stale = u(99.0, 10_000_000);
        stale.stale = true;
        assert!(
            AiNotifier::new()
                .observe(&[stale], AlertThresholds::default(), 0)
                .is_empty()
        );
    }
}
