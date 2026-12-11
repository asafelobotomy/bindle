//! Look at the system without changing it: what can be updated, what the
//! news says, what is left over. Runs as the user; nothing here needs root.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::SystemTime;

use bindle_core::Catalog;
use bindle_core::catalog::ReleaseAsset;
use serde::Serialize;

use crate::news::{self, NewsItem};
use crate::parse::{self, Update};
use crate::prefs::Prefs;
use crate::releases::{self, Newer};
use crate::selfupdate::SelfState;
use crate::setup::Setup;
use crate::stage::Stage;
use crate::system::{Dkms, Kernel, Mount, Pin, Power, Rebuild};

#[path = "probe_gather.rs"]
mod gather_all;
#[path = "probe_system.rs"]
mod look;
pub use gather_all::gather;

/// A list, or why it couldn't be made.
pub type Listed<T> = Result<Vec<T>, String>;

#[derive(Debug, Clone, Serialize)]
pub struct Probe {
    /// Days since 1970-01-01.
    pub today: i64,
    /// This Bindle and its latest release.
    pub bindle: SelfState,
    /// Free space on `/`, `/boot` and the EFI partition.
    pub mounts: Vec<Mount>,
    /// None: no battery (a desktop).
    pub power: Option<Power>,
    /// uq-hyprland-pin's range, when it is installed.
    pub pin: Option<Pin>,
    pub pacman: Listed<Update>,
    /// `paru` or `yay`, when installed.
    pub aur_helper: Option<String>,
    pub aur: Listed<Update>,
    /// No AUR helper, but makepkg: `aur` was checked against the AUR's own
    /// list, and bindleUP builds the updates itself.
    pub aur_native: bool,
    /// The AUR updates' partner versions (`compat`).
    pub aur_compat: crate::compat::Facts,
    /// None: Flatpak isn't installed.
    pub flatpak: Option<Listed<String>>,
    /// None: no app installed in one of uQ's boxes (or no bindaru); else what can be updated
    /// there (`bindaru box updates`).
    pub boxes: Option<Listed<String>>,
    /// None: fwupd isn't installed.
    pub firmware: Option<Listed<String>>,
    /// Age in days of fwupd's firmware list (after any refresh).
    pub firmware_age: Option<i64>,
    pub reflector: bool,
    pub mirrorlist_age_days: Option<i64>,
    /// The whole feed; the plan picks what is new.
    pub news: Listed<NewsItem>,
    /// Day of the last `pacman -Syu`, from pacman.log.
    pub last_upgrade: Option<i64>,
    /// Installed apps with a newer pin, and where each came from.
    pub releases: Vec<Newer>,
    /// AppImages Bindle installed before its apps moved to the AUR, now left over.
    pub leftovers: Vec<crate::leftovers::Leftover>,
    pub after: After,
    /// snapper has a config for `/`.
    pub snapper_root: bool,
    /// snap-pac already snapshots around every pacman run.
    pub snap_pac: bool,
}

