//! Factory Restore's preparation, as root: check the Arch ISO's signature
//! (pacman's own Arch keyring), put it on the root filesystem, put its
//! kernel, a copy of Bindle and the start script on /boot, add a boot entry
//! and make it the next start's, once. Everything is worked out here from
//! the system itself; the client names only the downloaded ISO and its
//! signature. See bindle_core::recover::restore.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, anyhow, bail};
use bindle_core::recover::live;
use bindle_core::recover::restore::{self, IMAGE, Mode, STAGE, Where};

use super::Helper;
use super::iso_sig::{KEYRING, verify_iso};
use crate::protocol::LiveBindle;
use crate::sys::{check_system_path, host};

use bindle_core::recover::restore::GRUB_SCRIPT;

fn output(argv: &[&str]) -> Result<String> {
    let out = Command::new(argv[0]).args(&argv[1..]).output().with_context(|| format!("start {}", argv[0]))?;
    if !out.status.success() {
        bail!("{} failed: {}", argv.join(" "), String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Where root and /boot are, from the mount table and blkid.
fn locate(mountinfo: &str) -> Result<Where> {
    let at = |point: &str| {
        mountinfo
            .lines()
            .filter_map(|l| {
                let (left, right) = l.split_once(" - ")?;
                let left: Vec<&str> = left.split_whitespace().collect();
                let mut right = right.split_whitespace();
                let (fstype, source) = (right.next()?, right.next()?);
                (left.get(4)? == &point).then(|| (left[3].to_string(), fstype.to_string(), source.to_string()))
            })
            .next_back()
    };
    let (root_sub, root_fstype, root_dev) = at("/").ok_or_else(|| anyhow!("/ isn't in the mount table"))?;
    if root_dev.starts_with("/dev/mapper/") || root_dev.starts_with("/dev/dm-") {
        bail!(
            "the system is encrypted: the installer can't start from a file inside it. Use a USB stick instead (see `bindle iso`)."
        );
    }
    let uuid = |dev: &str| output(&["blkid", "-s", "UUID", "-o", "value", dev]).map(|s| s.trim().to_string());
    let root_subvol =
        (root_fstype == "btrfs").then(|| root_sub.trim_start_matches('/').to_string()).filter(|s| !s.is_empty());
    let root_uuid = uuid(&root_dev)?;
    let (boot_uuid, boot_fstype, boot_apart) = match at("/boot") {
        Some((_, fstype, dev)) if dev != root_dev => (uuid(&dev)?, fstype, true),
        _ => (root_uuid.clone(), root_fstype.clone(), false),
    };
    Ok(Where { root_uuid, root_fstype, root_subvol, boot_uuid, boot_fstype, boot_apart })
}

/// The user's download of Bindle's static build, copied to `dest` (on
/// /boot) and checked there: never through a symlink, the sha256 the signed
/// SHA256SUMS lists, and really static.
fn stage_live_bindle(b: &LiveBindle, dest: &Path) -> Result<()> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    check_system_path(&b.src)?;
    if b.sha256.len() != 64 || !b.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        bail!("refusing a malformed checksum for {}", b.src);
    }
    let mut file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&b.src)
        .map_err(|_| anyhow!("not a file: {}", b.src))?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        bail!("not a file: {}", b.src);
    }
    let mut data = Vec::new();
    file.read_to_end(&mut data).with_context(|| format!("read {}", b.src))?;
    fs::write(dest, &data).context("copy Bindle's standalone build")?;
    let got = output(&["sha256sum", "--", &dest.display().to_string()])?;
    let ok = got.split_whitespace().next().is_some_and(|s| s.eq_ignore_ascii_case(&b.sha256));
    if !ok || live::is_dynamic(&data) {
        let _ = fs::remove_file(dest);
        bail!("{} isn't Bindle's signed standalone build", b.src);
    }
    Ok(())
}

impl Helper {
    /// The ISO on the root filesystem (`IMAGE`, unless it is that already),
    /// then checked there: the user's copy could change after a check,
    /// root's can't. Kept for Factory Restore without the network.
    pub(super) fn store_image(&mut self, iso: &str, sig: &str) -> Result<std::path::PathBuf> {
        check_system_path(iso)?;
        check_system_path(sig)?;
        let fake = self.opts.fake_commands;
        let image = host(self.root(), IMAGE);
        let image_sig = image.with_extension("iso.sig");
        fs::create_dir_all(image.parent().expect("has a parent"))?;
        if Path::new(iso) != image {
            self.output(&format!("Copying the image to {IMAGE}"));
            if !fake {
                fs::copy(iso, &image).with_context(|| format!("copy {iso} to {IMAGE}"))?;
                fs::copy(sig, &image_sig)?;
            }
        }
        if fake {
            self.output(&format!("would check {IMAGE} against its signature with {KEYRING}"));
        } else if let Err(e) = verify_iso(&image, &image_sig) {
            let _ = fs::remove_file(&image);
            let _ = fs::remove_file(&image_sig);
            return Err(e);
        }
        if !fake {
            self.output("The ISO's signature is good.");
        }
        Ok(image)
    }

