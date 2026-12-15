//! Küçük dosya yardımcıları.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// Dosyayı atomik yazar: önce yanındaki geçici dosyaya yazılır, diske boşaltılır,
/// sonra hedefin üzerine yeniden adlandırılır. Yarıda kalan yazma hedefi bozmaz.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut tmp_name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_replaces_without_leaving_temp() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| unreachable!("{e}"));
        let p = dir.path().join("a/b/note.md");
        write_atomic(&p, b"bir").unwrap_or_else(|e| unreachable!("{e}"));
        write_atomic(&p, b"iki").unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(fs::read_to_string(&p).unwrap_or_default(), "iki");
        assert!(!dir.path().join("a/b/note.md.tmp").exists());
    }
}
