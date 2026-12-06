//! How Bindle downloads files: through hauler when it is installed, so Bindle's downloads show in
//! hauler's list with hauler's resume and speed limits, else with curl.
//!
//! `hauler curl` takes curl's own options, hands a plain file download to hauler, and runs the
//! real curl for anything it doesn't take (hauler not running, hand-off off), so the same
//! command line works either way.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

const HAULER: &str = "/usr/bin/hauler";

/// The program and the arguments before curl's own options.
pub fn argv() -> Vec<String> {
    static TAKES_CURL: OnceLock<bool> = OnceLock::new();
    let hauler = Path::new(HAULER);
    argv_with(hauler, *TAKES_CURL.get_or_init(|| takes_curl(hauler)))
}

/// hauler 0.3.0 added `hauler curl`; an older hauler answers "unrecognized subcommand".
/// `hauler curl --version` runs the real curl's --version, so it succeeds only on a hauler that has it.
fn takes_curl(hauler: &Path) -> bool {
    hauler.is_file()
        && Command::new(hauler)
            .args(["curl", "--version"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
}

fn argv_with(hauler: &Path, takes_curl: bool) -> Vec<String> {
    if takes_curl {
        vec![hauler.to_string_lossy().into_owned(), "curl".into(), "--hauler-from".into(), "bindle".into()]
    } else {
        vec!["curl".into()]
    }
}

/// [`argv`] as a command, ready for curl's options.
pub fn command() -> Command {
    let argv = argv();
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..]);
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hauler_when_installed_else_curl() {
        let missing = Path::new("/definitely/not/hauler");
        assert!(!takes_curl(missing));
        assert_eq!(argv_with(missing, false), ["curl"]);
        assert_eq!(argv_with(Path::new(HAULER), true)[1..], ["curl", "--hauler-from", "bindle"]);
        // A program that fails `curl --version`, like hauler 0.2, is not used.
        assert!(!takes_curl(Path::new("/usr/bin/false")));
    }
}
