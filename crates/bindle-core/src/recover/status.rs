//! What this computer allows for recovery, worked out from the mount table:
//! Roll back needs a Btrfs root in a subvolume and snapper's root config;
//! Factory Restore an unencrypted root. The Recovery window and uQ
//! Settings' Restore page (`bindle recovery --status`) both read this.

use std::path::Path;

use serde_json::{Value, json};

use super::restore::IMAGE;
use super::rollback;

/// snapper's root config: there are snapshots to list, take and roll back to.
pub const SNAPPER_CONFIG: &str = "/etc/snapper/configs/root";

/// The initramfs hook the boot menu's snapshot entries need (the
/// "Start an earlier snapshot" module installs it).
pub const BOOT_MENU_HOOK: &str = "/etc/initcpio/install/bindle-snapshot";

/// `{rollback, restore, imageKept, snapper, snapshotStart, bootMenu}`:
/// `rollback` and `restore` are null when allowed, else why not; `snapper`
/// is whether snapshots work here; `snapshotStart` the snapshot started from
/// the boot menu (null on a normal start); `bootMenu` whether the boot menu
/// offers snapshots.
pub fn status() -> Value {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let mut v = from_parts(
        &read("/proc/self/mountinfo"),
        &read("/etc/fstab"),
        Path::new(SNAPPER_CONFIG).exists(),
        Path::new(IMAGE).is_file(),
    );
    v["bootMenu"] = Path::new(BOOT_MENU_HOOK).exists().into();
    let secure_boot = std::fs::read(super::live::SECURE_BOOT_VAR).is_ok_and(|b| super::live::secure_boot_on(&b));
    if secure_boot && v["restore"].is_null() {
        v["restore"] = super::live::SECURE_BOOT_ON.into();
    }
    v
}

/// [`status`] from a mount table, fstab and what's on the disk.
pub fn from_parts(mountinfo: &str, fstab: &str, snapper: bool, image_kept: bool) -> Value {
    let started = rollback::snapshot_start(mountinfo, fstab);
    let number = started.as_ref().and_then(|r| r.as_ref().ok()).map(|(_, n)| *n);
    let layout = match started {
        Some(found) => found.map(|(l, _)| l),
        None => rollback::layout(mountinfo),
    };
    let rollback = match &layout {
        Err(why) => Some(why.clone()),
        Ok(_) if !snapper => Some(
            "snapper isn't set up here, so there are no snapshots (Bindle's \"Btrfs snapshots\" module sets it up)"
                .to_string(),
        ),
        Ok(_) => None,
    };
    let root_dev =
        mountinfo.lines().find(|l| l.split_whitespace().nth(4) == Some("/")).and_then(|l| l.split(" - ").nth(1));
    let encrypted = root_dev.and_then(|r| r.split_whitespace().nth(1)).is_some_and(|d| d.starts_with("/dev/mapper/"));
    json!({
        "rollback": rollback,
        "restore": encrypted.then_some("this computer's disk is encrypted: start the installer from a USB stick instead (see bindle iso)"),
        "imageKept": image_kept,
        "snapper": snapper,
        "snapshotStart": number,
        "bootMenu": false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXT4: &str = "22 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw\n";
    const LUKS: &str = "22 1 254:0 / / rw,relatime shared:1 - ext4 /dev/mapper/root rw\n";

    #[test]
    fn no_btrfs_no_rollback() {
        let s = from_parts(EXT4, "", true, false);
        assert!(s["rollback"].is_string());
        assert!(s["restore"].is_null());
        assert_eq!(s["snapper"], true);
        assert_eq!(s["imageKept"], false);
        assert!(s["snapshotStart"].is_null());
    }

    #[test]
    fn started_from_a_snapshot() {
        let info = "50 1 0:40 / / rw - overlay bindle-snapshot rw\n\
                    45 30 0:30 /@.snapshots/7/snapshot /run/bindle/snapshot/lower ro - btrfs /dev/vda2 ro\n";
        let s = from_parts(info, "UUID=r / btrfs rw,subvol=/@ 0 0\n", true, false);
        assert_eq!(s["snapshotStart"], 7);
        assert!(s["rollback"].is_null(), "{s}");
    }

    #[test]
    fn encrypted_root_refuses_restore() {
        assert!(from_parts(LUKS, "", false, true)["restore"].is_string());
        assert_eq!(from_parts(LUKS, "", false, true)["imageKept"], true);
    }
}
