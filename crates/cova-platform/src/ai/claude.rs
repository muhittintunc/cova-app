//! Claude `AiProvider`: yerel CLI günlükleri, masaüstü uygulaması, Admin API ve
//! tarayıcı köprüsü okumalarını tek bir `AiUpdate` akışında toplar.
//!
//! Zamanlama: CLI günlükleri 15 sn'de, süreç listesi 10 sn'de, Admin API 5 dk'da
//! bir okunur. Yenile düğmesi ve ayar değişikliği hepsini hemen yeniden okutur.
//! Köprü okumaları geldiği anda yayınlanır.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use tokio::sync::{Notify, broadcast};

use cova_core::ai::CLAUDE_PROVIDER;
use cova_core::ai::admin::SECRET_NAME;
use cova_core::ai::blocks::session_usage;
use cova_core::ai::claude_dir::{ClaudeDirInfo, resolve};
use cova_core::model::{AiSourceStatus, AiUsage, DataSource, EpochMs};

use super::admin_api::AdminClient;
use super::cli_watcher::{CliSnapshot, CliWatcher};
use crate::mock::now_ms;
use crate::traits::{
    AiProvider, AiProviderConfig, AiUpdate, ExternalReading, ProcessScanner, SecretStore,
};
use cova_core::ai::history::UsageHistoryView;

/// Claude Desktop ve yerel Claude Code süreç adları.
pub const CLAUDE_PROCESSES: &[&str] = &["claude.exe"];
/// Son yazımdan bu kadar süre içinde CLI oturumu "aktif" sayılır.
pub const ACTIVE_WRITE_MS: u64 = 2 * 60 * 1000;
const CLI_EVERY: Duration = Duration::from_secs(15);
const PROCESS_EVERY: Duration = Duration::from_secs(10);
const ADMIN_EVERY: Duration = Duration::from_secs(5 * 60);
const CHANNEL: usize = 16;

/// Klasör algılamada kullanılan ortam (testlerde elle verilir).
#[derive(Debug, Clone, Default)]
pub struct ClaudeEnv {
    /// `%USERPROFILE%` (Windows) ya da `$HOME`.
    pub home: Option<PathBuf>,
    /// `CLAUDE_CONFIG_DIR`.
    pub config_dir: Option<String>,
}

impl ClaudeEnv {
    #[must_use]
    pub fn from_process() -> Self {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from);
        Self {
            home,
            config_dir: std::env::var("CLAUDE_CONFIG_DIR")
                .ok()
                .filter(|s| !s.trim().is_empty()),
        }
    }
}

fn has_projects(dir: &Path) -> bool {
    dir.join("projects").is_dir()
}

fn status(source: DataSource, enabled: bool) -> AiSourceStatus {
    AiSourceStatus {
        source,
        enabled,
        last_ok_ms: None,
        error: None,
    }
}

#[derive(Debug)]
struct State {
    config: AiProviderConfig,
    watcher: Option<CliWatcher>,
    dir_info: Option<ClaudeDirInfo>,
    cli: Option<CliSnapshot>,
    cli_status: AiSourceStatus,
    desktop_running: bool,
    admin: Vec<AiUsage>,
    admin_status: AiSourceStatus,
    bridge: Vec<AiUsage>,
    bridge_plan: Option<String>,
    bridge_status: AiSourceStatus,
    tab_open: bool,
    tab_focused: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            config: AiProviderConfig::default(),
            watcher: None,
            dir_info: None,
            cli: None,
            cli_status: status(DataSource::LocalCli, true),
            desktop_running: false,
            admin: Vec::new(),
            admin_status: status(DataSource::AdminApi, false),
            bridge: Vec::new(),
            bridge_plan: None,
            bridge_status: status(DataSource::BrowserBridge, false),
            tab_open: false,
            tab_focused: false,
        }
    }
}

impl State {
    fn update(&self, now: EpochMs) -> AiUpdate {
        let mut readings = Vec::new();
        let session = self.cli.as_ref().and_then(|c| c.session.clone());
        if let Some(s) = &session {
            readings.push(session_usage(s, now));
        }
        readings.extend(self.admin.iter().cloned());
        readings.extend(self.bridge.iter().cloned());
        let recent_write = self
            .cli
            .as_ref()
            .and_then(|c| c.last_write_ms)
            .is_some_and(|w| now.saturating_sub(w) <= ACTIVE_WRITE_MS);
        AiUpdate {
            readings,
            active: self.desktop_running || recent_write || (self.tab_open && self.tab_focused),
            cli: session,
            plan: self.bridge_plan.clone(),
            sources: vec![
                self.bridge_status.clone(),
                self.admin_status.clone(),
                self.cli_status.clone(),
            ],
            cli_status: self.cli.as_ref().and_then(|c| c.status.clone()),
        }
    }
}

