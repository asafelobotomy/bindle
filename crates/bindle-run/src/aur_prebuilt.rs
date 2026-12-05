//! Installed source builds swapped for their prebuilt (`-bin`) packages.
//!
//! A `-bin` recipe downloads the release's own package and checks its
//! sha256; nothing compiles. Each recipe is fetched from the AUR and run
//! with `makepkg --nodeps` as the user (it needs nothing to build, and its
//! run-time partners arrive in the same transaction), then every package
//! goes in with one `pacman -U` through the run's root helper. A `-bin`
//! conflicts with and provides its source package, so pacman swaps the two
//! in that transaction or refuses and changes nothing: no moment without
//! the app, unlike remove-then-install.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result, bail};
use bindle_core::Step;

use crate::protocol::Request;
use crate::session::Session;
use crate::sys::valid_name;
use crate::user;

/// pacman's `--ask` for the swap: remove the conflicting source package (4)
/// and leave out what can't be resolved yet (16) instead of answering "no".
const ASK: &str = "20";

/// Of the files one recipe built, the ones for `wanted` packages:
/// `<name>-<pkgver>-<pkgrel>-<arch>.pkg.tar.*`.
pub fn files_for(files: &[String], wanted: &BTreeSet<&str>) -> Vec<String> {
    files
        .iter()
        .filter(|f| {
            let name = Path::new(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let mut parts = name.rsplitn(4, '-');
            let (_arch, _rel, _ver) = (parts.next(), parts.next(), parts.next());
            parts.next().is_some_and(|pkg| wanted.contains(pkg))
        })
        .cloned()
        .collect()
}

fn fetch(session: &mut Session, base: &str, tty: bool, line: &mut dyn FnMut(&str)) -> Result<Vec<String>> {
    if !valid_name(base) {
        bail!("invalid package name `{base}`");
    }
    let cache = user::aur_cache()?;
    std::fs::create_dir_all(&cache)?;
    let dir = cache.join(base);
    user::clone_aur(base, &dir, line)?;
    let d = dir.to_string_lossy().into_owned();
    let argv: Vec<String> =
        ["env", "-C", &d, "makepkg", "--nodeps", "--noconfirm", "--force", "--nocheck"].map(String::from).to_vec();
    session.user(&argv, tty, line).with_context(|| format!("{base} could not be fetched"))?;
    user::built_files(base, &dir)
}

/// Prebuilt packages whose recipe couldn't be fetched (a download or its
/// sha256 failed): their source builds stay, and the others went in.
#[derive(Debug)]
pub struct PrebuiltLeftOut {
    pub packages: Vec<String>,
}

impl std::fmt::Display for PrebuiltLeftOut {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "no prebuilt package this time for: {} (their source builds stay)", self.packages.join(", "))
    }
}

impl std::error::Error for PrebuiltLeftOut {}

/// Swap in each (`package`, its AUR recipe). A recipe that can't be fetched
/// leaves its source build as it is; the error ([`PrebuiltLeftOut`]) names
/// it once the others are in.
pub fn swap(session: &mut Session, packages: &[(String, String)], tty: bool, line: &mut dyn FnMut(&str)) -> Result<()> {
    let names: Vec<&str> = packages.iter().map(|(p, _)| p.as_str()).collect();
    if session.rehearsal() {
        line(&format!("would download and swap in the prebuilt packages: {}", names.join(" ")));
        return Ok(());
    }
    let bases: BTreeSet<&str> = packages.iter().map(|(_, b)| b.as_str()).collect();
    let (mut files, mut failed) = (Vec::new(), Vec::new());
    for base in bases {
        let wanted: BTreeSet<&str> = packages.iter().filter(|(_, b)| b == base).map(|(p, _)| p.as_str()).collect();
        line(&format!("downloading the prebuilt {}", wanted.iter().copied().collect::<Vec<_>>().join(" and ")));
        match fetch(session, base, tty, line) {
            Ok(built) => files.extend(files_for(&built, &wanted)),
            Err(e) => {
                line(&format!("{e:#}"));
                failed.extend(wanted);
            }
        }
    }
    if !files.is_empty() {
        let mut argv: Vec<String> = ["pacman", "-U", "--noconfirm", "--ask", ASK, "--"].map(String::from).to_vec();
        argv.extend(files);
        session
            .root(&Request::Run { step: Step::RunAsRoot { module: "bindleup".into(), argv } }, line)
            .context("the prebuilt packages didn't go in; the source builds are as they were")?;
    }
    if failed.is_empty() {
        return Ok(());
    }
    Err(PrebuiltLeftOut { packages: failed.into_iter().map(String::from).collect() }.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_wanted_packages_of_a_recipe_go_in() {
        let files: Vec<String> = [
            "/c/xzram-bin/xzram-bin-0.7.11-1-x86_64.pkg.tar.zst",
            "/c/xzram-bin/xzram-gui-bin-0.7.11-1-x86_64.pkg.tar.zst",
            "/c/xzram-bin/xzram-bin-debug-0.7.11-1-x86_64.pkg.tar.zst",
        ]
        .map(String::from)
        .to_vec();
        let one = files_for(&files, &BTreeSet::from(["xzram-bin"]));
        assert_eq!(one, [files[0].clone()]);
        let both = files_for(&files, &BTreeSet::from(["xzram-bin", "xzram-gui-bin"]));
        assert_eq!(both, files[..2]);
    }
}
