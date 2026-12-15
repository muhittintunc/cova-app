//! Çalışan süreç taraması (sysinfo). Aktiflik rozetinde Claude Desktop'ın
//! (`claude.exe`) açık olup olmadığını anlamak için kullanılır.

use parking_lot::Mutex;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

use crate::error::PlatformError;
use crate::traits::ProcessScanner;

pub struct SysinfoProcesses {
    system: Mutex<System>,
}

impl std::fmt::Debug for SysinfoProcesses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SysinfoProcesses").finish_non_exhaustive()
    }
}

impl SysinfoProcesses {
    pub fn new() -> Result<Self, PlatformError> {
        let system = System::new().map_err(|e| PlatformError::Os(e.to_string()))?;
        Ok(Self {
            system: Mutex::new(system),
        })
    }
}

/// Süreç adı eşleşmesi: büyük/küçük harf duyarsız, `.exe` uzantısı isteğe bağlı.
fn matches(process: &str, wanted: &str) -> bool {
    let strip = |s: &str| {
        let lower = s.to_ascii_lowercase();
        lower
            .strip_suffix(".exe")
            .map(str::to_owned)
            .unwrap_or(lower)
    };
    strip(process) == strip(wanted)
}

impl ProcessScanner for SysinfoProcesses {
    fn any_running(&self, exe_names: &[&str]) -> bool {
        let mut system = self.system.lock();
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        system.processes().values().any(|p| {
            let name = p.name().to_string_lossy();
            exe_names.iter().any(|w| matches(&name, w))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_with_or_without_exe() {
        assert!(matches("Claude.exe", "claude.exe"));
        assert!(matches("claude", "claude.exe"));
        assert!(!matches("claude-helper.exe", "claude.exe"));
    }

    #[test]
    fn scanner_sees_no_fake_process() {
        let s = SysinfoProcesses::new().unwrap();
        assert!(!s.any_running(&["cova-kesinlikle-olmayan-surec.exe"]));
    }
}
