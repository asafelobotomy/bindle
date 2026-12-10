//! What of a command's output bindleUP shows. pacman, paru, makepkg and
//! mkinitcpio narrate every step; a run shows what matters (warnings,
//! errors, what was built) and keeps the rest out of sight. On a terminal
//! the step in progress shows on one line that is rewritten
//! ([`Line::Status`]). Every line still goes to the log file.

/// How to show one line of output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// Keep it: a warning, an error, or something the tools say once.
    Show(String),
    /// What is happening now (upgrading glibc, building kyko): worth a
    /// glance, not a line of its own.
    Status(String),
    /// Narration: the log file has it.
    Hide,
}

/// Sorts a command's lines; remembers whether it is inside pacman's or
/// paru's package table (the stage's own list already names them).
#[derive(Debug, Default)]
pub struct Tidy {
    table: bool,
    /// Inside pacman's "Optional dependencies for …" list.
    optdeps: bool,
    /// Inside makepkg's build(), package() and the rest: a compiler's
    /// output passes by on the status line; only errors stay.
    building: bool,
    /// After pacman's "upgrading foo...": the package's install script talks
    /// (enable this service, run that). Bindle's setup does what matters.
    script: bool,
    /// Inside apt's list of package names (a box's update).
    apt_list: bool,
}

/// pacman's, paru's and makepkg's steps that say nothing a reader needs.
const STEPS: &[&str] = &[
    ":: Synchronizing package databases",
    ":: Starting full system upgrade",
    ":: Resolving dependencies",
    ":: Calculating conflicts",
    ":: Calculating inner conflicts",
    ":: Downloading PKGBUILDs",
    ":: Looking for devel upgrades",
    ":: Proceed with installation?",
    ":: Retrieving packages",
    ":: Processing package changes",
    ":: Running pre-transaction hooks",
    ":: Running post-transaction hooks",
    ":: Checking for conflicts",
    "resolving dependencies",
    "looking for conflicting packages",
    "loading packages",
    "checking keyring",
    "checking package integrity",
    "loading package files",
    "checking for file conflicts",
    "checking available disk space",
    "fetching devel info",
    "there is nothing to do",
    "checking dependencies",
    ":: Do you want to remove these packages?",
    ":: packages not in the AUR:",
    "Total Download Size:",
    "Total Installed Size:",
    "Total Removed Size:",
    "Net Upgrade Size:",
    // Hook output: the Rebuilds stage and snapper's own lines say it better.
    "snapper snapshots skipped",
    // systemctl in a chroot (a fresh install's first update).
    "Skipped: Current root is not booted",
    "Failed to check for chroot() environment",
    "Running in chroot, ignoring",
    "Generating locales",
    "Generation complete",
    // makepkg's narration.
    "==> WARNING: Using existing $srcdir/ tree",
    "==> WARNING: Skipping dependency checks",
    ":: Generating .SRCINFO",
    "PKGBUILDs up to date",
    // Flatpak.
    "Nothing to update",
    "Nothing unused to uninstall",
    "These runtimes in installation",
    // Bindle's What's new: the steps are listed again as they run ("[1/8] …").
    "Steps (",
    // A packaging lint for the recipe's author, followed by bare file paths.
    "==> WARNING: Package contains reference to $srcdir",
    "==> Retrieving sources",
    "==> Validating source",
    "==> Checking runtime dependencies",
    "==> Checking buildtime dependencies",
    "==> Removing existing $srcdir/",
    "==> Extracting sources",
    "==> Sources are ready",
    "==> Entering fakeroot environment",
    "==> Leaving fakeroot environment",
    "==> Starting package()",
    "==> Starting build()",
    "==> Starting prepare()",
    "==> Starting check()",
    "==> Tidying install",
    "==> Checking for packaging issues",
    "==> Creating package",
    "==> Cleaning up",
    "==> Finished making:",
    // mkinitcpio's.
    "==> Using default configuration file",
    "==> Using drop-in configuration file",
    "==> Using configuration file",
    "==> Generating module dependencies",
    "==> Creating zstd-compressed initcpio image",
    "==> Creating gzip-compressed initcpio image",
    "==> Initcpio image generation successful",
    "==> Unified kernel image generation successful",
];

