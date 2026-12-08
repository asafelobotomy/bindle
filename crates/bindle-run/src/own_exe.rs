//! This program's own path, even after an update replaced it on disk.
//!
//! pacman installs a new file and unlinks the old one, so after Bindle updates
//! itself `/proc/self/exe` (what `std::env::current_exe` reads) names the old,
//! deleted file: "/usr/bin/bindle-gui (deleted)". Starting that path fails with
//! "No such file or directory", which is what the update window's Go on did.

use std::io;
use std::path::{Path, PathBuf};

/// What Linux adds to `/proc/self/exe` once the running file is gone.
const DELETED: &str = " (deleted)";

/// The path to start this program again: the file now at the place this one
/// was started from (the new version after a self-update).
pub fn own_exe() -> io::Result<PathBuf> {
    live_path(std::env::current_exe()?)
}

/// `exe` as it is on disk now: unchanged while it exists, without Linux's
/// " (deleted)" mark when a new file took its place, else NotFound.
pub fn live_path(exe: PathBuf) -> io::Result<PathBuf> {
    if exe.is_file() {
        return Ok(exe);
    }
    let replaced = exe.to_str().and_then(|s| s.strip_suffix(DELETED)).map(Path::new);
    match replaced {
        Some(p) if p.is_file() => Ok(p.to_path_buf()),
        _ => Err(io::Error::new(io::ErrorKind::NotFound, format!("{} is gone and nothing replaced it", exe.display()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;

    const CHILD: &str = "BINDLE_TEST_OWN_EXE_CHILD";

    /// Copies a binary that is exec'd next. `cp` writes it, not this process:
    /// another test's fork could inherit our write handle and make the exec
    /// fail with ETXTBSY ("Text file busy").
    fn copy_to_run(from: &Path, to: &Path) {
        let status = Command::new("cp").arg("--").arg(from).arg(to).status().unwrap();
        assert!(status.success(), "cp {} {}", from.display(), to.display());
    }

    #[test]
    fn deleted_mark_is_dropped_only_when_a_file_replaced_it() {
        let dir = crate::sys::test_dir("own-exe-mark");
        let file = dir.join("bindle-gui");
        fs::write(&file, b"new").unwrap();
        assert_eq!(live_path(file.clone()).unwrap(), file);
        let marked = PathBuf::from(format!("{}{DELETED}", file.display()));
        assert_eq!(live_path(marked.clone()).unwrap(), file);
        fs::remove_file(&file).unwrap();
        assert_eq!(live_path(marked).unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    /// The real case: a copy of this test binary replaces its own file the way
    /// pacman does (new file renamed over it), then must still find itself.
    #[test]
    fn finds_itself_after_its_file_is_replaced() {
        if let Some(expected) = std::env::var_os(CHILD) {
            let me = std::env::current_exe().unwrap();
            let fresh = me.with_extension("new");
            copy_to_run(&me, &fresh);
            fs::rename(&fresh, &me).unwrap();
            assert!(std::env::current_exe().unwrap().to_string_lossy().ends_with(DELETED), "kernel marks the old file");
            assert_eq!(own_exe().unwrap(), PathBuf::from(expected));
            // And it starts: the new file runs and answers.
            let out = Command::new(own_exe().unwrap()).arg("--list").output().unwrap();
            assert!(out.status.success());
            return;
        }
        let dir = crate::sys::test_dir("own-exe-replace");
        let copy = dir.join("bindle-gui");
        copy_to_run(&std::env::current_exe().unwrap(), &copy);
        let status = Command::new(&copy)
            .args(["--exact", "own_exe::tests::finds_itself_after_its_file_is_replaced", "--nocapture"])
            .env(CHILD, &copy)
            .status()
            .unwrap();
        let _ = fs::remove_dir_all(&dir);
        assert!(status.success(), "the replaced copy must find and start its new file");
    }
}
