//! Claude abonelik planları ve 5 saatlik tahmini token bütçesi (Aşama 2).
//!
//! Anthropic, aboneliklerin 5 saatlik sınırını token olarak yayımlamıyor; yardım
//! merkezi yalnızca mesaj sayısı veriyor (Max 5x için "en az 225", Max 20x için
//! "en az 900" mesaj) ve sınırların değişebileceğini söylüyor. Bu yüzden hazır
//! plan bütçeleri **tahmindir**: topluluk aracı Claude-Code-Usage-Monitor'ün
//! kullandığı değerler alındı (Pro 19 000, Max 5x 88 000, Max 20x 220 000 token /
//! 5 saat). O araç önbellek tokenlarını saymadığı için hazır planlarda yalnızca
//! girdi + çıktı tokenları sayılır. Kullanıcının kendi girdiği "Özel" bütçe eski
//! davranışı korur: girdi + çıktı + önbellek yazımı (ARCHITECTURE.md §22, §27).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::TokenCounts;

/// Ayarlar > AI'daki plan seçimi (şema v9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ClaudePlan {
    #[default]
    Pro,
    Max5x,
    Max20x,
    /// Kullanıcının girdiği `sessionTokenBudget`.
    Custom,
}

/// Bütçeye hangi tokenların sayıldığı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum BudgetBasis {
    /// Girdi + çıktı (hazır planlar).
    InputOutput,
    /// Girdi + çıktı + önbellek yazımı (özel bütçe).
    Billable,
}

/// 5 saatlik pencere için kullanılacak bütçe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Budget {
    #[ts(type = "number")]
    pub tokens: u64,
    pub basis: BudgetBasis,
}

impl Budget {
    /// Bu bütçeye sayılan token miktarı.
    #[must_use]
    pub fn counted(&self, t: &TokenCounts) -> u64 {
        match self.basis {
            BudgetBasis::InputOutput => t.input.saturating_add(t.output),
            BudgetBasis::Billable => t.billable(),
        }
    }

    /// Kullanılan yüzde (0–100, üstü 100'e kırpılır).
    #[must_use]
    pub fn pct(&self, t: &TokenCounts) -> f32 {
        if self.tokens == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let pct = (self.counted(t) as f64 / self.tokens as f64 * 100.0).min(100.0);
        #[allow(clippy::cast_possible_truncation)]
        {
            pct as f32
        }
    }
}

/// Hazır planların tahmini 5 saatlik bütçesi (kaynak: modül belgesi).
pub const PRO_BUDGET_TOKENS: u64 = 19_000;
pub const MAX5X_BUDGET_TOKENS: u64 = 88_000;
pub const MAX20X_BUDGET_TOKENS: u64 = 220_000;

impl ClaudePlan {
    pub const ALL: [ClaudePlan; 4] = [
        ClaudePlan::Pro,
        ClaudePlan::Max5x,
        ClaudePlan::Max20x,
        ClaudePlan::Custom,
    ];

    /// Hazır planın tahmini bütçesi; `Custom` için `None`.
    #[must_use]
    pub const fn preset_tokens(self) -> Option<u64> {
        match self {
            ClaudePlan::Pro => Some(PRO_BUDGET_TOKENS),
            ClaudePlan::Max5x => Some(MAX5X_BUDGET_TOKENS),
            ClaudePlan::Max20x => Some(MAX20X_BUDGET_TOKENS),
            ClaudePlan::Custom => None,
        }
    }
}

/// Seçili plana göre bütçe. Özel plan, girilmiş ve sıfırdan büyük bir değer ister.
#[must_use]
pub fn plan_budget(plan: ClaudePlan, custom_tokens: Option<u64>) -> Option<Budget> {
    match plan.preset_tokens() {
        Some(tokens) => Some(Budget {
            tokens,
            basis: BudgetBasis::InputOutput,
        }),
        None => custom_tokens.filter(|t| *t > 0).map(|tokens| Budget {
            tokens,
            basis: BudgetBasis::Billable,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(input: u64, output: u64, cc: u64, cr: u64) -> TokenCounts {
        TokenCounts {
            input,
            output,
            cache_creation: cc,
            cache_read: cr,
        }
    }

    #[test]
    fn presets_have_budgets_and_custom_needs_a_value() {
        assert_eq!(
            plan_budget(ClaudePlan::Pro, None).map(|b| b.tokens),
            Some(19_000)
        );
        assert_eq!(
            plan_budget(ClaudePlan::Max5x, Some(5)).map(|b| b.tokens),
            Some(88_000),
            "hazır plan özel değeri yok sayar"
        );
        assert_eq!(
            plan_budget(ClaudePlan::Max20x, None).map(|b| b.tokens),
            Some(220_000)
        );
        assert_eq!(plan_budget(ClaudePlan::Custom, None), None);
        assert_eq!(plan_budget(ClaudePlan::Custom, Some(0)), None);
        let b = plan_budget(ClaudePlan::Custom, Some(1_000)).unwrap();
        assert_eq!(b.basis, BudgetBasis::Billable);
    }

    #[test]
    fn basis_decides_which_tokens_count() {
        let t = tokens(1_000, 500, 4_000, 90_000);
        let preset = plan_budget(ClaudePlan::Pro, None).unwrap();
        assert_eq!(preset.counted(&t), 1_500, "önbellek sayılmaz");
        let custom = plan_budget(ClaudePlan::Custom, Some(10_000)).unwrap();
        assert_eq!(custom.counted(&t), 5_500, "önbellek yazımı sayılır");
        assert!((custom.pct(&t) - 55.0).abs() < 0.01);
    }

    #[test]
    fn pct_is_capped() {
        let b = Budget {
            tokens: 100,
            basis: BudgetBasis::InputOutput,
        };
        assert!((b.pct(&tokens(500, 0, 0, 0)) - 100.0).abs() < f32::EPSILON);
        let zero = Budget { tokens: 0, ..b };
        assert!(zero.pct(&tokens(1, 1, 0, 0)).abs() < f32::EPSILON);
    }
}