/// makepkg is back (or the build failed: its error is shown).
const BUILD_ENDS: &[&str] =
    &["==> Tidying install", "==> Finished making", "==> ERROR", "==> Leaving fakeroot", "==> Making package"];

/// Steps that are worth a glance while they last: their own words, shortened.
const NOW: &[(&str, &str)] = &[
    ("==> Making package: ", "building "),
    ("==> Building image from preset: ", "boot image: "),
    ("==> Starting build: ", "boot image for "),
    ("==> Creating unified kernel image: ", "unified kernel image "),
    ("-> Downloading ", "downloading "),
    ("Updating runtime/", "Flatpak: updating "),
    ("Updating app/", "Flatpak: updating "),
    ("wrote ", "wrote "),
    ("downloading the prebuilt ", "downloading the prebuilt "),
    ("upgrading ", "upgrading "),
    ("installing ", "installing "),
    ("reinstalling ", "reinstalling "),
    ("downgrading ", "downgrading "),
    ("removing ", "removing "),
];

impl Tidy {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sort(&mut self, raw: &str) -> Line {
        // A progress bar redraws itself with \r: only its last state counts.
        let line = raw.rsplit('\r').next().unwrap_or(raw).trim_end();
        let t = line.trim_start();
        if t.is_empty() {
            return Line::Hide;
        }
        if t.starts_with("==> Starting ") && t.contains("()") {
            self.building = true;
            return Line::Hide;
        }
        if self.building {
            if !BUILD_ENDS.iter().any(|b| t.starts_with(b)) {
                let l = t.to_ascii_lowercase();
                return if l.starts_with("error") || l.contains(" error:") || l.contains("error[") {
                    Line::Show(t.to_string())
                } else {
                    Line::Status(t.to_string())
                };
            }
            self.building = false;
        }
        if self.apt_list {
            if !tidy_box::list_end(t) {
                return Line::Hide;
            }
            self.apt_list = false;
        }
        if tidy_box::list_head(t) {
            self.apt_list = true;
            return Line::Hide;
        }
        if let Some(l) = tidy_box::sort(t) {
            return l;
        }
        if self.table {
            // The table ends where its totals (or pacman's next step) start.
            if !(t.starts_with("Total ") || t.starts_with("Net ") || t.starts_with("::")) {
                return Line::Hide;
            }
            self.table = false;
        }
        if self.optdeps {
            // "    python-pip: to use as the installer [installed]"
            if t.split_once(": ").is_some_and(|(name, _)| !name.contains(' ')) {
                return Line::Hide;
            }
            self.optdeps = false;
        }
        if t.starts_with("Optional dependencies for ") || t.starts_with("New optional dependencies for ") {
            self.optdeps = true;
            return Line::Hide;
        }
        // Before the steps below: pacman's next step ends an install script's say.
        if PACKAGE_STEPS.iter().any(|p| t.starts_with(p)) && t.ends_with("...") {
            self.script = true;
        } else if t.starts_with(":: Running post-transaction hooks") || t.starts_with('(') {
            self.script = false;
        } else if self.script && !speaks_up(t) {
            return Line::Status(t.to_string());
        }
        if is_table_head(t) {
            // pacman's one-line form ("Packages (2) foo-1 bar-2") is over at once.
            self.table = t.contains(" Version");
            return Line::Hide;
        }
        if progress(t) || STEPS.iter().any(|s| t.starts_with(s)) || passed(t) || rebuild_listing(line) || chatter(t) {
            return Line::Hide;
        }
        if let Some(what) = t.strip_prefix("* ") {
            // A Python build's steps.
            return Line::Status(what.trim_end_matches("...").to_string());
        }
        if let Some(what) = t.strip_suffix(" downloading...") {
            return Line::Status(format!("downloading {what}"));
        }
        if let Some(rest) = t.strip_prefix('(')
            && let Some((count, what)) = rest.split_once(") ")
            && count.contains('/')
        {
            // A hook or paru's "(1/3) downloading: foo".
            return Line::Status(what.trim_end_matches("...").to_string());
        }
        for (head, say) in NOW {
            if let Some(rest) = t.strip_prefix(head) {
                return Line::Status(format!("{say}{}", rest.trim_end_matches("...").trim_end_matches(" with bsdtar")));
            }
        }
        // The rest of makepkg's and mkinitcpio's steps, unless they warn.
        if (t.starts_with("==> ") || t.starts_with("-> ")) && !warns(t) {
            return Line::Hide;
        }
        Line::Show(t.to_string())
    }
}

