//! Steps that must run as the invoking user (makepkg refuses root).

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use bindle_core::builtins::{AUR_HELPER, AUR_HELPER_COMMIT, AUR_HELPER_PKGBUILD_SHA256};

use crate::aur::{Elevated, run_aur};
use crate::sys::{shell_words, valid_name};

pub(crate) fn run(argv: &[String], fake: bool, note: &mut dyn FnMut(&str)) -> Result<()> {
    run_command(argv, &BTreeMap::new(), fake, note).map(drop)
}

/// A catalog user command. An exit code listed in `manual` isn't a failure:
/// its message (what the user still has to do) is returned instead.
pub(crate) fn run_command(
    argv: &[String],
    manual: &BTreeMap<String, String>,
    fake: bool,
    note: &mut dyn FnMut(&str),
) -> Result<Option<String>> {
    let shown = shell_words(argv);
    if fake {
        note(&format!("would run: {shown}"));
        return Ok(None);
    }
    let (prog, args) = argv.split_first().context("empty command")?;
    let status = Command::new(prog).args(args).status().with_context(|| format!("start `{prog}`"))?;
    exit_outcome(&shown, status.success(), status.code(), manual, &status.to_string())
}

fn exit_outcome(
    shown: &str,
    success: bool,
    code: Option<i32>,
    manual: &BTreeMap<String, String>,
    status: &str,
) -> Result<Option<String>> {
    if success {
        return Ok(None);
    }
    match code.and_then(|c| manual.get(&c.to_string())) {
        Some(todo) => Ok(Some(todo.clone())),
        None => bail!("`{shown}` failed ({status})"),
    }
}

/// Build the AUR helper as the user, from the pinned AUR commit; returns the
/// package files for the root helper to install.
pub fn build_aur(package: &str, fake: bool, note: &mut dyn FnMut(&str)) -> Result<Vec<String>> {
    if package != AUR_HELPER {
        bail!("only {AUR_HELPER} is bootstrapped from the AUR, not `{package}`");
    }
    let cache = aur_cache()?;
    let dir = cache.join(package);
    if fake {
        note(&format!("would build {package} from https://aur.archlinux.org/{package}.git"));
        return Ok(Vec::new());
    }
    fs::create_dir_all(&cache)?;
    let d = dir.to_string_lossy().to_string();
    clone_aur(package, &dir, note)?;
    run(
        &[
            "git".into(),
            "-C".into(),
            d.clone(),
            "checkout".into(),
            "--quiet".into(),
            "--detach".into(),
            AUR_HELPER_COMMIT.into(),
        ],
        false,
        &mut |_| {},
    )
    .context("the pinned AUR commit is gone; Bindle needs an update")?;
    let sum = file_sha256(&dir.join("PKGBUILD"))?;
    if sum != AUR_HELPER_PKGBUILD_SHA256 {
        bail!("{package}'s PKGBUILD doesn't match the pinned checksum (got {sum}); not building it");
    }
    let status = Command::new("makepkg").args(["--noconfirm", "--cleanbuild"]).current_dir(&dir).status()?;
    if !status.success() {
        bail!("makepkg failed for {package} (are base-devel and git installed?)");
    }
    let out = Command::new("makepkg").arg("--packagelist").current_dir(&dir).output()?;
    let files = package_files(&String::from_utf8_lossy(&out.stdout), package);
    if files.is_empty() {
        bail!("makepkg produced no package for {package}");
    }
    Ok(files)
}

pub(crate) fn aur_cache() -> Result<PathBuf> {
    Ok(env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .context("no cache directory")?
        .join("bindle/aur"))
}

