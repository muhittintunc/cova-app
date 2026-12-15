//! `sysinfo` ile gerçek telemetri. Çapraz platformdur; Linux ve Windows'ta aynı kod.

use std::time::Instant;

use parking_lot::Mutex;
use sysinfo::{Networks, System};

use cova_core::model::TelemetrySample;

use crate::error::PlatformError;
use crate::traits::SystemTelemetry;

#[derive(Debug)]
struct Inner {
    system: System,
    networks: Networks,
    last: Instant,
}

/// Gerçek sistem telemetrisi. İlk örnekte CPU yüzdesi 0 olabilir (sysinfo iki ölçüm ister).
#[derive(Debug)]
pub struct SysinfoTelemetry {
    inner: Mutex<Inner>,
}

impl SysinfoTelemetry {
    pub fn new() -> Result<Self, PlatformError> {
        let mut system = System::new().map_err(|e| PlatformError::Os(e.to_string()))?;
        system.refresh_cpu_usage();
        system.refresh_memory();
        let networks =
            Networks::new_with_refreshed_list().map_err(|e| PlatformError::Os(e.to_string()))?;
        Ok(Self {
            inner: Mutex::new(Inner {
                system,
                networks,
                last: Instant::now(),
            }),
        })
    }
}

const MB: u64 = 1024 * 1024;

impl SystemTelemetry for SysinfoTelemetry {
    fn sample(&self) -> TelemetrySample {
        let mut g = self.inner.lock();
        g.system.refresh_cpu_usage();
        g.system.refresh_memory();
        g.networks.refresh(true);
        let elapsed = g.last.elapsed().as_secs_f64().max(0.001);
        g.last = Instant::now();
        let (rx, tx) = g.networks.iter().fold((0u64, 0u64), |(rx, tx), (_, d)| {
            (
                rx.saturating_add(d.received()),
                tx.saturating_add(d.transmitted()),
            )
        });
        let per_sec = |bytes: u64| -> u64 {
            let v = bytes as f64 / elapsed;
            if v.is_finite() && v >= 0.0 {
                v as u64
            } else {
                0
            }
        };
        TelemetrySample {
            cpu_pct: g.system.global_cpu_usage().clamp(0.0, 100.0),
            ram_used_mb: g.system.used_memory() / MB,
            ram_total_mb: g.system.total_memory() / MB,
            net_rx_bps: per_sec(rx),
            net_tx_bps: per_sec(tx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_is_in_range() {
        let t = SysinfoTelemetry::new().unwrap();
        let s = t.sample();
        assert!((0.0..=100.0).contains(&s.cpu_pct));
        assert!(s.ram_total_mb > 0);
        assert!(s.ram_used_mb <= s.ram_total_mb);
    }
}