/// pacman's step per package; its install script may print after it.
const PACKAGE_STEPS: &[&str] = &["upgrading ", "installing ", "reinstalling ", "downgrading "];

/// An install script's line worth keeping: a warning, an error, or pacman's ":: " notice.
fn speaks_up(t: &str) -> bool {
    t.starts_with(":: ") || warns(t)
}

fn warns(t: &str) -> bool {
    let l = t.to_ascii_lowercase();
    l.contains("error") || l.contains("warning") || l.contains("fail")
}

/// pacman's and paru's table of what is about to change.
fn is_table_head(t: &str) -> bool {
    ["Package (", "Packages (", "Aur (", "Repo (", "Repo Make (", "Aur Make (", "Pkgbuilds ("]
        .iter()
        .any(|h| t.strip_prefix(h).and_then(|r| r.split_once(')')).is_some_and(|(n, _)| n.parse::<u32>().is_ok()))
}

/// curl's progress (its header, or a row of numbers).
fn progress(t: &str) -> bool {
    t.starts_with("% Total")
        || t.starts_with("Dload")
        || (t.chars().any(|c| c.is_ascii_digit()) && t.chars().all(|c| c.is_ascii_digit() || " .:-%kMGTB".contains(c)))
}

/// Lines that end the same way every time and say nothing new.
fn chatter(t: &str) -> bool {
    t.ends_with(": parsing pkg list...")
        || t.ends_with("... done")
        || t.contains(": install reason has been set to ")
        || (t.starts_with(":: ") && t.contains(" optionally requires "))
        || t.starts_with("Successfully built ")
        || (t.starts_with(":: ") && t.contains(" are in conflict. Remove "))
        // A shell's trace (an install hook's `set -x`), or a module the selection pulls in.
        || t.starts_with("+ ")
        || t.starts_with("++ ")
        || t.ends_with(" modules selected")
        || t.starts_with("Modules: ")
        || whats_new_step(t)
        // A bare path: the pacnew hook's list (the Config files stage names them), or
        // the files makepkg's lint found.
        || (t.contains('/') && !t.contains(' ') && !t.contains(':'))
}

/// What's new's list of steps ("3. [root] …"), shown again as each runs.
fn whats_new_step(t: &str) -> bool {
    t.split_once(". [").is_some_and(|(n, rest)| {
        !n.is_empty()
            && n.chars().all(|c| c.is_ascii_digit())
            && (rest.starts_with("root]") || rest.starts_with("user]"))
    })
}

/// makepkg's checksum lines that passed.
fn passed(t: &str) -> bool {
    t.ends_with(" ... Passed") || t.ends_with(" ... Skipped")
}

/// rebuild-detector's pacman hook: "foreign\tpkg". The Rebuilds stage reads it itself.
fn rebuild_listing(line: &str) -> bool {
    line.split_once('\t')
        .is_some_and(|(k, v)| matches!(k.trim(), "foreign" | "core" | "extra" | "multilib") && !v.contains(' '))
}

#[path = "tidy_box.rs"]
mod tidy_box;

#[cfg(test)]
#[path = "tidy_tests.rs"]
mod tests;
