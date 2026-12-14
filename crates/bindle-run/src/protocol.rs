//! JSON-lines protocol between the user-side orchestrator and the root helper.

use bindle_core::Step;
use serde::{Deserialize, Serialize};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum Request {
    /// Record everything this apply is about to touch.
    Snapshot {
        plan: Box<SnapshotPlan>,
    },
    /// Execute one privileged plan step.
    Run {
        step: Step,
    },
    /// `pacman -U` package files built as the user (AUR bootstrap).
    InstallFiles {
        paths: Vec<String>,
    },
    /// Run a command as root on the user's terminal (by path), so it can
    /// ask its own questions; output goes there, not to the protocol.
    Interactive {
        argv: Vec<String>,
        tty: String,
    },
    /// The names of the files in /boot, one `Output` each (often root-only).
    BootFiles,
    /// The unified kernel images on the EFI partition, one `Output` each:
    /// `<path>\t<kernel version>` (the partition is often root-only).
    BootImages,
    /// Replace Bindle's own programs with a verified release (bindleup).
    InstallBindle {
        files: Vec<BindleFile>,
    },
    /// Put back the files recorded in a snapshot and disable its units.
    /// Files changed since the apply wrote them are kept, unless `force`.
    Restore {
        id: String,
        #[serde(default)]
        force: bool,
    },
    /// snapper's snapshots of the root config, as JSON (one `Output` per line).
    Snapshots,
    /// Take a snapper snapshot of the system now; its number is one `Output`.
    CreateSnapshot {
        description: String,
    },
    /// Delete snapper snapshots (never 0, the running system).
    DeleteSnapshots {
        numbers: Vec<u32>,
    },
    /// snapper's root config settings that can be changed, as JSON (one `Output`).
    SnapperSettings,
    /// Change one of those settings (checked by `snapper_config::check`).
    SetSnapperSetting {
        key: String,
        value: String,
    },
    /// Make a snapper snapshot the system from the next start (the helper
    /// works out how from the mount table).
    Rollback {
        number: u32,
    },
    /// Rebase: put changed config files back to their package's version,
    /// keeping each changed copy under /var/lib/bindle/rebase/<id>/.
    ResetConfig {
        id: String,
        files: Vec<ConfigFile>,
    },
    /// Factory Restore: the next start, once, opens the Arch ISO at `iso`
    /// (checked against `sig`) from this disk, with Bindle's installer.
    PrepareRestore {
        iso: String,
        sig: String,
        /// The release's static Bindle, for an installer whose glibc is
        /// older than this Bindle's (see [`LiveBindle`]).
        #[serde(default)]
        bindle: Option<LiveBindle>,
    },
    /// Keep a checked copy of the Arch ISO on this computer, for Factory
    /// Restore without the network and (Btrfs with snapper) the boot menu's
    /// "Roll back the system".
    KeepImage {
        iso: String,
        sig: String,
        #[serde(default)]
        bindle: Option<LiveBindle>,
    },
    /// Take Factory Restore's boot entry away (the image too, unless kept).
    CancelRestore {
        keep_image: bool,
    },
    /// A line for the log from the user side: steps that run as the user
    /// (AUR builds, release downloads, user commands) and how they ended.
    Log {
        line: String,
    },
    /// The apply that took this snapshot finished every step.
    Complete {
        id: String,
    },
    /// bindleUP: snapper's "pre" snapshot for the whole run, with snap-pac's
    /// own snapshots paused until `RunSnapshotPost` (or the session's end).
    RunSnapshotPre,
    /// The matching "post"; nothing without a "pre".
    RunSnapshotPost,
    Quit,
}

/// A package's config file, for `ResetConfig`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConfigFile {
    pub package: String,
    pub path: String,
}

/// This version's static Bindle (`bindle-x86_64`, the release's own build,
/// downloaded by the user) and the sha256 its signed SHA256SUMS lists: what
/// Factory Restore runs in the installer when this computer's Bindle needs a
/// newer glibc than the installer has.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LiveBindle {
    pub src: String,
    pub sha256: String,
}

/// A downloaded release file (owned by the user), where it goes, and the
/// sha256 the signed SHA256SUMS lists for it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BindleFile {
    pub src: String,
    pub dest: String,
    pub sha256: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Event {
    Hello { version: String },
    Output { line: String },
    Snapshot { id: String },
    Done,
    Failed { error: String },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SnapshotPlan {
    pub label: String,
    pub user: String,
    pub files: Vec<String>,
    pub units: Vec<String>,
    pub packages: Vec<String>,
    pub aur: Vec<String>,
    #[serde(default)]
    pub manual: Vec<String>,
    /// Packages installed from Bindle's pinned releases (also in `packages`):
    /// bindleup updates these from their releases.
    #[serde(default)]
    pub releases: Vec<String>,
    /// The Bindle making this apply, what each of its modules puts on the
    /// system, and the modules it retires (for "What's new").
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub record: std::collections::BTreeMap<String, bindle_core::plan::content::Content>,
    #[serde(default)]
    pub forget: Vec<String>,
    /// Directories the apply creates (mount points); undo removes the ones
    /// that didn't exist, once they are empty.
    #[serde(default)]
    pub dirs: Vec<String>,
}
