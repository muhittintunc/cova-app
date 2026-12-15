//! Arayüzsüz ölçüm: mock platform + platform döngüsü + ada modeli N saniye çalışır,
//! ardından bu sürecin bellek (RSS) ve CPU kullanımını yazdırır. Yalnızca Linux'ta
//! `/proc` okuyarak ölçer; Windows ölçümü `scripts/measure-windows.ps1` ile yapılır.
//!
//! Kullanım: `cargo run --release -p cova-platform --example headless_bench -- 30 busy`

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use cova_core::model::MockScenario;
use cova_core::settings::Settings;
use cova_platform::runtime::{self, EventSink, RuntimeConfig, UiEvent};
use cova_platform::{PlatformMode, PlatformServices};

#[derive(Default)]
struct Counter {
    events: AtomicU64,
    bytes: AtomicU64,
}

impl EventSink for Counter {
    fn emit(&self, event: &UiEvent) {
        self.events.fetch_add(1, Ordering::Relaxed);
        // Tauri'deki gibi her olay JSON'a çevrilir; maliyet ölçüme dahil olsun.
        if let Ok(v) = event.payload() {
            self.bytes
                .fetch_add(v.to_string().len() as u64, Ordering::Relaxed);
        }
    }
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn rss_kb() -> u64 {
    read("/proc/self/status")
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

/// Kullanıcı + çekirdek CPU süresi (saat tıkı; Linux'ta 100 Hz).
fn cpu_ticks() -> u64 {
    let stat = read("/proc/self/stat");
    // Süreç adı parantez içinde boşluk içerebilir; kapanıştan sonrasını böl.
    let rest = stat.rsplit_once(')').map(|(_, r)| r).unwrap_or("");
    let f: Vec<&str> = rest.split_whitespace().collect();
    let get = |i: usize| f.get(i).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    // Kapanıştan sonra 0. alan durum (3. alan); utime 14., stime 15. alanlardır.
    get(11) + get(12)
}

fn parse_scenario(s: &str) -> MockScenario {
    match s {
        "calm" => MockScenario::Calm,
        "meeting" => MockScenario::Meeting,
        "limit_warning" => MockScenario::LimitWarning,
        "screenshot_demo" => MockScenario::ScreenshotDemo,
        _ => MockScenario::Busy,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let secs: u64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(30);
    let scenario = parse_scenario(&args.next().unwrap_or_default());

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;

    let rss_before = rss_kb();
    let counter = Arc::new(Counter::default());
    let (cpu_ticks_used, wall, rss_after) = rt.block_on(async {
        let services = PlatformServices::build(PlatformMode::Mock, scenario, 7);
        let (handle, fut) = runtime::start(
            &services,
            RuntimeConfig::from_settings(&Settings::default()),
            counter.clone(),
        );
        let ticker = tokio::spawn(Arc::clone(&services.mock).run());
        let looper = tokio::spawn(fut);
        // Isınma: ilk ayırmalar ölçüme girmesin.
        tokio::time::sleep(Duration::from_secs(2)).await;
        let t0 = cpu_ticks();
        let w0 = Instant::now();
        tokio::time::sleep(Duration::from_secs(secs)).await;
        let used = cpu_ticks().saturating_sub(t0);
        let wall = w0.elapsed();
        let _ = handle.snapshot();
        ticker.abort();
        looper.abort();
        (used, wall, rss_kb())
    });

    let cpu_pct = used_pct(cpu_ticks_used, wall);
    println!("senaryo           : {scenario:?}");
    println!("süre              : {:.1} sn", wall.as_secs_f64());
    println!(
        "olay sayısı       : {}",
        counter.events.load(Ordering::Relaxed)
    );
    println!(
        "JSON yükü         : {:.1} KB",
        counter.bytes.load(Ordering::Relaxed) as f64 / 1024.0
    );
    println!("RSS (başlangıç)   : {:.1} MB", rss_before as f64 / 1024.0);
    println!("RSS (bitiş)       : {:.1} MB", rss_after as f64 / 1024.0);
    println!("CPU (ortalama)    : {cpu_pct:.2} % (tek çekirdeğe göre)");
    Ok(())
}

fn used_pct(ticks: u64, wall: Duration) -> f64 {
    let secs = wall.as_secs_f64();
    if secs <= 0.0 {
        return 0.0;
    }
    (ticks as f64 / 100.0) / secs * 100.0
}
