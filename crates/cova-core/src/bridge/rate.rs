//! Kayan pencere hız sınırı (bağlantı başına saniyede 10 mesaj, §9.4).

use std::collections::VecDeque;

use crate::model::EpochMs;

#[derive(Debug, Clone)]
pub struct RateLimiter {
    max: u32,
    window_ms: u64,
    hits: VecDeque<EpochMs>,
}

impl RateLimiter {
    #[must_use]
    pub fn new(max: u32, window_ms: u64) -> Self {
        Self {
            max,
            window_ms,
            hits: VecDeque::new(),
        }
    }

    /// Mesaja izin verilirse `true` ve sayılır; aşılırsa `false` (sayılmaz).
    pub fn allow(&mut self, now_ms: EpochMs) -> bool {
        while self
            .hits
            .front()
            .is_some_and(|t| now_ms.saturating_sub(*t) >= self.window_ms)
        {
            self.hits.pop_front();
        }
        if self.hits.len() >= self.max as usize {
            return false;
        }
        self.hits.push_back(now_ms);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_per_second() {
        let mut r = RateLimiter::new(10, 1000);
        for i in 0..10 {
            assert!(r.allow(i));
        }
        assert!(!r.allow(500));
        assert!(!r.allow(999));
        assert!(r.allow(1000), "ilk mesaj pencereden çıktı");
        assert!(!r.allow(1000), "pencere yine dolu");
    }
}
