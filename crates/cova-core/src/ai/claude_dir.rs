//! `.claude` dizininin seçimi (ARCHITECTURE.md §8.A, K-kararı: özel yol).
//!
//! Sıra: Ayarlar > AI'daki özel yol → `CLAUDE_CONFIG_DIR` (virgülle ayrılmış
//! birden çok yol olabilir) → `%USERPROFILE%\.claude` → `~/.config/claude`.
//! Bir aday ancak içinde `projects/` klasörü varsa geçerlidir. Özel yol geçersizse
//! sessizce yok sayılmaz: otomatik algılanana dönülür ve bu durum notla bildirilir.
//! Dosya sistemine dokunmaz; varlık denetimi çağırana aittir (test edilebilirlik).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ClaudeDirOrigin {
    /// Kullanıcının Ayarlar'da seçtiği yol.
    Custom,
    /// `CLAUDE_CONFIG_DIR` ortam değişkeni.
    Env,
    /// Varsayılan konum.
    Default,
}

/// Ayarlar ekranında gösterilen sonuç.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClaudeDirInfo {
    /// Kullanılan `.claude` dizini; hiçbiri geçerli değilse `None`.
    pub path: Option<String>,
    pub origin: Option<ClaudeDirOrigin>,
    /// Kullanıcıya gösterilecek not (ör. özel yol geçersiz).
    pub note: Option<String>,
}

/// Seçilen dizin ve kaynağı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub dir: PathBuf,
    pub origin: ClaudeDirOrigin,
}

/// Kullanıcı `projects` klasörünün kendisini seçtiyse üst dizini kullan.
fn normalize(p: &str) -> Option<PathBuf> {
    let p = p.trim().trim_matches('"');
    if p.is_empty() {
        return None;
    }
    let path = PathBuf::from(p);
    if path
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("projects"))
    {
        return path.parent().map(Path::to_path_buf);
    }
    Some(path)
}

/// Sıralı aday listesi.
#[must_use]
pub fn candidates(
    custom: Option<&str>,
    env_config_dir: Option<&str>,
    home: Option<&Path>,
) -> Vec<Resolved> {
    let mut out = Vec::new();
    if let Some(dir) = custom.and_then(normalize) {
        out.push(Resolved {
            dir,
            origin: ClaudeDirOrigin::Custom,
        });
    }
    if let Some(env) = env_config_dir {
        for part in env.split(',') {
            if let Some(dir) = normalize(part) {
                out.push(Resolved {
                    dir,
                    origin: ClaudeDirOrigin::Env,
                });
            }
        }
    }
    if let Some(home) = home {
        for dir in [home.join(".claude"), home.join(".config").join("claude")] {
            out.push(Resolved {
                dir,
                origin: ClaudeDirOrigin::Default,
            });
        }
    }
    out
}

/// İlk geçerli adayı seçer. `has_projects(dir)` → `dir/projects` bir klasör mü.
pub fn resolve(
    custom: Option<&str>,
    env_config_dir: Option<&str>,
    home: Option<&Path>,
    has_projects: impl Fn(&Path) -> bool,
) -> (Option<Resolved>, ClaudeDirInfo) {
    let all = candidates(custom, env_config_dir, home);
    let custom_given = all
        .first()
        .is_some_and(|c| c.origin == ClaudeDirOrigin::Custom);
    let chosen = all.into_iter().find(|c| has_projects(&c.dir));
    let custom_rejected = custom_given
        && chosen
            .as_ref()
            .is_none_or(|c| c.origin != ClaudeDirOrigin::Custom);
    let note = match (&chosen, custom_rejected) {
        (Some(_), true) => Some(
            "Seçilen klasörde projects/ bulunamadı; otomatik algılanan klasör kullanılıyor."
                .to_owned(),
        ),
        (None, true) => Some(
            "Seçilen klasörde projects/ bulunamadı ve otomatik algılama da bir .claude klasörü bulamadı."
                .to_owned(),
        ),
        (None, false) => Some(
            "Claude Code klasörü bulunamadı. Claude Code kurulu değilse bu normaldir.".to_owned(),
        ),
        (Some(_), false) => None,
    };
    let info = ClaudeDirInfo {
        path: chosen.as_ref().map(|c| c.dir.display().to_string()),
        origin: chosen.as_ref().map(|c| c.origin),
        note,
    };
    (chosen, info)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> PathBuf {
        PathBuf::from("/u")
    }

    #[test]
    fn custom_wins_when_valid() {
        let (r, info) = resolve(Some("/x/.claude"), Some("/env"), Some(&home()), |_| true);
        assert_eq!(r.map(|r| r.origin), Some(ClaudeDirOrigin::Custom));
        assert_eq!(info.note, None);
    }

    #[test]
    fn invalid_custom_falls_back_with_note() {
        let (r, info) = resolve(Some("/x/.claude"), None, Some(&home()), |p| {
            p == Path::new("/u/.claude")
        });
        assert_eq!(r.map(|r| r.origin), Some(ClaudeDirOrigin::Default));
        assert!(info.note.is_some_and(|n| n.contains("otomatik")));
    }

    #[test]
    fn env_list_and_projects_folder_are_understood() {
        let c = candidates(Some("/a/.claude/projects"), Some("/e1, /e2"), Some(&home()));
        // Yol karşılaştırması bileşen bazında yapılır; Windows'ta `\\` ayırıcısı da geçerli.
        let dirs: Vec<PathBuf> = c.iter().map(|c| c.dir.clone()).collect();
        let expected: Vec<PathBuf> = vec![
            "/a/.claude".into(),
            "/e1".into(),
            "/e2".into(),
            home().join(".claude"),
            home().join(".config").join("claude"),
        ];
        assert_eq!(dirs, expected);
        let (r, _) = resolve(None, Some("/e1,/e2"), Some(&home()), |p| {
            p == Path::new("/e2")
        });
        assert_eq!(r.map(|r| r.origin), Some(ClaudeDirOrigin::Env));
    }

    #[test]
    fn nothing_found() {
        let (r, info) = resolve(Some("  "), None, None, |_| true);
        assert!(r.is_none());
        assert!(info.path.is_none());
        assert!(info.note.is_some());
    }
}
