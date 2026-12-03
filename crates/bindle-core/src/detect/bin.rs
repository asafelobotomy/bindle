//! Prebuilt `-bin` packages that stand for their source package: `uq-bin`
//! provides `uq`, so a system with it has uQ even though `pacman -Qq` lists
//! no `uq`. Only a `<name>-bin` that provides `<name>` counts, which keeps
//! `installed` (and `package_conflicts`, which pacman removes by name) exact.

use std::collections::BTreeSet;
use std::process::Command;

/// The stems the installed `-bin` packages provide (`uq` for `uq-bin`).
pub(super) fn provided(installed: &BTreeSet<String>) -> BTreeSet<String> {
    let bins: Vec<&str> = installed.iter().map(String::as_str).filter(|p| p.ends_with("-bin")).collect();
    if bins.is_empty() {
        return BTreeSet::new();
    }
    let out = Command::new("pacman").env("LC_ALL", "C").args(["-Qi", "--"]).args(&bins).output();
    out.map(|o| stems(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default()
}

/// From `pacman -Qi` blocks: each `<x>-bin` whose Provides names `<x>`
/// (bare or with a version).
fn stems(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let (mut name, mut in_provides) = (String::new(), false);
    for line in text.lines() {
        let (key, value) = match line.split_once(" : ") {
            Some((k, v)) if !k.starts_with(' ') => (k.trim(), v),
            _ if in_provides && line.starts_with(' ') => ("", line),
            _ => {
                in_provides = false;
                continue;
            }
        };
        match key {
            "Name" => name = value.trim().to_string(),
            "Provides" | "" => {
                in_provides = true;
                let Some(stem) = name.strip_suffix("-bin") else { continue };
                let names = value.split_whitespace().map(|p| p.split(['=', '<', '>']).next().unwrap_or(p));
                if names.into_iter().any(|p| p == stem) {
                    out.insert(stem.to_string());
                }
            }
            _ => in_provides = false,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bin_counts_as_the_package_it_provides() {
        let text = "Name            : uq-bin\nVersion         : 0.3.59-1\nProvides        : uq=0.3.59\nConflicts With  : uq\n\n\
            Name            : paru-bin\nProvides        : paru\n\n\
            Name            : romforge-bin\nProvides        : libfoo.so=1-64  romforge-cli\n                  romforge=0.22.2\n\n\
            Name            : bibata-cursor-theme-bin\nProvides        : None\n\n\
            Name            : other\nProvides        : other-bin\n";
        let got: Vec<String> = stems(text).into_iter().collect();
        assert_eq!(got, ["paru", "romforge", "uq"]);
    }
}
