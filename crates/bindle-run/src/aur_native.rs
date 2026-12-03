//! AUR packages updated without an AUR helper. Bindle's own setups install
//! paru; a system put together by hand, or one whose AUR packages came from
//! bindaru (which builds with makepkg), may have none, and its AUR packages
//! would never update. bindleUP then builds them the way bindaru does: the
//! recipe from the AUR, what the build needs from the repositories through
//! the run's root helper (as dependencies, so the Orphans stage clears them),
//! `makepkg` as the user, and the built files through the helper again. No
//! password of its own, nothing new left installed.
//!
//! What it can't do is what makepkg can't: a package that needs another AUR
//! package which isn't installed yet. That one is reported and left as it is.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use bindle_core::Step;

use crate::protocol::Request;
use crate::session::Session;
use crate::sys::valid_name;
use crate::user;

/// What a recipe needs before it builds and installs, from `makepkg
/// --printsrcinfo`: `depends`, `makedepends`, `checkdepends` (and their
/// `_<arch>` forms), version bounds kept for `pacman -T`.
pub fn needs(srcinfo: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in srcinfo.lines() {
        let Some((key, value)) = line.trim().split_once(" = ") else { continue };
        let kind = key.split('_').next().unwrap_or(key);
        let dep = value.trim();
        if matches!(kind, "depends" | "makedepends" | "checkdepends")
            && !dep.is_empty()
            && !out.iter().any(|d| d == dep)
        {
            out.push(dep.to_string());
        }
    }
    out
}

/// `fzf>=0.40` → `fzf`.
pub fn bare(dep: &str) -> &str {
    dep.split(['<', '>', '=']).next().unwrap_or(dep).trim()
}

fn stdout(prog: &str, args: &[&str], dir: Option<&Path>) -> Result<String> {
    let mut cmd = Command::new(prog);
    cmd.args(args).env("LC_ALL", "C");
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    let out = cmd.output().with_context(|| format!("start `{prog}`"))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// What the recipe in `dir` needs that nothing installed provides, as names
/// the repositories have. An error names what only the AUR has.
fn missing(package: &str, dir: &Path) -> Result<Vec<String>> {
    let all = needs(&stdout("makepkg", &["--printsrcinfo"], Some(dir))?);
    if all.is_empty() {
        return Ok(vec![]);
    }
    let mut args = vec!["-T", "--"];
    args.extend(all.iter().map(String::as_str));
    let lacking: Vec<String> =
        stdout("pacman", &args, None)?.lines().map(|l| bare(l).to_string()).filter(|n| valid_name(n)).collect();
    let aur_only: Vec<&str> = lacking
        .iter()
        .filter(|n| {
            stdout("pacman", &["-Sp", "--print-format", "%n", "--", n], None).is_ok_and(|o| o.trim().is_empty())
        })
        .map(String::as_str)
        .collect();
    if !aur_only.is_empty() {
        bail!(
            "{package} needs {}, which only the AUR has: install it first (bindaru, or Bindle's AUR helper module)",
            aur_only.join(", ")
        );
    }
    Ok(lacking)
}

fn update_one(session: &mut Session, package: &str, tty: bool, line: &mut dyn FnMut(&str)) -> Result<()> {
    if !valid_name(package) {
        bail!("invalid package name `{package}`");
    }
    line(&format!("building {package} with makepkg"));
    let cache = user::aur_cache()?;
    std::fs::create_dir_all(&cache)?;
    let dir = cache.join(package);
    user::clone_aur(package, &dir, line)?;
    let lacking = missing(package, &dir)?;
    if !lacking.is_empty() {
        let mut argv: Vec<String> =
            ["pacman", "-S", "--needed", "--asdeps", "--noconfirm", "--"].map(String::from).to_vec();
        argv.extend(lacking);
        session.root(&Request::Run { step: Step::RunAsRoot { module: "bindleup".into(), argv } }, line)?;
    }
    let d = dir.to_string_lossy().into_owned();
    let mut argv: Vec<String> = vec!["env".into(), "-C".into(), d];
    argv.extend(crate::elevated::build_env().into_iter().map(|(k, v)| format!("{k}={v}")));
    argv.extend(["makepkg", "--noconfirm", "--force", "--nocheck"].map(String::from));
    session.user(&argv, tty, line).with_context(|| format!("{package} did not build"))?;
    let files = user::built_files(package, &dir)?;
    session.root(&Request::InstallFiles { paths: files }, line)
}

/// Build and install each of `packages` in order. One that fails doesn't
/// keep the others out; the error names the ones left as they were.
pub fn update(session: &mut Session, packages: &[String], tty: bool, line: &mut dyn FnMut(&str)) -> Result<()> {
    if session.rehearsal() {
        line(&format!("would build with makepkg and install: {}", packages.join(" ")));
        return Ok(());
    }
    let mut failed = Vec::new();
    for p in packages {
        if let Err(e) = update_one(session, p, tty, line) {
            line(&format!("{e:#}"));
            failed.push(p.as_str());
        }
    }
    if failed.is_empty() {
        return Ok(());
    }
    bail!("not updated from the AUR: {} (the others are in)", failed.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recipe_says_what_it_needs() {
        let info = "pkgbase = demo\n\tpkgver = 1\n\tmakedepends = go\n\tdepends = fzf>=0.40\n\tdepends_x86_64 = lib32-glibc\n\tcheckdepends = go\n\toptdepends = sudo: for things\n\npkgname = demo\n";
        let n = needs(info);
        assert_eq!(n, ["go", "fzf>=0.40", "lib32-glibc"]);
        assert_eq!(bare(&n[1]), "fzf");
    }
}