/// Build `package` from the AUR without installing it; returns the package
/// files. paru builds a cloned PKGBUILD with `-B` and brings its dependencies
/// (AUR ones too); any other helper leaves it to makepkg.
pub(crate) fn build_package(
    helper: &str,
    package: &str,
    unattended: bool,
    root: Option<Elevated>,
    note: &mut dyn FnMut(&str),
) -> Result<Vec<String>> {
    if !valid_name(package) {
        bail!("invalid package name `{package}`");
    }
    let cache = aur_cache()?;
    let dir = cache.join(package);
    fs::create_dir_all(&cache)?;
    clone_aur(package, &dir, note)?;
    let built = if helper == "paru" {
        let mut argv: Vec<String> = vec!["paru".into(), "-B".into()];
        if unattended {
            argv.extend(["--noconfirm".into(), "--skipreview".into()]);
        }
        argv.push(dir.to_string_lossy().into_owned());
        run_aur(&argv, root, false, note).is_ok()
    } else {
        let mut cmd = Command::new("makepkg");
        cmd.args(["--syncdeps", "--needed", "--noconfirm"]).current_dir(&dir);
        cmd.status().with_context(|| format!("start the build of {package}"))?.success()
    };
    if !built {
        bail!("{package} could not be built from the AUR (its PKGBUILD: {})", dir.join("PKGBUILD").display());
    }
    built_files(package, &dir)
}

/// The package files `makepkg` built in `dir`, without `-debug` splits.
pub(crate) fn built_files(package: &str, dir: &Path) -> Result<Vec<String>> {
    let out = Command::new("makepkg").arg("--packagelist").current_dir(dir).output()?;
    let files = package_files(&String::from_utf8_lossy(&out.stdout), package);
    if files.is_empty() {
        bail!("the build of {package} produced no package");
    }
    Ok(files)
}

/// Where a package's AUR git history can be cloned from, in order: the AUR,
/// then Arch's GitHub copy of it (one branch per package), which carries the
/// same commits, so the pinned commit and PKGBUILD checksum still decide what
/// gets built.
fn aur_sources(package: &str) -> Vec<Vec<String>> {
    let aur = vec![format!("https://aur.archlinux.org/{package}.git")];
    let github = vec![
        "--branch".into(),
        package.to_string(),
        "--single-branch".into(),
        "https://github.com/archlinux/aur.git".into(),
    ];
    vec![aur.clone(), aur, github]
}

/// Clone with retries: the AUR often drops connections when it is busy.
pub(crate) fn clone_aur(package: &str, dir: &Path, note: &mut dyn FnMut(&str)) -> Result<()> {
    let sources = aur_sources(package);
    let mut last = None;
    for (i, src) in sources.iter().enumerate() {
        if i > 0 {
            let to = if i + 1 == sources.len() { "Arch's GitHub copy of the AUR" } else { "the AUR again" };
            note(&format!("couldn't download {package} from the AUR; trying {to}"));
            std::thread::sleep(std::time::Duration::from_secs(3 * i as u64));
        }
        let _ = fs::remove_dir_all(dir);
        let mut argv: Vec<String> = vec!["git".into(), "clone".into(), "--quiet".into()];
        argv.extend(src.iter().cloned());
        argv.push(dir.to_string_lossy().into_owned());
        match run(&argv, false, &mut |_| {}) {
            Ok(()) => return Ok(()),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("no source to clone {package} from"))).context(format!(
        "couldn't download {package} from the AUR or its GitHub copy; check the network and run Bindle again"
    ))
}

/// Built package files from `makepkg --packagelist`, without `-debug` splits.
fn package_files(list: &str, package: &str) -> Vec<String> {
    let debug = format!("{package}-debug-");
    list.lines()
        .filter(|l| Path::new(l).file_name().is_some_and(|n| !n.to_string_lossy().starts_with(&debug)))
        .filter(|l| Path::new(l).is_file())
        .map(String::from)
        .collect()
}

pub(super) fn file_sha256(path: &Path) -> Result<String> {
    let out = Command::new("sha256sum").arg("--").arg(path).output().context("run sha256sum")?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text.split_whitespace().next().unwrap_or_default().to_string())
}

