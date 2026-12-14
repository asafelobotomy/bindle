//! `bindle boot-menu update|keep|prune|clear`, as root: the "Start an
//! earlier snapshot" module's pacman hooks and systemd unit run them. They
//! look at the disk and write what `bindle_core::recover::bootmenu` works
//! out. A hook never fails a pacman run over the menu: problems are printed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Result, bail};
use bindle_core::recover::bootmenu::{self, Candidate, Files, Image};
use bindle_core::recover::restore;
use bindle_core::recover::rollback::{self, Boot, Layout};
use bindle_core::recover::snapper;
use bindle_core::uki;

#[derive(clap::Subcommand, Debug)]
pub enum BootMenuCmd {
    /// Write the boot menu's snapshot entries.
    Update,
    /// Before a kernel update: keep a copy of each kernel's boot image.
    Keep,
    /// After one: drop copies no longer needed, then update.
    Prune,
    /// Take the entries and the kept kernels away.
    Clear,
}

pub fn main(cmd: BootMenuCmd) -> Result<()> {
    if !nix_root() {
        bail!("bindle boot-menu runs as root (the boot menu module's hooks run it)");
    }
    let info = fs::read_to_string("/proc/self/mountinfo")?;
    if matches!(cmd, BootMenuCmd::Update | BootMenuCmd::Prune) && !Path::new(bootmenu::MARKER).exists() {
        refresh_restore_stage(esp(&info).as_deref());
    }
    if Path::new(bootmenu::MARKER).exists() {
        println!("bindle: this is a snapshot started from the boot menu; the menu stays as it is");
        return Ok(());
    }
    let layout = match rollback::layout(&info) {
        Ok(l) => l,
        Err(why) => {
            println!("bindle: no snapshots in the boot menu: {why}");
            return Ok(());
        }
    };
    let esp = esp(&info);
    match cmd {
        BootMenuCmd::Update => update(&layout, esp.as_deref()),
        BootMenuCmd::Keep => esp.map_or(Ok(()), |e| keep(&e)),
        BootMenuCmd::Prune => {
            if let Some(e) = &esp {
                prune(e)?;
            }
            update(&layout, esp.as_deref())
        }
        BootMenuCmd::Clear => clear(esp.as_deref()),
    }
}

/// A Factory Restore or Rollback entry prepared by an older Bindle keeps
/// its start script on /boot: this Bindle's goes there instead (the one
/// before 0.1.111 looked for Bindle in the wrong place).
fn refresh_restore_stage(esp: Option<&Path>) {
    let script = Path::new(restore::STAGE).join("start.sh");
    if !script.is_file() {
        return;
    }
    let mut entries = vec![PathBuf::from(restore::GRUB_SCRIPT)];
    if let Some(esp) = esp {
        for mode in [restore::Mode::Restore, restore::Mode::Rollback] {
            entries.push(esp.join(format!("loader/entries/{}.conf", restore::entry_id(mode))));
        }
    }
    let Some(stage) = entries.iter().find_map(|e| restore::live_stage_in(&read(e))) else { return };
    let want = restore::start_script(&stage);
    if read(&script) != want.trim() {
        match write(&script, &want) {
            Ok(()) => println!("bindle: updated the installer's start script on /boot"),
            Err(e) => println!("bindle: couldn't update the installer's start script on /boot: {e}"),
        }
    }
}

fn nix_root() -> bool {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("Uid:").map(|u| u.split_whitespace().next() == Some("0"))))
        .unwrap_or(false)
}

/// The EFI partition's mount point: /boot, /efi or /boot/efi on vfat.
fn esp(info: &str) -> Option<PathBuf> {
    let vfat = |p: &str| info.lines().any(|l| l.split_whitespace().nth(4) == Some(p) && l.contains(" - vfat "));
    ["/boot", "/efi", "/boot/efi"].into_iter().find(|p| vfat(p)).map(PathBuf::from)
}