/// What is looked at again once the upgrades ran.
#[derive(Debug, Clone, Default, Serialize)]
pub struct After {
    pub pacfiles: Vec<String>,
    pub orphans: Vec<String>,
    pub running_kernel: String,
    /// `/usr/lib/modules/<running kernel>` still exists (a kernel upgrade
    /// removes it, which is how a pending reboot shows).
    pub kernel_modules_present: bool,
    /// Installed kernels (/usr/lib/modules with a `pkgbase`).
    pub kernels: Vec<Kernel>,
    /// Kernel versions in /usr/lib/modules that no package owns (a copy
    /// kept by kernel-modules-hook for the running kernel): not installed.
    pub unowned_kernels: Vec<String>,
    /// The kernel inside each unified kernel image on the EFI partition;
    /// None when it can't be read (often root-only).
    pub ukis: Option<Vec<bindle_core::uki::Uki>>,
    /// A mkinitcpio preset writes a unified kernel image (`<preset>_uki=`):
    /// the system boots UKIs, and /boot has no initramfs-*.img.
    pub uki_presets: bool,
    /// `dkms status`; empty without DKMS.
    pub dkms: Vec<Dkms>,
    /// The files in /boot; None when /boot can't be read (often root-only).
    pub boot: Option<Vec<String>>,
    /// Failed system and user units.
    pub failed: Vec<String>,
    /// `checkrebuild`; None when rebuild-detector isn't installed.
    pub rebuild: Option<Vec<Rebuild>>,
    /// Packages a rebuild didn't clear, at that version (`rebuild_state`).
    pub rebuild_stuck: crate::rebuild_state::Stuck,
    pub aur_helper: Option<String>,
    pub uq: bool,
    /// greetd (uQ's login screen) is the display manager.
    pub greeter: bool,
    pub setup: Setup,
    /// Checks that failed, by the stage they feed: shown as "couldn't
    /// check", so a failure never reads as "nothing to do".
    pub unchecked: Vec<(Stage, String)>,
}

impl Default for Probe {
    /// Everything up to date and nothing installed: a base for tests.
    fn default() -> Self {
        Probe {
            today: 0,
            bindle: SelfState::default(),
            mounts: vec![],
            power: None,
            pin: None,
            pacman: Ok(vec![]),
            aur_helper: None,
            aur: Ok(vec![]),
            aur_native: false,
            aur_compat: Default::default(),
            flatpak: None,
            boxes: None,
            firmware: None,
            firmware_age: None,
            reflector: false,
            mirrorlist_age_days: None,
            news: Ok(vec![]),
            last_upgrade: None,
            releases: vec![],
            leftovers: vec![],
            after: After { kernel_modules_present: true, ..Default::default() },
            snapper_root: false,
            snap_pac: false,
        }
    }
}

/// Exit code, stdout, stderr; an error when it can't start.
pub(crate) fn capture(argv: &[&str]) -> Result<(i32, String, String), String> {
    let (prog, args) = argv.split_first().ok_or("empty command")?;
    let out =
        Command::new(prog).args(args).stdin(Stdio::null()).output().map_err(|e| format!("can't run {prog}: {e}"))?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    Ok((out.status.code().unwrap_or(-1), text(&out.stdout), text(&out.stderr)))
}

pub fn on_path(prog: &str) -> bool {
    bindle_core::uq_fs::on_path(prog)
}

pub(crate) fn first_line(s: &str) -> String {
    s.lines().find(|l| !l.trim().is_empty()).unwrap_or("no output").trim().to_string()
}

pub fn today() -> i64 {
    let secs = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    (secs / 86_400) as i64
}

/// `checkrebuild` now, with versions; None without rebuild-detector.
pub fn rebuild_now() -> Option<Vec<Rebuild>> {
    look::rebuild()
}

/// Leftovers and the kernel, looked at before and again after upgrading
/// (the slower looks side by side).
pub fn after() -> After {
    use gather_all::{join, on};
    let running = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim().to_string();
    let mut unchecked = vec![];
    let (pacfiles, orphans, rebuild, dkms, failed) = std::thread::scope(|s| {
        let orphans = on(s, true, || pacman_list(&["pacman", "-Qdtq"]));
        let rebuild = on(s, true, look::rebuild);
        let dkms = on(s, true, look::dkms);
        let failed = on(s, true, look::failed);
        (pacfiles(), join(orphans), join(rebuild), join(dkms), join(failed))
    });
    let pacfiles = pacfiles.unwrap_or_else(|e| {
        unchecked.push((Stage::Pacfiles, e));
        vec![]
    });
    let orphans = orphans.unwrap_or_else(|| Err("not checked".into())).unwrap_or_else(|e| {
        unchecked.push((Stage::Orphans, e));
        vec![]
    });
    if running.is_empty() {
        unchecked.push((Stage::Reboot, "couldn't read the running kernel (/proc/sys/kernel/osrelease)".into()));
    }
    After {
        unchecked,
        pacfiles,
        orphans,
        kernel_modules_present: running.is_empty() || Path::new("/usr/lib/modules").join(&running).is_dir(),
        running_kernel: running,
        kernels: look::kernels(),
        unowned_kernels: look::unowned_kernels(),
        ukis: bindle_core::uki::scan(Path::new("/")),
        uki_presets: crate::system::uki_presets(Path::new("/etc/mkinitcpio.d")),
        dkms: dkms.unwrap_or_default(),
        boot: look::boot(),
        failed: failed.unwrap_or_default(),
        rebuild: rebuild.flatten(),
        rebuild_stuck: crate::rebuild_state::load(),
        aur_helper: ["paru", "yay"].into_iter().find(|h| on_path(h)).map(String::from),
        uq: on_path("uqctl"),
        greeter: look::greeter(),
        setup: crate::setup::look(),
    }
}

