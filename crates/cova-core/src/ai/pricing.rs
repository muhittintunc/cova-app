//! Model başına **tahmini** maliyet (Aşama 2).
//!
//! Claude Code aboneliği token başına ücretlendirmez; buradaki tutarlar "bu
//! kullanım API'den alınsaydı liste fiyatıyla kaç dolar ederdi" sorusunun
//! cevabıdır (ccusage gibi araçlarla aynı yaklaşım). Fiyatlar Anthropic'in
//! Aralık 2026 API liste fiyatlarıdır; önbellek yazımı girdi fiyatının 1,25 katı,
//! önbellek okuması 0,1 katı sayılır. Tanınmayan modeller için maliyet yoktur.

use crate::model::TokenCounts;

/// Milyon token başına mikro dolar (1 USD = 1 000 000).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Price {
    pub input: u64,
    pub output: u64,
}

const fn usd(dollars_x100: u64) -> u64 {
    dollars_x100 * 10_000
}

/// Sıra önemlidir: daha özel adlar önce denenir.
const TABLE: &[(&str, Price)] = &[
    (
        "fable-5-2",
        Price {
            input: usd(800),
            output: usd(4_000),
        },
    ),
    (
        "mythos-5-2",
        Price {
            input: usd(800),
            output: usd(4_000),
        },
    ),
    (
        "fable-5",
        Price {
            input: usd(1_000),
            output: usd(5_000),
        },
    ),
    (
        "mythos-5",
        Price {
            input: usd(1_000),
            output: usd(5_000),
        },
    ),
    (
        "opus-5-5",
        Price {
            input: usd(400),
            output: usd(2_000),
        },
    ),
    (
        "opus-5",
        Price {
            input: usd(500),
            output: usd(2_500),
        },
    ),
    (
        "opus-4-8",
        Price {
            input: usd(500),
            output: usd(2_500),
        },
    ),
    (
        "opus-4-7",
        Price {
            input: usd(500),
            output: usd(2_500),
        },
    ),
    (
        "opus-4-6",
        Price {
            input: usd(500),
            output: usd(2_500),
        },
    ),
    (
        "opus-4-5",
        Price {
            input: usd(500),
            output: usd(2_500),
        },
    ),
    (
        "opus-4",
        Price {
            input: usd(1_500),
            output: usd(7_500),
        },
    ),
    (
        "3-opus",
        Price {
            input: usd(1_500),
            output: usd(7_500),
        },
    ),
    (
        "sonnet-5",
        Price {
            input: usd(200),
            output: usd(1_000),
        },
    ),
    (
        "sonnet",
        Price {
            input: usd(300),
            output: usd(1_500),
        },
    ),
    (
        "haiku-5-5",
        Price {
            input: usd(10),
            output: usd(50),
        },
    ),
    (
        "haiku-4-5",
        Price {
            input: usd(100),
            output: usd(500),
        },
    ),
    (
        "3-5-haiku",
        Price {
            input: usd(80),
            output: usd(400),
        },
    ),
    (
        "3-haiku",
        Price {
            input: usd(25),
            output: usd(125),
        },
    ),
];

/// Model adından fiyat (ör. `claude-opus-5-5`, `claude-sonnet-4-5-20250929`).
#[must_use]
pub fn price_for(model: &str) -> Option<Price> {
    let m = model.to_ascii_lowercase();
    TABLE
        .iter()
        .find(|(needle, _)| m.contains(needle))
        .map(|(_, p)| *p)
}

/// Tahmini maliyet, mikro dolar. Model tanınmıyorsa `None`.
#[must_use]
pub fn cost_micros(model: &str, t: &TokenCounts) -> Option<u64> {
    let p = price_for(model)?;
    let input = u128::from(p.input);
    let output = u128::from(p.output);
    // Milyon token başına fiyat × token / 1 000 000. Önbellek katsayıları kesirli
    // olduğu için önce 100 ile çarpılır.
    let hundredths = u128::from(t.input) * input * 100
        + u128::from(t.output) * output * 100
        + u128::from(t.cache_creation) * input * 125
        + u128::from(t.cache_read) * input * 10;
    let micros = hundredths / 100 / 1_000_000;
    Some(u64::try_from(micros).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(input: u64, output: u64, cc: u64, cr: u64) -> TokenCounts {
        TokenCounts {
            input,
            output,
            cache_creation: cc,
            cache_read: cr,
        }
    }

    #[test]
    fn known_models_are_priced() {
        assert_eq!(price_for("claude-opus-5-5").unwrap().input, 4_000_000);
        assert_eq!(price_for("claude-opus-5").unwrap().output, 25_000_000);
        assert_eq!(
            price_for("claude-opus-4-20250514").unwrap().input,
            15_000_000
        );
        assert_eq!(
            price_for("claude-opus-4-5-20251101").unwrap().input,
            5_000_000
        );
        assert_eq!(
            price_for("claude-sonnet-4-5-20250929").unwrap().input,
            3_000_000
        );
        assert_eq!(price_for("claude-sonnet-5-5").unwrap().input, 2_000_000);
        assert_eq!(
            price_for("claude-haiku-4-5-20251001").unwrap().input,
            1_000_000
        );
        assert_eq!(price_for("claude-haiku-5-5").unwrap().input, 100_000);
        assert_eq!(price_for("claude-fable-5-2").unwrap().input, 8_000_000);
        assert_eq!(price_for("claude-fable-5-1").unwrap().input, 10_000_000);
        assert_eq!(price_for("claude-demo-model"), None);
    }

    #[test]
    fn cost_counts_cache_with_multipliers() {
        // 1M girdi ($4) + 1M çıktı ($20) + 1M yazım ($5) + 1M okuma ($0,40).
        let c = cost_micros(
            "claude-opus-5-5",
            &t(1_000_000, 1_000_000, 1_000_000, 1_000_000),
        );
        assert_eq!(c, Some(29_400_000));
        assert_eq!(cost_micros("x", &t(1, 1, 0, 0)), None);
        assert_eq!(cost_micros("claude-opus-5-5", &t(0, 0, 0, 0)), Some(0));
    }
}