/// Install AUR packages with the user's AUR helper; its pacman calls go
/// through `root` when the run has a root helper. `unattended`: no build-file
/// review and no questions.
pub fn install_aur(
    helper: &str,
    packages: &[String],
    unattended: bool,
    fake: bool,
    mut root: Option<Elevated>,
    note: &mut dyn FnMut(&str),
) -> Result<()> {
    if let Some(p) = packages.iter().find(|p| !valid_name(p)) {
        bail!("invalid package name `{p}`");
    }
    let base = aur_argv(helper, unattended);
    let mut run_one = |argv: &[String], note: &mut dyn FnMut(&str)| {
        let root = root.as_mut().map(|e| Elevated { helper: &mut *e.helper, exe: e.exe });
        run_aur(argv, root, fake, note)
    };
    install_aur_with(&base, packages, &mut run_one, note)
}

type RunFn<'a> = dyn FnMut(&[String], &mut dyn FnMut(&str)) -> Result<()> + 'a;

/// All the packages in one helper run first, so the helper orders AUR
/// dependencies among them. If that fails, each package gets its own run, so
/// one that cannot build or install does not keep the others out; the error
/// then names only the ones that failed. `--needed` makes every later run skip
/// what is already in, and each run gets one more try (the AUR drops
/// connections when busy).
fn install_aur_with(base: &[String], packages: &[String], run: &mut RunFn, note: &mut dyn FnMut(&str)) -> Result<()> {
    let argv = |pkgs: &[String]| {
        let mut a = base.to_vec();
        a.push("--".into());
        a.extend(pkgs.iter().cloned());
        a
    };
    let Err(e) = run(&argv(packages), note) else { return Ok(()) };
    if packages.len() < 2 {
        note(&format!("{e}; trying the AUR install once more"));
        std::thread::sleep(retry_pause());
        return run(&argv(packages), note);
    }
    note(&format!("{e}; installing the AUR packages one at a time"));
    let mut failed = Vec::new();
    for p in packages {
        let one = argv(std::slice::from_ref(p));
        if let Err(e) = run(&one, note) {
            note(&format!("{e}; trying {p} once more"));
            std::thread::sleep(retry_pause());
            if run(&one, note).is_err() {
                failed.push(p.as_str());
            }
        }
    }
    match failed.as_slice() {
        [] => Ok(()),
        f if f.len() == packages.len() => bail!("no AUR package could be installed: {}", f.join(", ")),
        f => Err(AurLeftOut { packages: f.iter().map(|p| p.to_string()).collect(), kept: Vec::new() }.into()),
    }
}

/// Some of an AUR step's packages are in and these are not: a frontend can carry on
/// with the rest of the setup (`bindle_core::plan::without_packages`).
#[derive(Debug)]
pub struct AurLeftOut {
    pub packages: Vec<String>,
    /// Installed packages they were to replace: nothing was removed.
    pub kept: Vec<String>,
}

impl std::fmt::Display for AurLeftOut {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let names = self.packages.join(", ");
        if self.kept.is_empty() {
            return write!(f, "these AUR packages could not be installed: {names} (the others are in)");
        }
        write!(f, "these AUR packages could not be built: {names}; {} was not removed", self.kept.join(", "))
    }
}

impl std::error::Error for AurLeftOut {}

fn retry_pause() -> std::time::Duration {
    std::time::Duration::from_secs(if cfg!(test) { 0 } else { 5 })
}

