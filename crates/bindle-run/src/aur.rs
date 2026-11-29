//! AUR steps that must not leave the system worse off: a package that takes
//! the place of an installed one is built before that one is removed, and a
//! package with a repo stand-in (`aur_fallback`) falls back to it.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, anyhow};
use bindle_core::Step;

use crate::apply::{Progress, root_request};
use crate::client::HelperClient;
use crate::protocol::Request;
use crate::user::{self, AurLeftOut};

/// The run's root helper and the `bindle` program an AUR helper's `sudo`
/// shim runs: with these the AUR helper's pacman calls need no password of
/// their own ([`crate::elevated`]).
pub struct Elevated<'a> {
    pub helper: &'a mut HelperClient,
    pub exe: &'a Path,
}

/// An AUR helper command: through the run's root helper when there is one
/// (`root`), else on its own (it then asks for the password itself).
pub(crate) fn run_aur(argv: &[String], root: Option<Elevated>, fake: bool, note: &mut dyn FnMut(&str)) -> Result<()> {
    // From the live ISO sudo already lets this run in without a password: the helper uses it.
    let granted = std::env::var_os(crate::client::GRANTED_SUDO).is_some_and(|v| v == "1");
    match root {
        Some(e) if !fake && !granted && crate::elevated::known(argv) => {
            crate::elevated::run(e.helper, e.exe, argv, crate::tty::own_tty_mine().as_deref(), note)
        }
        _ => user::run(argv, fake, note),
    }
}

/// How this run installs from the AUR.
pub(crate) struct AurRun<'a> {
    pub helper: &'a str,
    pub fallback: &'a BTreeMap<String, String>,
    /// AUR helpers skip their review prompts.
    pub unattended: bool,
    /// The `bindle` program the AUR helper's `sudo` shim runs.
    pub exe: &'a Path,
}

/// Build every one of `packages`; only then remove `remove` and install what
/// was built. One that cannot be built stops the step with nothing removed.
pub(crate) fn replace(
    packages: &[String],
    remove: &[String],
    run: &AurRun,
    fake: bool,
    helper: Option<&mut HelperClient>,
    progress: &mut dyn Progress,
) -> Result<()> {
    let (aur_helper, unattended) = (run.helper, run.unattended);
    let old = remove.join(" ");
    if fake {
        progress.note(&format!("would build {} from the AUR, then swap for {old}", packages.join(" ")));
        return Ok(());
    }
    let h = helper.context("no root helper to replace packages")?;
    let (mut files, mut failed) = (Vec::new(), Vec::new());
    for p in packages {
        progress.note(&format!("building {p} before {old} is removed"));
        let root = Elevated { helper: &mut *h, exe: run.exe };
        match user::build_package(aur_helper, p, unattended, Some(root), &mut |l| progress.note(l)) {
            Ok(built) => files.extend(built),
            Err(e) => {
                progress.note(&format!("{e:#}"));
                failed.push(p.clone());
            }
        }
    }
    if !failed.is_empty() {
        return Err(AurLeftOut { packages: failed, kept: remove.to_vec() }.into());
    }
    let step = Step::RemovePackages { packages: remove.to_vec() };
    root_request(h, &Request::Run { step }, &mut |l| progress.output(l))?;
    if files.is_empty() {
        return Ok(());
    }
    root_request(h, &Request::InstallFiles { paths: files.clone() }, &mut |l| progress.output(l))
        .map(drop)
        .with_context(|| format!("{old} was removed, but the built packages didn't install ({})", files.join(" ")))
}

/// Install `packages` with the AUR helper. One that cannot be installed and
/// has a repo stand-in in `fallback` gets that instead, through the root
/// helper; the step fails only for what is still missing after that.
pub(crate) fn install(
    packages: &[String],
    run: &AurRun,
    fake: bool,
    mut helper: Option<&mut HelperClient>,
    progress: &mut dyn Progress,
) -> Result<()> {
    let fallback = run.fallback;
    let root = helper.as_deref_mut().map(|h| Elevated { helper: h, exe: run.exe });
    let Err(e) = user::install_aur(run.helper, packages, run.unattended, fake, root, &mut |l| progress.note(l)) else {
        return Ok(());
    };
    let (repo, rest) = split_failed(packages, fallback, &installed);
    let Some(h) = helper.filter(|_| !repo.is_empty()) else { return Err(e) };
    for (p, f) in &repo {
        progress.note(&format!("{p} can't be built from the AUR right now; installing {f} from Arch in its place"));
    }
    let step = Step::InstallPackages { packages: repo.into_iter().map(|(_, f)| f).collect() };
    if let Err(second) = root_request(h, &Request::Run { step }, &mut |l| progress.output(l)) {
        progress.note(&format!("{second:#}"));
        return Err(e);
    }
    match rest.len() {
        0 => Ok(()),
        n if n == packages.len() => Err(anyhow!("no AUR package could be installed: {}", rest.join(", "))),
        _ => Err(AurLeftOut { packages: rest, kept: Vec::new() }.into()),
    }
}

/// Of `packages`, the ones not installed: (package, its repo fallback) pairs,
/// and the rest, which have none.
fn split_failed(
    packages: &[String],
    fallback: &BTreeMap<String, String>,
    installed: &dyn Fn(&str) -> bool,
) -> (Vec<(String, String)>, Vec<String>) {
    let mut repo = Vec::new();
    let mut rest = Vec::new();
    for p in packages.iter().filter(|p| !installed(p)) {
        match fallback.get(p) {
            Some(f) => repo.push((p.clone(), f.clone())),
            None => rest.push(p.clone()),
        }
    }
    (repo, rest)
}

fn installed(package: &str) -> bool {
    Command::new("pacman").args(["-Qq", "--", package]).output().is_ok_and(|o| o.status.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_missing_packages_fall_back() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let fallback = BTreeMap::from([("engine-bin".to_string(), "engine".to_string())]);
        let pkgs = s(&["engine-bin", "app", "other"]);
        let (repo, rest) = split_failed(&pkgs, &fallback, &|p| p == "app");
        assert_eq!(repo, [("engine-bin".to_string(), "engine".to_string())]);
        assert_eq!(rest, s(&["other"]));
        let (repo, rest) = split_failed(&pkgs, &fallback, &|_| true);
        assert!(repo.is_empty() && rest.is_empty());
    }
}
