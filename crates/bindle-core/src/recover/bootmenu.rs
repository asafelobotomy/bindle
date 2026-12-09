//! The boot menu's "Start an earlier snapshot" entries: when the system
//! won't start, pick a snapper snapshot from the boot menu and the system as
//! it was then starts, its changes kept in memory (an overlay the
//! initramfs sets up, `catalog/files/bindle-snapshot-root.sh`). From there
//! `bindle rollback` makes it the system for good.
//!
//! Each snapshot is started with a kernel whose modules it holds: the boot
//! partition's own image when the snapshot has that kernel, or the copy
//! kept from before the last kernel update (`KEPT`). With neither, today's
//! kernel, and the initramfs lends it today's modules.
//!
//! Pure: the root side (`bindle boot-menu`) gathers what is on the disk and
//! writes what this returns.

use super::snapper::Snapshot;

/// Kept kernels, a folder each, under the boot partition (the ESP).
pub const KEPT: &str = "bindle/recovery";
/// What `bindle boot-menu keep` writes beside a kept kernel.
pub const MANIFEST: &str = "kept.conf";
/// GRUB's file of entries, beside grub.cfg; `GRUB_SCRIPT` sources it.
pub const GRUB_CFG: &str = "/boot/grub/bindle-snapshots.cfg";
/// The /etc/grub.d script grub-mkconfig runs (the module installs it):
/// grub.cfg reads `GRUB_CFG` at each start, so a new snapshot needs no grub-mkconfig.
pub const GRUB_SCRIPT: &str = "/etc/grub.d/41_bindle_snapshots";
/// systemd-boot entries are `loader/entries/<PREFIX><N>.conf`.
pub const LOADER_PREFIX: &str = "bindle-snapshot-";
/// What the initramfs writes when it started a snapshot.
pub const MARKER: &str = "/run/bindle/snapshot-boot";
/// Where the initramfs leaves the snapshot itself (under the overlay).
pub const LOWER: &str = "/run/bindle/snapshot/lower";
/// How many snapshots each menu offers, newest first.
pub const GRUB_LIMIT: usize = 10;
pub const LOADER_LIMIT: usize = 5;

/// How a boot loader starts one kernel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Files {
    /// A unified kernel image (GRUB chainloads it; systemd-boot `efi`).
    Uki(String),
    /// A kernel and its initramfs files (microcode first).
    Linux { kernel: String, initrds: Vec<String> },
}

/// A kernel the menu can start: paths from the top of the filesystem the
/// boot loader reads them on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// `uname -r`, e.g. `7.3.5-zen1-1-zen`.
    pub version: String,
    /// The package it came from: `linux`, `linux-zen`, ...
    pub pkgbase: String,
    pub files: Files,
    /// The command line it starts with (a UKI's own, or the running one's).
    pub cmdline: String,
    /// A copy kept from before a kernel update.
    pub kept: bool,
}

/// One snapshot and the kernels it holds modules for.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub snapshot: Snapshot,
    pub kernels: Vec<String>,
}

/// One menu entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub number: u32,
    pub title: String,
    pub files: Files,
    pub options: String,
}

/// The kernel to start a snapshot with, and whether it must borrow today's
/// modules: one the snapshot has modules for (the running kernel's package
/// first, then a kept copy), else `running`'s image.
pub fn choose<'a>(kernels: &[String], images: &'a [Image], running: &str) -> Option<(&'a Image, bool)> {
    let fits = |i: &&Image| kernels.contains(&i.version);
    let pkg = images.iter().find(|i| i.version == running).map(|i| i.pkgbase.as_str()).unwrap_or_default();
    let mut fitting: Vec<&Image> = images.iter().filter(fits).collect();
    fitting.sort_by_key(|i| (i.pkgbase != pkg, i.kept));
    if let Some(i) = fitting.first() {
        return Some((i, false));
    }
    images.iter().find(|i| i.version == running && !i.kept).map(|i| (i, true))
}

/// The command line that starts snapshot `number`: `base` with the root
/// mounted from the snapshot (read-only: the initramfs puts an overlay on
/// top) and Bindle's marker. Boot-loader words (BOOT_IMAGE=, initrd=) go.
pub fn options(base: &str, snapshots: &str, number: u32) -> String {
    let subvol = format!("subvol=/{}/{number}/snapshot", snapshots.trim_matches('/'));
    let mut flags = vec![];
    let mut words: Vec<String> = vec![];
    for w in base.split_whitespace() {
        if let Some(f) = w.strip_prefix("rootflags=") {
            flags.extend(f.split(',').filter(|o| !o.starts_with("subvol=") && !o.starts_with("subvolid=")));
            continue;
        }
        let skip = ["BOOT_IMAGE=", "initrd=", "bindle.", "systemd.mask=systemd-remount-fs"];
        if w == "rw" || w == "ro" || skip.iter().any(|p| w.starts_with(p)) {
            continue;
        }
        words.push(w.to_string());
    }
    flags.push(&subvol);
    words.push(format!("rootflags={}", flags.join(",")));
    words.push("ro".into());
    // The snapshot's fstab names `/` with the subvolume it was taken from;
    // remounting the overlay with those options only fails.
    words.push("systemd.mask=systemd-remount-fs.service".into());
    words.push(format!("bindle.snapshot={number}"));
    words.join(" ")
}