    /// The boot loader and where things are; refuses what can't work.
    fn setup(&mut self) -> Result<(String, Where)> {
        let loader = bindle_core::Facts::detect().bootloader;
        if !matches!(loader.as_str(), "systemd-boot" | "grub") {
            bail!("this works with systemd-boot and GRUB; this system starts with {loader}");
        }
        if fs::read(host(self.root(), live::SECURE_BOOT_VAR)).is_ok_and(|v| live::secure_boot_on(&v)) {
            bail!("{}", live::SECURE_BOOT_ON);
        }
        let info = fs::read_to_string("/proc/self/mountinfo").context("read the mount table")?;
        let w = locate(&info)?;
        if loader == "grub" && w.boot_fstype == "btrfs" {
            // GRUB can't write its environment there, so "once" would be "always".
            bail!(
                "GRUB can't mark a one-time start on Btrfs (/boot is on it here); use a USB stick instead (see `bindle iso`)"
            );
        }
        Ok((loader, w))
    }

    /// The ISO's kernel and initramfs, a copy of Bindle and the start script
    /// on /boot; the ISO's own kernel options.
    fn stage(&mut self, w: &Where, image: &Path, bindle: Option<&LiveBindle>) -> Result<String> {
        let stage = host(self.root(), STAGE);
        fs::create_dir_all(&stage)?;
        let mut iso_glibc = None;
        let iso_options = if self.opts.fake_commands {
            String::new()
        } else {
            let pkglist = Command::new("bsdtar").arg("-xOf").arg(image).arg("arch/pkglist.x86_64.txt").output();
            iso_glibc = pkglist.ok().and_then(|o| live::iso_glibc(&String::from_utf8_lossy(&o.stdout)));
            let kernel = [
                ("arch/boot/x86_64/vmlinuz-linux", "vmlinuz-linux"),
                ("arch/boot/x86_64/initramfs-linux.img", "initramfs-linux.img"),
            ];
            for (inside, name) in kernel {
                let out = Command::new("bsdtar").arg("-xOf").arg(image).arg(inside).output().context("start bsdtar")?;
                if !out.status.success() || out.stdout.is_empty() {
                    bail!("the ISO has no {inside}");
                }
                fs::write(stage.join(name), out.stdout)?;
            }
            let entry =
                output(&["bsdtar", "-xOf", &image.display().to_string(), "loader/entries/01-archiso-linux.conf"])?;
            entry.lines().find_map(|l| l.strip_prefix("options")).map(|o| o.trim().to_string()).unwrap_or_default()
        };
        let exe = crate::own_exe::own_exe().context("find Bindle's own program")?;
        let own = fs::read(&exe).context("read Bindle's own program")?;
        if self.opts.fake_commands || live::runs_on(&own, iso_glibc) {
            fs::write(stage.join("bindle"), &own).context("copy Bindle")?;
        } else if let Some(b) = bindle {
            stage_live_bindle(b, &stage.join("bindle"))?;
            self.output("Using Bindle's standalone build in the installer (it is older than this system).");
        } else {
            bail!(
                "this Bindle needs a newer C library than the installer has, and Bindle's standalone build \
                 couldn't be downloaded. Connect to the internet and try again."
            );
        }
        fs::set_permissions(stage.join("bindle"), std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        if let Some(gui) = exe.parent().map(|d| d.join("bindle-gui")).filter(|g| g.is_file()) {
            let _ = fs::copy(gui, stage.join("bindle-gui"));
        }
        fs::write(stage.join("start.sh"), restore::start_script(&restore::live_stage(w)))?;
        fs::write(stage.join("options"), &iso_options)?;
        Ok(iso_options)
    }

    fn esp(&self) -> Result<String> {
        if self.opts.fake_commands {
            return Ok("/boot".into());
        }
        Ok(output(&["bootctl", "--print-esp-path"])?.trim().to_string())
    }

    /// The boot entries: Factory Restore's (`restore`) and the menu's
    /// Rollback (`rollback`), each written or taken away.
    fn entries(&mut self, loader: &str, w: &Where, restore_on: bool, rollback_on: bool) -> Result<()> {
        let iso_options = fs::read_to_string(host(self.root(), &format!("{STAGE}/options"))).unwrap_or_default();
        let wanted: Vec<(Mode, String)> = [(Mode::Rollback, rollback_on), (Mode::Restore, restore_on)]
            .into_iter()
            .filter(|(_, on)| *on)
            .map(|(m, _)| (m, restore::options(&iso_options, w, m)))
            .collect();
        if loader == "systemd-boot" {
            let dir = host(self.root(), &format!("{}/loader/entries", self.esp()?));
            fs::create_dir_all(&dir)?;
            for mode in [Mode::Restore, Mode::Rollback] {
                let file = dir.join(format!("{}.conf", restore::entry_id(mode)));
                match wanted.iter().find(|(m, _)| *m == mode) {
                    Some((_, options)) => fs::write(&file, restore::loader_entry(w, options, mode))?,
                    None => drop(fs::remove_file(&file)),
                }
            }
            return Ok(());
        }
        let script = host(self.root(), GRUB_SCRIPT);
        if wanted.is_empty() {
            let _ = fs::remove_file(&script);
        } else {
            fs::create_dir_all(script.parent().expect("has a parent"))?;
            fs::write(&script, restore::grub_script(w, &wanted))?;
            fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        }
        self.cmd(&["grub-mkconfig", "-o", "/boot/grub/grub.cfg"])
    }

    /// Is this mode's entry there now?
    fn entry_on(&self, mode: Mode) -> bool {
        let id = restore::entry_id(mode);
        let grub = fs::read_to_string(host(self.root(), GRUB_SCRIPT)).is_ok_and(|s| s.contains(&format!("--id {id} ")));
        let sdboot = ["/boot", "/efi", "/boot/efi"]
            .iter()
            .any(|esp| host(self.root(), &format!("{esp}/loader/entries/{id}.conf")).is_file());
        grub || sdboot
    }

    /// Rolling back from the boot menu works here: Btrfs and snapper.
    fn rollback_possible(&self, w: &Where) -> bool {
        w.root_fstype == "btrfs" && w.root_subvol.is_some() && host(self.root(), "/etc/snapper/configs/root").is_file()
    }

    /// Factory Restore: the next start, once, is the installer.
    pub(super) fn prepare_restore(&mut self, iso: &str, sig: &str, bindle: Option<&LiveBindle>) -> Result<()> {
        let (loader, w) = self.setup()?;
        let image = self.store_image(iso, sig)?;
        self.stage(&w, &image, bindle)?;
        let rollback_on = self.entry_on(Mode::Rollback);
        self.entries(&loader, &w, true, rollback_on)?;
        if loader == "systemd-boot" {
            let entry = format!("{}.conf", restore::entry_id(Mode::Restore));
            self.cmd(&["bootctl", "set-oneshot", &entry])?;
        } else {
            let once = format!("{}=1", restore::GRUB_ONCE);
            self.cmd(&["grub-editenv", "/boot/grub/grubenv", "set", &once])?;
        }
        self.output("The next start opens the installer. Restart when you're ready.");
        Ok(())
    }

    /// Keep a checked image, and (Btrfs with snapper) a "Roll back the
    /// system" entry in the boot menu for when the system won't start.
    pub(super) fn keep_image(&mut self, iso: &str, sig: &str, bindle: Option<&LiveBindle>) -> Result<()> {
        let (loader, w) = self.setup()?;
        let image = self.store_image(iso, sig)?;
        self.stage(&w, &image, bindle)?;
        let rollback_on = self.rollback_possible(&w);
        let restore_on = self.entry_on(Mode::Restore);
        self.entries(&loader, &w, restore_on, rollback_on)?;
        if rollback_on {
            self.output("The boot menu has \"Bindle: Roll back the system\" for when the system won't start.");
        }
        Ok(())
    }

    /// Factory Restore called off; with `keep_image` false, the kept image,
    /// the staged files and the menu's Rollback go too.
    pub(super) fn cancel_restore(&mut self, keep_image: bool) -> Result<()> {
        let (loader, w) = self.setup()?;
        let rollback_on = keep_image && self.entry_on(Mode::Rollback);
        self.entries(&loader, &w, false, rollback_on)?;
        if loader == "grub" {
            self.cmd(&["grub-editenv", "/boot/grub/grubenv", "unset", restore::GRUB_ONCE])?;
        }
        if !keep_image {
            let _ = fs::remove_dir_all(host(self.root(), STAGE));
            let image = host(self.root(), IMAGE);
            let _ = fs::remove_file(&image);
            let _ = fs::remove_file(image.with_extension("iso.sig"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_encrypted_root_is_refused_before_anything_runs() {
        let info = "33 2 0:30 /@ / rw - btrfs /dev/mapper/root rw\n";
        assert!(locate(info).unwrap_err().to_string().contains("encrypted"));
        assert!(locate("").is_err());
    }
}