fn read(p: impl AsRef<Path>) -> String {
    fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

/// Installed kernels: (version, pkgbase), with their vmlinuz.
fn installed(root: &Path) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = fs::read_dir(root.join("usr/lib/modules"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("vmlinuz").is_file())
        .filter_map(|e| {
            let pkgbase = read(e.path().join("pkgbase"));
            (!pkgbase.is_empty()).then(|| (e.file_name().to_string_lossy().into_owned(), pkgbase))
        })
        .collect();
    out.sort();
    out
}

/// The running system's command line, without the boot loader's words.
fn running_cmdline() -> String {
    let c = read("/proc/cmdline");
    c.split_whitespace()
        .filter(|w| !w.starts_with("BOOT_IMAGE=") && !w.starts_with("initrd="))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A path under the ESP as the boot loader sees it.
fn on_esp(esp: &Path, p: &Path) -> Option<String> {
    Some(format!("/{}", p.strip_prefix(esp).ok()?.display()))
}

/// The boot partition's images for the installed kernels: UKIs (one per
/// kernel, not the fallback), else /boot's vmlinuz-<pkgbase> + initramfs.
fn current_images(esp: &Path, boot_apart: bool) -> Vec<Image> {
    let kernels = installed(Path::new("/"));
    let pkgbase = |v: &str| kernels.iter().find(|k| k.0 == v).map(|k| k.1.clone());
    let mut out: Vec<Image> = vec![];
    let mut ukis = uki::scan(Path::new("/")).unwrap_or_default();
    ukis.sort_by_key(|u| u.path.contains("fallback"));
    for u in ukis {
        let (Some(pb), Some(rel)) = (pkgbase(&u.kernel), on_esp(esp, Path::new(&u.path))) else { continue };
        if out.iter().any(|i| i.version == u.kernel) {
            continue;
        }
        let own = fs::File::open(&u.path).ok().and_then(|mut f| uki::cmdline(&mut f));
        let cmdline = own.filter(|c| !c.is_empty()).unwrap_or_else(|| {
            let etc = read("/etc/kernel/cmdline");
            if etc.is_empty() { running_cmdline() } else { etc }
        });
        out.push(Image { version: u.kernel, pkgbase: pb, files: Files::Uki(rel), cmdline, kept: false });
    }
    if boot_apart {
        let ucode: Vec<PathBuf> =
            ["amd-ucode.img", "intel-ucode.img"].iter().map(|n| esp.join(n)).filter(|p| p.is_file()).collect();
        for (version, pb) in &kernels {
            let (k, i) = (esp.join(format!("vmlinuz-{pb}")), esp.join(format!("initramfs-{pb}.img")));
            if out.iter().any(|x| &x.version == version) || !k.is_file() || !i.is_file() {
                continue;
            }
            let initrds = ucode.iter().chain([&i]).filter_map(|p| on_esp(esp, p)).collect();
            let files = Files::Linux { kernel: on_esp(esp, &k).unwrap_or_default(), initrds };
            out.push(Image {
                version: version.clone(),
                pkgbase: pb.clone(),
                files,
                cmdline: running_cmdline(),
                kept: false,
            });
        }
    }
    out
}

/// The kept kernels: (image, its folder, stamp).
fn kept(esp: &Path) -> Vec<(Image, PathBuf, String)> {
    fs::read_dir(esp.join(bootmenu::KEPT))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let rel = on_esp(esp, &e.path())?;
            let (img, when) = bootmenu::from_manifest(&read(e.path().join(bootmenu::MANIFEST)), &rel)?;
            Some((img, e.path(), when))
        })
        .collect()
}