struct Inner {
    tx: broadcast::Sender<AiUpdate>,
    state: Mutex<State>,
    wake: Notify,
    processes: Arc<dyn ProcessScanner>,
    secrets: Arc<dyn SecretStore>,
    env: ClaudeEnv,
    admin: Option<AdminClient>,
}

/// Claude sağlayıcısı. `run()` çağıranın başlattığı arka plan görevidir.
#[derive(Clone)]
pub struct ClaudeProvider {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for ClaudeProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClaudeProvider").finish_non_exhaustive()
    }
}

impl ClaudeProvider {
    #[must_use]
    pub fn new(
        processes: Arc<dyn ProcessScanner>,
        secrets: Arc<dyn SecretStore>,
        env: ClaudeEnv,
    ) -> Self {
        let admin = AdminClient::new()
            .map_err(|e| tracing::warn!("Admin API istemcisi kurulamadı: {e}"))
            .ok();
        Self::with_admin(processes, secrets, env, admin)
    }

    /// Admin istemcisi verilerek (testlerde yerel sunucu).
    #[must_use]
    pub fn with_admin(
        processes: Arc<dyn ProcessScanner>,
        secrets: Arc<dyn SecretStore>,
        env: ClaudeEnv,
        admin: Option<AdminClient>,
    ) -> Self {
        let (tx, _) = broadcast::channel(CHANNEL);
        Self {
            inner: Arc::new(Inner {
                tx,
                state: Mutex::new(State::default()),
                wake: Notify::new(),
                processes,
                secrets,
                env,
                admin,
            }),
        }
    }

    fn publish(&self) {
        let _ = self.inner.tx.send(self.latest());
    }

    fn resolve_dir(&self, custom: Option<&str>) -> (Option<PathBuf>, ClaudeDirInfo) {
        let env = &self.inner.env;
        let (r, info) = resolve(
            custom,
            env.config_dir.as_deref(),
            env.home.as_deref(),
            has_projects,
        );
        (r.map(|r| r.dir), info)
    }

    /// CLI günlüklerini tarar (bloklayan iş).
    fn scan_cli(&self) {
        let now = now_ms();
        let (custom, mut watcher) = {
            let mut st = self.inner.state.lock();
            (st.config.claude_dir_override.clone(), st.watcher.take())
        };
        let (dir, info) = self.resolve_dir(custom.as_deref());
        let snapshot = dir.map(|dir| {
            let w = match watcher.take() {
                Some(w) if w.root() == dir => watcher.insert(w),
                _ => watcher.insert(CliWatcher::new(dir)),
            };
            w.poll(now)
        });
        let mut st = self.inner.state.lock();
        st.watcher = watcher;
        st.cli_status.enabled = snapshot.is_some();
        st.cli_status.error = if snapshot.is_none() {
            info.note.clone()
        } else {
            None
        };
        if snapshot.is_some() {
            st.cli_status.last_ok_ms = Some(now);
        }
        st.cli = snapshot;
        st.dir_info = Some(info);
    }

    fn scan_processes(&self) {
        let running = self.inner.processes.any_running(CLAUDE_PROCESSES);
        self.inner.state.lock().desktop_running = running;
    }

    async fn fetch_admin(&self) {
        let enabled = self.inner.state.lock().config.admin_api_enabled;
        if !enabled {
            let mut st = self.inner.state.lock();
            st.admin.clear();
            st.admin_status = status(DataSource::AdminApi, false);
            return;
        }
        let key = match self.inner.secrets.get(SECRET_NAME) {
            Ok(Some(k)) => k,
            Ok(None) => {
                let mut st = self.inner.state.lock();
                st.admin.clear();
                st.admin_status.enabled = true;
                st.admin_status.error = Some("Admin anahtarı kayıtlı değil.".to_owned());
                return;
            }
            Err(e) => {
                let mut st = self.inner.state.lock();
                st.admin_status.enabled = true;
                st.admin_status.error = Some(e.to_string());
                return;
            }
        };
        let Some(client) = &self.inner.admin else {
            let mut st = self.inner.state.lock();
            st.admin_status.enabled = true;
            st.admin_status.error = Some("HTTP istemcisi kurulamadı.".to_owned());
            return;
        };
        let now = now_ms();
        let result = client.fetch(&key, now).await;
        drop(key);
        let mut st = self.inner.state.lock();
        st.admin_status.enabled = true;
        match result {
            Ok(usages) => {
                st.admin = usages;
                st.admin_status.last_ok_ms = Some(now);
                st.admin_status.error = None;
            }
            // Eski okumalar silinmez: 15 dakika sonra birleştirici bayat işaretler.
            Err(e) => st.admin_status.error = Some(e.to_string()),
        }
    }

