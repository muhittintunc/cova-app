//! Tek kullanımlık eşleştirme kodu ve oturum belirteci (ARCHITECTURE.md §9.2).
//!
//! - Kod: 8 karakter, karışmaya açık 0/O/1/I harfleri yok, 5 dakika geçerli,
//!   en fazla 5 hatalı deneme, başarıdan sonra geçersiz.
//! - Belirteç: 32 rastgele bayt (64 onaltılık karakter). Cova yalnızca SHA-256
//!   özetini saklar; belirtecin kendisi uzantıya bir kez gönderilir.
//!
//! Rastgelelik dışarıdan verilir; böylece mantık deterministik test edilir.

use sha2::{Digest, Sha256};

use super::to_hex;
use crate::model::EpochMs;

pub const CODE_LEN: usize = 8;
pub const CODE_TTL_MS: u64 = 5 * 60 * 1000;
pub const MAX_ATTEMPTS: u8 = 5;
/// 32 karakter: her bayt `% 32` ile eşit olasılıkla seçilir.
pub const CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Rastgele baytlardan kod üretir.
#[must_use]
pub fn code_from_random(bytes: &[u8; CODE_LEN]) -> String {
    bytes
        .iter()
        .map(|b| char::from(CODE_ALPHABET[usize::from(b % 32)]))
        .collect()
}

/// Kullanıcı girdisini karşılaştırılabilir biçime getirir (büyük harf, boşluk/tire yok).
#[must_use]
pub fn normalize_code(input: &str) -> String {
    input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .flat_map(char::to_uppercase)
        .collect()
}

/// Zamanlamaya dayalı tahmini önlemek için sabit süreli karşılaştırma.
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairAttempt {
    Accepted,
    Wrong {
        attempts_left: u8,
    },
    Expired,
    /// Deneme hakkı bitti; kod artık geçersiz.
    Locked,
}

/// Bekleyen eşleştirme.
#[derive(Debug, Clone)]
pub struct PendingPairing {
    code: String,
    pub expires_at_ms: EpochMs,
    pub attempts_left: u8,
}

impl PendingPairing {
    #[must_use]
    pub fn new(code: String, now_ms: EpochMs) -> Self {
        Self {
            code,
            expires_at_ms: now_ms + CODE_TTL_MS,
            attempts_left: MAX_ATTEMPTS,
        }
    }

    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    #[must_use]
    pub fn is_usable(&self, now_ms: EpochMs) -> bool {
        now_ms < self.expires_at_ms && self.attempts_left > 0
    }

    /// Bir denemeyi değerlendirir. `Accepted`, `Expired` veya `Locked` sonrasında
    /// çağıran bu kaydı silmelidir (tek kullanım).
    pub fn check(&mut self, input: &str, now_ms: EpochMs) -> PairAttempt {
        if now_ms >= self.expires_at_ms {
            return PairAttempt::Expired;
        }
        if self.attempts_left == 0 {
            return PairAttempt::Locked;
        }
        if ct_eq(normalize_code(input).as_bytes(), self.code.as_bytes()) {
            return PairAttempt::Accepted;
        }
        self.attempts_left -= 1;
        if self.attempts_left == 0 {
            PairAttempt::Locked
        } else {
            PairAttempt::Wrong {
                attempts_left: self.attempts_left,
            }
        }
    }
}

/// 32 rastgele bayttan belirteç.
#[must_use]
pub fn token_from_random(bytes: &[u8; 32]) -> String {
    to_hex(bytes)
}

/// Belirtecin SHA-256 özeti (onaltılık).
#[must_use]
pub fn hash_token(token: &str) -> String {
    to_hex(&Sha256::digest(token.as_bytes()))
}

/// Verilen belirteç kayıtlı özetle eşleşiyor mu.
#[must_use]
pub fn verify_token(token: &str, stored_hash_hex: &str) -> bool {
    let t = token.trim();
    if t.len() != 64 || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    ct_eq(hash_token(t).as_bytes(), stored_hash_hex.trim().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_uses_unambiguous_alphabet() {
        let all: Vec<u8> = (0..=255).collect();
        for chunk in all.chunks(8) {
            let mut b = [0u8; 8];
            b.copy_from_slice(chunk);
            let code = code_from_random(&b);
            assert_eq!(code.len(), 8);
            assert!(!code.contains(['0', 'O', '1', 'I']), "{code}");
        }
    }

    #[test]
    fn accepts_normalized_input_once() {
        let mut p = PendingPairing::new("ABCD2345".into(), 0);
        assert_eq!(p.check(" abcd-2345 ", 10), PairAttempt::Accepted);
    }

    #[test]
    fn five_wrong_attempts_lock() {
        let mut p = PendingPairing::new("ABCD2345".into(), 0);
        for left in (1..5).rev() {
            assert_eq!(
                p.check("WRONG", 1),
                PairAttempt::Wrong {
                    attempts_left: left
                }
            );
        }
        assert_eq!(p.check("WRONG", 1), PairAttempt::Locked);
        assert_eq!(p.check("ABCD2345", 1), PairAttempt::Locked);
        assert!(!p.is_usable(1));
    }

    #[test]
    fn expires_after_five_minutes() {
        let mut p = PendingPairing::new("ABCD2345".into(), 1_000);
        assert!(p.is_usable(1_000 + CODE_TTL_MS - 1));
        assert_eq!(
            p.check("ABCD2345", 1_000 + CODE_TTL_MS),
            PairAttempt::Expired
        );
    }

    #[test]
    fn token_hash_round_trip() {
        let token = token_from_random(&[7u8; 32]);
        assert_eq!(token.len(), 64);
        let h = hash_token(&token);
        assert_eq!(h.len(), 64);
        assert_ne!(h, token);
        assert!(verify_token(&token, &h));
        assert!(!verify_token(&token_from_random(&[8u8; 32]), &h));
        assert!(!verify_token("short", &h));
        assert_eq!(
            hash_token("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