/// snapper's snapshots and the kernels each holds modules for.
fn candidates() -> Vec<Candidate> {
    let dir = Path::new("/.snapshots");
    let json = snapper::listing_from_dir(dir).unwrap_or_else(|| r#"{"root":[]}"#.into());
    snapper::parse(&json)
        .unwrap_or_default()
        .into_iter()
        .map(|s| {
            let root = dir.join(s.number.to_string()).join("snapshot");
            Candidate { kernels: installed(&root).into_iter().map(|k| k.0).collect(), snapshot: s }
        })
        .collect()
}

fn uuid(mount: &Path) -> String {
    let out = Command::new("findmnt").args(["-no", "UUID"]).arg(mount).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

fn write(path: &Path, text: &str) -> Result<()> {
    let tmp = path.with_extension("bindle-new");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn update(layout: &Layout, esp: Option<&Path>) -> Result<()> {
    let running = read("/proc/sys/kernel/osrelease");
    let cands = candidates();
    let grub = Path::new(bootmenu::GRUB_SCRIPT).is_file() && Path::new("/boot/grub").is_dir();
    if layout.boot == Boot::InRoot {
        // /boot is in the snapshots themselves: each starts its own kernel (GRUB reads Btrfs).
        if !grub {
            println!("bindle: /boot is on the Btrfs root, which only GRUB can read: no snapshot entries");
            return Ok(());
        }
        let mut entries = vec![];
        for c in &cands {
            let top = format!("/{}/{}/snapshot", layout.snapshots, c.snapshot.number);
            let images: Vec<Image> =
                installed(&Path::new("/.snapshots").join(c.snapshot.number.to_string()).join("snapshot"))
                    .into_iter()
                    .map(|(version, pb)| Image {
                        version,
                        files: Files::Linux {
                            kernel: format!("{top}/boot/vmlinuz-{pb}"),
                            initrds: vec![format!("{top}/boot/initramfs-{pb}.img")],
                        },
                        pkgbase: pb,
                        cmdline: running_cmdline(),
                        kept: false,
                    })
                    .collect();
            entries.extend(bootmenu::entries(std::slice::from_ref(c), &images, &running, &layout.snapshots, 1));
        }
        entries.sort_by_key(|e| std::cmp::Reverse(e.number));
        entries.truncate(bootmenu::GRUB_LIMIT);
        write(Path::new(bootmenu::GRUB_CFG), &bootmenu::grub_cfg(&entries, &uuid(Path::new("/"))))?;
        println!("bindle: {} snapshot(s) in the boot menu", entries.len());
        return Ok(());
    }
    let Some(esp) = esp else {
        println!("bindle: no EFI partition mounted: no snapshot entries");
        return Ok(());
    };
    let mut images = current_images(esp, layout.boot == Boot::Mounted);
    images.extend(kept(esp).into_iter().map(|k| k.0));
    let mut written = 0;
    if grub {
        let entries = bootmenu::entries(&cands, &images, &running, &layout.snapshots, bootmenu::GRUB_LIMIT);
        write(Path::new(bootmenu::GRUB_CFG), &bootmenu::grub_cfg(&entries, &uuid(esp)))?;
        written = entries.len();
    }
    let loader = esp.join("loader/entries");
    if esp.join("EFI/systemd").is_dir() && loader.is_dir() {
        clear_loader(&loader);
        let entries = bootmenu::entries(&cands, &images, &running, &layout.snapshots, bootmenu::LOADER_LIMIT);
        for e in &entries {
            write(&loader.join(format!("{}{}.conf", bootmenu::LOADER_PREFIX, e.number)), &bootmenu::loader_entry(e))?;
        }
        written = written.max(entries.len());
    }
    println!("bindle: {written} snapshot(s) in the boot menu");
    Ok(())
}

fn clear_loader(dir: &Path) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(bootmenu::LOADER_PREFIX) {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Bytes free on the filesystem holding `p`.
fn free(p: &Path) -> u64 {
    let out = Command::new("df").args(["-B1", "--output=avail"]).arg(p).output();
    out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).lines().nth(1)?.trim().parse().ok()).unwrap_or(0)
}

fn keep(esp: &Path) -> Result<()> {
    let kept = kept(esp);
    for img in current_images(esp, true) {
        if kept.iter().any(|k| k.0.version == img.version) {
            continue;
        }
        let files: Vec<PathBuf> = match &img.files {
            Files::Uki(p) => vec![p.clone()],
            Files::Linux { kernel, initrds } => std::iter::once(kernel).chain(initrds).cloned().collect(),
        }
        .iter()
        .map(|p| esp.join(p.trim_start_matches('/')))
        .collect();
        let size: u64 = files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
        if free(esp) < size + 32 * 1024 * 1024 {
            println!(
                "bindle: not enough room on {} to keep kernel {} for the boot menu's snapshots",
                esp.display(),
                img.version
            );
            continue;
        }
        let dir = esp.join(bootmenu::KEPT).join(&img.version);
        fs::create_dir_all(&dir)?;
        let copied = (|| -> Result<()> {
            for f in &files {
                fs::copy(f, dir.join(f.file_name().unwrap_or_default()))?;
            }
            let manifest = bootmenu::manifest(&img, &bindle_run::sys::now_id());
            write(&dir.join(bootmenu::MANIFEST), &manifest)
        })();
        match copied {
            Ok(()) => println!("bindle: kept kernel {} for the boot menu's snapshots", img.version),
            Err(e) => {
                let _ = fs::remove_dir_all(&dir);
                println!("bindle: couldn't keep kernel {}: {e}", img.version);
            }
        }
    }
    Ok(())
}

/// Whether pacman still owns this kernel (kernel-modules-hook's copy of the
/// running one isn't).
fn owned(version: &str) -> bool {
    let vmlinuz = format!("/usr/lib/modules/{version}/vmlinuz");
    Command::new("pacman").args(["-Qqo", &vmlinuz]).output().is_ok_and(|o| o.status.success())
}

fn prune(esp: &Path) -> Result<()> {
    let kept = kept(esp);
    let list: Vec<(String, String, String)> =
        kept.iter().map(|(i, _, w)| (i.version.clone(), i.pkgbase.clone(), w.clone())).collect();
    let live: Vec<String> = list.iter().map(|k| k.0.clone()).filter(|v| owned(v)).collect();
    for v in bootmenu::prune(&list, &live) {
        if let Some((_, dir, _)) = kept.iter().find(|k| k.0.version == v) {
            fs::remove_dir_all(dir)?;
        }
    }
    Ok(())
}

fn clear(esp: Option<&Path>) -> Result<()> {
    let _ = fs::remove_file(bootmenu::GRUB_CFG);
    if let Some(esp) = esp {
        clear_loader(&esp.join("loader/entries"));
        let _ = fs::remove_dir_all(esp.join(bootmenu::KEPT));
    }
    println!("bindle: the boot menu's snapshot entries and kept kernels are gone");
    Ok(())
}
