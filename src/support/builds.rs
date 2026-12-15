//! Which build is running: the server binary's size and when it was written, which a deploy
//! changes and a restart of the same build doesn't. Caches of what the server builds carry it in
//! their keys, so a deploy never serves what the last build made.

use std::path::Path;
use std::sync::OnceLock;
use std::time::UNIX_EPOCH;

/// The running binary's stamp, read once.
pub fn binary() -> &'static str {
    static BINARY: OnceLock<String> = OnceLock::new();
    BINARY.get_or_init(|| std::env::current_exe().map_or_else(|_| "-".to_owned(), |path| stamp(&path)))
}

/// A file's size and modification time, as `size:nanoseconds`, or `-` when it can't be read.
pub fn stamp(path: &Path) -> String {
    let Ok(metadata) = std::fs::metadata(path) else {
        return "-".to_owned();
    };
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_nanos());

    format!("{}:{modified}", metadata.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_build_of_a_file_has_a_new_stamp() {
        let dir = std::env::temp_dir().join(format!("cms-builds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("server");

        assert_eq!(stamp(&file), "-");
        std::fs::write(&file, "first build").unwrap();
        let first = stamp(&file);
        assert!(first.starts_with("11:"), "{first}");
        assert_eq!(stamp(&file), first, "reading it again changes nothing");
        std::fs::write(&file, "the second build").unwrap();
        assert_ne!(stamp(&file), first);

        std::fs::remove_dir_all(&dir).unwrap();
        assert_ne!(binary(), "-", "the test binary itself has a stamp");
    }
}
