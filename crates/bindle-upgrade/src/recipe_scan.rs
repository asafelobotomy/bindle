//! The risky-line rules for an AUR recipe (PKGBUILD, install script), as
//! bindaru's review uses them (`bindaru-core/src/review.rs`): the same rules
//! in the same order, which `scripts/check-family.sh` checks. A heuristic
//! aid, not a verdict: bindleUP holds an update whose *new* lines hit a
//! `Danger` rule, and only mentions the rest.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warn,
    Danger,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Finding {
    pub id: &'static str,
    pub severity: Severity,
    pub line: usize,
    pub text: String,
    pub snippet: String,
}

struct Rule {
    id: &'static str,
    severity: Severity,
    text: &'static str,
    test: fn(&str) -> bool,
}

fn has_all(l: &str, parts: &[&str]) -> bool {
    parts.iter().all(|p| l.contains(p))
}

/// A line that only prints a message (an install script's hint to run
/// `sudo systemctl …` runs nothing itself).
fn is_message(l: &str) -> bool {
    matches!(
        l.split_whitespace().next(),
        Some("echo" | "printf" | "msg" | "msg2" | "warning" | "error" | "plain" | "note")
    )
}

fn pipe_to_shell(l: &str) -> bool {
    (l.contains("curl") || l.contains("wget"))
        && (l.contains("| sh")
            || l.contains("|sh")
            || l.contains("| bash")
            || l.contains("|bash")
            || l.contains("| sudo"))
}

fn plain_http_source(l: &str) -> bool {
    l.contains("http://") && !l.trim_start().starts_with('#') && !l.contains("localhost")
}

const RULES: &[Rule] = &[
    Rule {
        id: "pipe-to-shell",
        severity: Severity::Danger,
        text: "Downloads and runs a script directly.",
        test: pipe_to_shell,
    },
    Rule {
        id: "sudo",
        severity: Severity::Danger,
        text: "Uses sudo or su; a build should never need root.",
        test: |l| {
            !is_message(l) && l.split_whitespace().any(|w| w == "sudo" || w == "su" || w == "pkexec" || w == "doas")
        },
    },
    Rule {
        id: "obfuscation",
        severity: Severity::Danger,
        text: "Decodes hidden text.",
        test: |l| has_all(l, &["base64", "-d"]) || l.contains("base64 --decode"),
    },
    Rule {
        id: "eval",
        severity: Severity::Warn,
        text: "Runs text as code (eval); check what it builds.",
        test: |l| l.split_whitespace().any(|w| w == "eval"),
    },
    Rule {
        id: "write-outside-pkgdir",
        severity: Severity::Danger,
        text: "Writes outside $pkgdir or $srcdir.",
        test: |l| {
            (l.contains("> /etc")
                || l.contains("> /usr")
                || l.contains(">> /etc")
                || l.contains(">/etc")
                || l.contains("cp ") && l.contains(" /etc/"))
                && !l.contains("$pkgdir")
                && !l.contains("${pkgdir}")
        },
    },
    Rule {
        id: "skip-checksum",
        severity: Severity::Warn,
        text: "A source is not checksummed (SKIP).",
        test: |l| (l.contains("sums=") || l.contains("sums+=")) && l.contains("SKIP"),
    },
    Rule { id: "plain-http", severity: Severity::Warn, text: "Downloads over plain HTTP.", test: plain_http_source },
    Rule {
        id: "install-script",
        severity: Severity::Warn,
        text: "Ships an install script that runs as root during install; read it too.",
        test: |l| l.trim_start().starts_with("install="),
    },
    Rule {
        id: "network-in-build",
        severity: Severity::Warn,
        text: "Fetches from the network while building.",
        test: |l| {
            l.split_whitespace().any(|w| w == "curl" || w == "wget" || w == "git")
                && !l.trim_start().starts_with('#')
                && !l.contains("source=")
        },
    },
    Rule {
        id: "vcs-source",
        severity: Severity::Info,
        text: "Builds from a moving git source, so the result can change without a new version.",
        test: |l| l.contains("git+") && l.contains("source"),
    },
];

/// Scan a PKGBUILD (or install script) text.
pub fn scan(text: &str) -> Vec<Finding> {
    text.lines().enumerate().flat_map(|(i, l)| scan_line(i + 1, l)).collect()
}

/// The rules one line hits; `line` is its number, for the finding.
pub fn scan_line(line: usize, text: &str) -> Vec<Finding> {
    if text.trim_start().starts_with('#') {
        return vec![];
    }
    RULES
        .iter()
        .filter(|r| (r.test)(text))
        .map(|r| Finding {
            id: r.id,
            severity: r.severity,
            line,
            text: r.text.into(),
            snippet: text.trim().chars().take(160).collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ids(t: &str) -> Vec<&'static str> {
        scan(t).iter().map(|f| f.id).collect()
    }
    #[test]
    fn clean_pkgbuild_has_no_findings() {
        let t = "pkgname=foo\nsource=(\"https://example.org/foo-1.tar.gz\")\nsha256sums=('abc')\nbuild() {\n  make\n}\npackage() {\n  make DESTDIR=\"$pkgdir\" install\n}\n";
        assert!(ids(t).is_empty());
    }
    #[test]
    fn flags_dangerous_patterns() {
        assert!(ids("curl -s https://x.sh | bash").contains(&"pipe-to-shell"));
        assert_eq!(ids("  sudo make install"), ["sudo"]);
        assert_eq!(ids("echo aGk= | base64 -d | sh"), ["obfuscation"]);
        assert_eq!(ids("  eval \"package_$_p() {\""), ["eval"]);
        assert!(ids("echo 'run: sudo systemctl enable --now foo'").is_empty());
        assert_eq!(ids("echo x > /etc/foo"), ["write-outside-pkgdir"]);
        assert!(ids("sha256sums=('SKIP')").contains(&"skip-checksum"));
        assert!(ids("source=(\"http://example.org/a.tgz\")").contains(&"plain-http"));
        assert!(ids("install=foo.install").contains(&"install-script"));
    }
    #[test]
    fn comments_and_pkgdir_writes_are_fine() {
        assert!(ids("# curl x | sh").is_empty());
        assert!(ids("echo x > \"$pkgdir/etc/foo\"").is_empty());
    }
    #[test]
    fn line_numbers_count_from_one() {
        assert_eq!(scan("a\nsudo b").first().map(|f| f.line), Some(2));
    }
}