fn aur_argv(helper: &str, unattended: bool) -> Vec<String> {
    let args: &[&str] = match (helper, unattended) {
        ("yay", true) => &["yay", "-S", "--needed", "--noconfirm", "--answerdiff", "None", "--answerclean", "None"],
        ("yay", false) => &["yay", "-S", "--needed"],
        (_, true) => &["paru", "-S", "--needed", "--noconfirm", "--skipreview", "--useask"],
        (_, false) => &["paru", "-S", "--needed"],
    };
    args.iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_exit_codes_are_reported_not_failed() {
        let manual = BTreeMap::from([("3".to_string(), "add the stub".to_string())]);
        assert_eq!(exit_outcome("x", true, Some(0), &manual, "").unwrap(), None);
        assert_eq!(exit_outcome("x", false, Some(3), &manual, "").unwrap().as_deref(), Some("add the stub"));
        let e = exit_outcome("uqctl setup", false, Some(1), &manual, "exit status: 1").unwrap_err();
        assert!(e.to_string().contains("`uqctl setup` failed"));
        assert!(exit_outcome("x", false, None, &manual, "signal 9").is_err());
    }

    #[test]
    fn debug_packages_are_not_installed() {
        let dir = crate::sys::test_dir("aur-list");
        let main = dir.join("paru-bin-2.2.0-1-x86_64.pkg.tar.zst");
        let debug = dir.join("paru-bin-debug-2.2.0-1-x86_64.pkg.tar.zst");
        fs::write(&main, "").unwrap();
        fs::write(&debug, "").unwrap();
        let list = format!("{}\n{}\n{}/missing.pkg.tar.zst\n", main.display(), debug.display(), dir.display());
        assert_eq!(package_files(&list, "paru-bin"), [main.to_string_lossy()]);
    }

    #[test]
    fn interactive_runs_review_pkgbuilds() {
        assert!(!aur_argv("paru", false).iter().any(|a| a == "--skipreview" || a == "--noconfirm"));
        assert!(aur_argv("paru", true).contains(&"--skipreview".to_string()));
        assert!(!aur_argv("yay", false).iter().any(|a| a == "--answerdiff"));
    }

    #[test]
    fn aur_clone_falls_back_to_the_github_copy() {
        let s = aur_sources("paru-bin");
        assert_eq!(s.len(), 3);
        assert_eq!(s[0], ["https://aur.archlinux.org/paru-bin.git"]);
        assert_eq!(s[1], s[0]);
        assert_eq!(s[2], ["--branch", "paru-bin", "--single-branch", "https://github.com/archlinux/aur.git"]);
    }

    #[test]
    fn only_the_pinned_helper_is_bootstrapped() {
        assert!(build_aur("evil-bin", true, &mut |_| {}).is_err());
        assert!(build_aur(AUR_HELPER, true, &mut |_| {}).is_ok());
        assert_eq!(AUR_HELPER_COMMIT.len(), 40);
        assert_eq!(AUR_HELPER_PKGBUILD_SHA256.len(), 64);
    }

    #[test]
    fn one_failing_aur_package_does_not_keep_the_others_out() {
        let base = vec!["paru".to_string(), "-S".into()];
        let pkgs: Vec<String> = ["emobie", "av-morning-star", "romforge-bin"].map(String::from).into();
        let mut calls = Vec::new();
        let mut run = |argv: &[String], _: &mut dyn FnMut(&str)| {
            calls.push(argv[3..].join(" "));
            if argv.iter().any(|a| a == "emobie") { bail!("exit 1") } else { Ok(()) }
        };
        let e = install_aur_with(&base, &pkgs, &mut run, &mut |_| {}).unwrap_err().to_string();
        assert!(e.contains("emobie") && !e.contains("romforge-bin"), "{e}");
        assert_eq!(
            calls,
            ["emobie av-morning-star romforge-bin", "emobie", "emobie", "av-morning-star", "romforge-bin"]
        );
    }

    #[test]
    fn a_batch_that_installs_runs_once() {
        let pkgs = vec!["a".to_string(), "b".into()];
        let mut n = 0;
        let mut run = |_: &[String], _: &mut dyn FnMut(&str)| {
            n += 1;
            Ok(())
        };
        install_aur_with(&["paru".into()], &pkgs, &mut run, &mut |_| {}).unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn a_single_package_is_retried_once() {
        let mut n = 0;
        let mut run = |_: &[String], _: &mut dyn FnMut(&str)| {
            n += 1;
            if n == 1 { bail!("busy") } else { Ok(()) }
        };
        install_aur_with(&["paru".into()], &["a".into()], &mut run, &mut |_| {}).unwrap();
        assert_eq!(n, 2);
    }
}