fn arch_news() -> Listed<NewsItem> {
    let argv = ["curl", "-fsSL", "--max-time", "20", "--proto", "=https", "--tlsv1.2", news::FEED];
    match capture(&argv)? {
        (0, xml, _) => Ok(news::parse(&xml)),
        (_, _, err) => Err(first_line(&err)),
    }
}

/// `checkupdates` (pacman-contrib) syncs a private copy of the databases,
/// so it needs no root and leaves pacman's own alone. Exit 2: none.
fn pacman_updates() -> Listed<Update> {
    if !on_path("checkupdates") {
        return Err("pacman-contrib isn't installed (it has checkupdates)".into());
    }
    match capture(&["checkupdates"])? {
        (0, out, _) => Ok(parse::updates(&out)),
        (2, _, _) => Ok(vec![]),
        (_, _, err) => Err(first_line(&err)),
    }
}

fn aur_updates(helper: &str) -> Listed<Update> {
    match capture(&[helper, "-Qua"])? {
        (0, out, _) => Ok(parse::updates(&out)),
        // Both exit 1 when there is nothing to update.
        (1, out, err) if out.trim().is_empty() && !err.to_lowercase().contains("error") => Ok(vec![]),
        (_, _, err) => Err(first_line(&err)),
    }
}

fn flatpak_updates() -> Listed<String> {
    match capture(&["flatpak", "remote-ls", "--updates", "--columns=application"])? {
        (0, out, _) => Ok(parse::flatpak_apps(&out)),
        (_, _, err) => Err(first_line(&err)),
    }
}

/// None when there are no boxes of uQ's to update.
fn box_updates() -> Option<Listed<String>> {
    match capture(&["bindaru", "--json", "box", "updates"]) {
        Ok((0, out, _)) => parse::box_updates(&out).transpose(),
        // A bindaru from before 0.1.24 (often the one this run updates): it
        // has no boxes to update.
        Ok((_, _, err)) if parse::old_bindaru(&err) => None,
        Ok((_, _, err)) => Some(Err(first_line(&err))),
        Err(e) => Some(Err(e)),
    }
}

fn firmware_updates() -> Listed<String> {
    match capture(&["fwupdmgr", "get-updates", "--json"])? {
        (0, out, _) => parse::firmware(&out),
        // 2: nothing to do.
        (2, _, _) => Ok(vec![]),
        (_, out, err) => Err(first_line(if err.trim().is_empty() { &out } else { &err })),
    }
}

fn age_days(path: &Path) -> Option<i64> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    Some(SystemTime::now().duration_since(modified).map_or(0, |d| d.as_secs() / 86_400) as i64)
}

/// `pacman -Q`: every installed package's version; empty when it fails.
pub fn installed_versions() -> BTreeMap<String, String> {
    capture(&["pacman", "-Q"])
        .map(|(_, out, _)| {
            out.lines().filter_map(|l| l.split_once(' ')).map(|(n, v)| (n.to_string(), v.to_string())).collect()
        })
        .unwrap_or_default()
}