/// The menu's entries for the newest `limit` snapshots that a kernel can
/// start. `snapshots`: their directory from the filesystem's top (`@.snapshots`).
pub fn entries(cands: &[Candidate], images: &[Image], running: &str, snapshots: &str, limit: usize) -> Vec<Entry> {
    let mut cands: Vec<&Candidate> = cands.iter().filter(|c| c.snapshot.number != 0).collect();
    cands.sort_by_key(|c| std::cmp::Reverse(c.snapshot.number));
    cands
        .into_iter()
        .filter_map(|c| {
            let (image, lent) = choose(&c.kernels, images, running)?;
            let n = c.snapshot.number;
            let mut title = format!("Snapshot {}", c.snapshot.label());
            if lent {
                title.push_str(" (today's kernel)");
            } else if image.kept {
                title.push_str(&format!(" (kernel {})", image.version));
            }
            Some(Entry { number: n, title, files: image.files.clone(), options: options(&image.cmdline, snapshots, n) })
        })
        .take(limit)
        .collect()
}

fn grub_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// GRUB's entries in a submenu, the files found by the UUID of the
/// filesystem they're on. Empty when there are none.
pub fn grub_cfg(entries: &[Entry], fs_uuid: &str) -> String {
    let mut s = "# Managed by Bindle: `bindle boot-menu update` writes this file.\n".to_string();
    if entries.is_empty() {
        return s;
    }
    s.push_str("submenu 'Start an earlier snapshot (Bindle)' --id bindle-snapshots {\n");
    for e in entries {
        s.push_str(&format!("    menuentry {} --id bindle-snapshot-{} {{\n", grub_quote(&e.title), e.number));
        s.push_str(&format!("        search --no-floppy --fs-uuid --set=root {fs_uuid}\n"));
        match &e.files {
            Files::Uki(efi) => s.push_str(&format!("        chainloader {efi} {}\n", e.options)),
            Files::Linux { kernel, initrds } => {
                s.push_str(&format!("        linux {kernel} {}\n", e.options));
                s.push_str(&format!("        initrd {}\n", initrds.join(" ")));
            }
        }
        s.push_str("    }\n");
    }
    s.push_str("}\n");
    s
}

/// systemd-boot's entry file; the sort key keeps them after the system's
/// own entries, newest first.
pub fn loader_entry(e: &Entry) -> String {
    let mut s = format!("# Managed by Bindle\ntitle    {}\nsort-key zz-bindle-{:010}\n", e.title, u32::MAX - e.number);
    match &e.files {
        Files::Uki(efi) => s.push_str(&format!("efi      {efi}\n")),
        Files::Linux { kernel, initrds } => {
            s.push_str(&format!("linux    {kernel}\n"));
            for i in initrds {
                s.push_str(&format!("initrd   {i}\n"));
            }
        }
    }
    s.push_str(&format!("options  {}\n", e.options));
    s
}

/// A kept kernel's `kept.conf`: `key=value` lines.
pub fn manifest(i: &Image, when: &str) -> String {
    let (kind, files) = match &i.files {
        Files::Uki(efi) => ("uki", efi.rsplit('/').next().unwrap_or(efi).to_string()),
        Files::Linux { kernel, initrds } => {
            let mut all = vec![kernel.as_str()];
            all.extend(initrds.iter().map(String::as_str));
            ("linux", all.iter().map(|p| p.rsplit('/').next().unwrap_or(p)).collect::<Vec<_>>().join(" "))
        }
    };
    format!(
        "# Managed by Bindle: a kernel kept for the boot menu's snapshots\nversion={}\npkgbase={}\nkind={kind}\nfiles={files}\nkept={when}\ncmdline={}\n",
        i.version, i.pkgbase, i.cmdline
    )
}

/// A kept kernel from its manifest; `dir`: the folder from the boot
/// filesystem's top (`/bindle/recovery/<version>`). Also its `kept` stamp.
pub fn from_manifest(text: &str, dir: &str) -> Option<(Image, String)> {
    let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(str::trim);
    let files: Vec<String> = get("files")?.split_whitespace().map(|f| format!("{dir}/{f}")).collect();
    let files = match get("kind")? {
        "uki" => Files::Uki(files.first()?.clone()),
        "linux" => {
            let (kernel, initrds) = files.split_first()?;
            Files::Linux { kernel: kernel.clone(), initrds: initrds.to_vec() }
        }
        _ => return None,
    };
    let image = Image {
        version: get("version")?.to_string(),
        pkgbase: get("pkgbase")?.to_string(),
        files,
        cmdline: get("cmdline").unwrap_or_default().to_string(),
        kept: true,
    };
    Some((image, get("kept").unwrap_or_default().to_string()))
}

/// Which kept kernels to delete after a kernel update: a copy of a kernel
/// that is still installed (the live one is there), and of each package all
/// but the newest copy. `kept`: (version, pkgbase, stamp).
pub fn prune(kept: &[(String, String, String)], installed: &[String]) -> Vec<String> {
    let mut gone: Vec<String> = vec![];
    let mut left: Vec<&(String, String, String)> = vec![];
    for k in kept {
        if installed.contains(&k.0) { gone.push(k.0.clone()) } else { left.push(k) }
    }
    left.sort_by(|a, b| b.2.cmp(&a.2));
    let mut seen: Vec<&str> = vec![];
    for k in left {
        if seen.contains(&k.1.as_str()) {
            gone.push(k.0.clone());
        } else {
            seen.push(&k.1);
        }
    }
    gone
}

#[cfg(test)]
#[path = "bootmenu_tests.rs"]
mod tests;