    async fn scan_local(&self) {
        let me = self.clone();
        if let Err(e) = tokio::task::spawn_blocking(move || {
            me.scan_cli();
            me.scan_processes();
        })
        .await
        {
            tracing::warn!("Claude günlük taraması durdu: {e}");
        }
    }

    /// Arka plan döngüsü. Çağıran bir kez `tokio::spawn` ile başlatır.
    pub async fn run(self) {
        let mut cli = tokio::time::interval(CLI_EVERY);
        let mut procs = tokio::time::interval(PROCESS_EVERY);
        let mut admin = tokio::time::interval(ADMIN_EVERY);
        for t in [&mut cli, &mut procs, &mut admin] {
            t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        }
        loop {
            tokio::select! {
                _ = cli.tick() => {
                    let me = self.clone();
                    let _ = tokio::task::spawn_blocking(move || me.scan_cli()).await;
                }
                _ = procs.tick() => {
                    let me = self.clone();
                    let _ = tokio::task::spawn_blocking(move || me.scan_processes()).await;
                }
                _ = admin.tick() => self.fetch_admin().await,
                () = self.inner.wake.notified() => {
                    self.scan_local().await;
                    self.fetch_admin().await;
                }
            }
            self.publish();
        }
    }
}

impl AiProvider for ClaudeProvider {
    fn id(&self) -> &'static str {
        CLAUDE_PROVIDER
    }

    fn subscribe(&self) -> broadcast::Receiver<AiUpdate> {
        self.inner.tx.subscribe()
    }

    fn latest(&self) -> AiUpdate {
        self.inner.state.lock().update(now_ms())
    }

    fn usage_history(&self) -> Option<UsageHistoryView> {
        let st = self.inner.state.lock();
        st.watcher.as_ref().map(|w| w.history_view(now_ms()))
    }

    fn refresh(&self) {
        self.inner.wake.notify_one();
    }

    fn configure(&self, config: &AiProviderConfig) {
        {
            let mut st = self.inner.state.lock();
            if st.config == *config {
                return;
            }
            if st.config.claude_dir_override != config.claude_dir_override {
                // Yeni klasör baştan okunur.
                st.watcher = None;
                st.cli = None;
            }
            st.config = config.clone();
            st.admin_status.enabled = config.admin_api_enabled;
        }
        self.inner.wake.notify_one();
    }

    fn ingest(&self, reading: ExternalReading) {
        {
            let mut st = self.inner.state.lock();
            match reading {
                ExternalReading::Usages { usages, plan } => {
                    st.bridge = usages;
                    if plan.is_some() {
                        st.bridge_plan = plan;
                    }
                    st.bridge_status.enabled = true;
                    st.bridge_status.last_ok_ms = Some(now_ms());
                    st.bridge_status.error = None;
                }
                ExternalReading::TabState { open, focused } => {
                    st.bridge_status.enabled = true;
                    st.tab_open = open;
                    st.tab_focused = focused;
                }
                ExternalReading::Disconnected => {
                    st.bridge.clear();
                    st.bridge_plan = None;
                    st.tab_open = false;
                    st.tab_focused = false;
                    st.bridge_status = status(DataSource::BrowserBridge, false);
                }
            }
        }
        self.publish();
    }

    fn claude_dir(&self) -> Option<ClaudeDirInfo> {
        let custom = self.inner.state.lock().config.claude_dir_override.clone();
        Some(self.resolve_dir(custom.as_deref()).1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockPlatform;
    use cova_core::model::{Confidence, MockScenario, UsageWindowKind};
    use std::io::Write;

    #[derive(Debug, Default)]
    struct Procs(bool);
    impl ProcessScanner for Procs {
        fn any_running(&self, _: &[&str]) -> bool {
            self.0
        }
    }

    fn provider(home: &Path, desktop: bool) -> ClaudeProvider {
        ClaudeProvider::with_admin(
            Arc::new(Procs(desktop)),
            Arc::new(MockPlatform::new(MockScenario::Meeting, 1)),
            ClaudeEnv {
                home: Some(home.to_path_buf()),
                config_dir: None,
            },
            None,
        )
    }

    fn write_session(dir: &Path, ts: u64) {
        let p = dir.join("projects").join("-demo");
        std::fs::create_dir_all(&p).unwrap();
        let iso = cova_core::ai::time::format_rfc3339(ts);
        let mut f = std::fs::File::create(p.join("s.jsonl")).unwrap();
        writeln!(
            f,
            r#"{{"type":"assistant","timestamp":"{iso}","requestId":"r1","message":{{"id":"m1","model":"claude-demo-model","usage":{{"input_tokens":12,"output_tokens":34}}}}}}"#
        )
        .unwrap();
    }

    #[test]
    fn default_dir_session_makes_badge_active() {
        let home = tempfile::tempdir().unwrap();
        write_session(&home.path().join(".claude"), now_ms() - 60_000);
        let p = provider(home.path(), false);
        p.scan_cli();
        let u = p.latest();
        let cli = u.cli.unwrap();
        assert_eq!(cli.tokens.output, 34);
        assert!(u.active, "son 2 dakikada yazılan günlük aktif sayılır");
        let local = u
            .readings
            .iter()
            .find(|r| r.source == DataSource::LocalCli)
            .unwrap();
        assert_eq!(local.confidence, Confidence::Estimated);
        assert_eq!(local.window, UsageWindowKind::Session5h);
    }

    #[test]
    fn custom_dir_wins_and_desktop_counts_as_active() {
        let home = tempfile::tempdir().unwrap();
        let custom = tempfile::tempdir().unwrap();
        // Oturum yalnızca özel klasörde, 1 saat önce: günlük aktif değil.
        write_session(custom.path(), now_ms() - 3_600_000);
        let p = provider(home.path(), true);
        p.configure(&AiProviderConfig {
            claude_dir_override: Some(custom.path().display().to_string()),
            admin_api_enabled: false,
        });
        p.scan_cli();
        p.scan_processes();
        let u = p.latest();
        assert!(u.cli.is_some());
        assert!(u.active, "claude.exe açıkken rozet yanar");
        let info = p.claude_dir().unwrap();
        assert_eq!(
            info.origin,
            Some(cova_core::ai::claude_dir::ClaudeDirOrigin::Custom)
        );
    }

    #[test]
    fn missing_dir_is_reported_without_error_spam() {
        let home = tempfile::tempdir().unwrap();
        let p = provider(home.path(), false);
        p.scan_cli();
        let u = p.latest();
        assert!(u.cli.is_none());
        assert!(!u.active);
        let cli = u
            .sources
            .iter()
            .find(|s| s.source == DataSource::LocalCli)
            .unwrap();
        assert!(!cli.enabled);
        assert!(cli.error.as_deref().unwrap_or("").contains("bulunamadı"));
    }

    #[tokio::test]
    async fn admin_without_key_reports_and_bridge_readings_are_merged() {
        let home = tempfile::tempdir().unwrap();
        let p = provider(home.path(), false);
        p.configure(&AiProviderConfig {
            claude_dir_override: None,
            admin_api_enabled: true,
        });
        p.fetch_admin().await;
        let admin = p
            .latest()
            .sources
            .into_iter()
            .find(|s| s.source == DataSource::AdminApi)
            .unwrap();
        assert!(admin.enabled);
        assert_eq!(
            admin.error.as_deref(),
            Some("Admin anahtarı kayıtlı değil.")
        );

        let mut rx = p.subscribe();
        let mut u = AiUsage::new(
            CLAUDE_PROVIDER,
            UsageWindowKind::Session5h,
            DataSource::BrowserBridge,
            Confidence::Exact,
            now_ms(),
        );
        u.used_pct = Some(42.0);
        p.ingest(ExternalReading::Usages {
            usages: vec![u],
            plan: Some("Max".into()),
        });
        let got = rx.recv().await.unwrap();
        assert_eq!(got.plan.as_deref(), Some("Max"));
        assert!(got.readings.iter().any(|r| r.used_pct == Some(42.0)));
        p.ingest(ExternalReading::TabState {
            open: true,
            focused: true,
        });
        assert!(p.latest().active);
        p.ingest(ExternalReading::Disconnected);
        let after = p.latest();
        assert!(after.readings.is_empty() && !after.active && after.plan.is_none());
    }

    #[tokio::test]
    async fn run_loop_publishes_after_refresh() {
        let home = tempfile::tempdir().unwrap();
        write_session(&home.path().join(".claude"), now_ms() - 10_000);
        let p = provider(home.path(), false);
        let mut rx = p.subscribe();
        let task = tokio::spawn(p.clone().run());
        p.refresh();
        let got = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let u = rx.recv().await.unwrap();
                if u.cli.is_some() {
                    break u;
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(got.cli.unwrap().messages, 1);
        task.abort();
    }
}