/// `pacman -Q…q`: exit 1 with no output means none, anything else failing
/// is an error.
fn pacman_list(argv: &[&str]) -> Result<Vec<String>, String> {
    match capture(argv)? {
        (0, out, _) => Ok(out.lines().map(String::from).collect()),
        (1, out, _) if out.trim().is_empty() => Ok(vec![]),
        (code, _, err) => Err(format!("{} failed ({code}): {}", argv.join(" "), first_line(&err))),
    }
}

/// Newer pins, and why the check was incomplete (pacman's list of foreign
/// packages tells Bindle's own installs from the AUR's).
fn release_updates(catalog: &Catalog, installed: &BTreeMap<String, String>) -> (Vec<Newer>, Option<String>) {
    let home = env::var_os("HOME").map(std::path::PathBuf::from);
    let at_least = |a: &str, b: &str| {
        capture(&["vercmp", a, b]).is_ok_and(|(_, out, _)| out.trim().parse::<i32>().is_ok_and(|c| c >= 0))
    };
    let entry = |a: &ReleaseAsset| {
        let home = home.as_ref()?;
        fs::read_to_string(home.join(a.desktop_entry().trim_start_matches("~/"))).ok()
    };
    let (foreign, problem): (BTreeSet<String>, _) = match pacman_list(&["pacman", "-Qmq"]) {
        Ok(l) => (l.into_iter().collect(), None),
        // Unknown: nothing counts as foreign, so a foreign copy could look
        // like Bindle's. Skip these updates rather than guess.
        Err(e) => return (vec![], Some(format!("{e}; Bindle apps not checked"))),
    };
    let recorded: BTreeSet<String> = bindle_run::snapshot::list(Path::new("/"))
        .into_iter()
        .flat_map(|m| m.releases.into_iter().chain(m.packages))
        .collect();
    let source = |n: &str| releases::classify(n, &foreign, &recorded);
    (releases::newer(&releases::pinned(catalog), &|n| installed.get(n).cloned(), &at_least, &source, &entry), problem)
}

/// Bindle's old AppImage launchers in `~/.local/share/applications` that a
/// package replaced or whose AppImage is gone ([`crate::leftovers`]).
pub(crate) fn appimage_leftovers(catalog: &Catalog) -> Vec<crate::leftovers::Leftover> {
    let Some(home) = env::var_os("HOME").map(std::path::PathBuf::from) else {
        return vec![];
    };
    let Ok(dir) = fs::read_dir(home.join(".local/share/applications")) else {
        return vec![];
    };
    let entries: Vec<crate::leftovers::Entry> = dir
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("bindle-") && n.ends_with(".desktop"))
        })
        .filter_map(|p| {
            Some(crate::leftovers::Entry { text: fs::read_to_string(&p).ok()?, path: p.to_str()?.to_string() })
        })
        .collect();
    let pinned = releases::pinned(catalog)
        .into_iter()
        .filter(|a| a.kind() == Some(bindle_core::catalog::AssetKind::AppImage))
        .map(|a| a.name)
        .collect();
    let packaged = |n: &str| Path::new("/usr/bin").join(n).is_file();
    crate::leftovers::find(&entries, &home.to_string_lossy(), &pinned, &|p| Path::new(p).is_file(), &packaged)
}

/// `.pacnew` and `.pacsave` files: pacdiff knows where to look (from
/// pacman's database); without it, a search of /etc.
fn pacfiles() -> Result<Vec<String>, String> {
    let found = if on_path("pacdiff") {
        capture(&["pacdiff", "--output"])
    } else {
        capture(&["find", "/etc", "(", "-name", "*.pacnew", "-o", "-name", "*.pacsave", ")", "-print"])
    };
    // find reports unreadable root-only folders and exits 1: keep what it found.
    let mut files: Vec<String> =
        found?.1.lines().map(str::trim).filter(|l| l.starts_with('/')).map(String::from).collect();
    files.sort();
    files.dedup();
    Ok(files)
}
