//! Factory Restore: start the Arch ISO from a file on this computer's own
//! disk, copied whole into memory (`copytoram`) so the disk is free to be
//! erased, and open `bindle install` in it. The ISO's kernel, a copy of
//! Bindle and a start script go in a folder on /boot (the boot loader reads
//! the kernel there); systemd mounts that folder in the live system
//! (`systemd.mount-extra`) and archiso runs the start script (`script=`).
//! The boot entry is used once: a restart without installing comes back to
//! the system as it was.

/// The ISO, on the root filesystem.
pub const IMAGE: &str = "/var/lib/bindle/restore/archlinux-x86_64.iso";
/// Kernel, initramfs, Bindle and the start script, on /boot.
pub const STAGE: &str = "/boot/bindle-restore";
/// Where the live system mounts the filesystem holding STAGE.
pub const LIVE_MOUNT: &str = "/run/bindle-restore";
/// systemd-boot's entry file (loader/entries/) and GRUB's menu entry id.
pub fn entry_id(mode: Mode) -> &'static str {
    match mode {
        Mode::Restore => "bindle-restore",
        Mode::Rollback => "bindle-rollback",
    }
}

/// What the live system is started for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// `bindle install`, offering this computer's disk.
    Restore,
    /// `bindle rollback` on this computer's system (when it won't start).
    Rollback,
}

/// Where things are on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Where {
    /// The root filesystem's UUID and type.
    pub root_uuid: String,
    pub root_fstype: String,
    /// The root's Btrfs subvolume (e.g. `@`), when there is one.
    pub root_subvol: Option<String>,
    /// The filesystem /boot is on: its own partition (the ESP), or root.
    pub boot_uuid: String,
    pub boot_fstype: String,
    pub boot_apart: bool,
}

/// A path on the root filesystem as archiso's `img_loop` (relative to the
/// filesystem's top, where a Btrfs subvolume is a directory).
pub fn on_root_fs(w: &Where, path: &str) -> String {
    match &w.root_subvol {
        Some(sub) => format!("/{sub}{path}"),
        None => path.to_string(),
    }
}

/// A path under /boot as the boot loader and the live mount see it: from
/// the top of the filesystem /boot is on.
pub fn on_boot_fs(w: &Where, path: &str) -> String {
    if w.boot_apart { path.strip_prefix("/boot").unwrap_or(path).to_string() } else { on_root_fs(w, path) }
}

/// Where the stage is in the live system (`systemd.mount-extra` mounts the
/// filesystem holding it at LIVE_MOUNT).
pub fn live_stage(w: &Where) -> String {
    format!("{LIVE_MOUNT}{}", on_boot_fs(w, STAGE))
}

/// The live stage a boot entry (a loader entry or GRUB's script) starts:
/// its `script=` word without `/start.sh`.
pub fn live_stage_in(entry: &str) -> Option<String> {
    entry.split_whitespace().find_map(|w| w.strip_prefix("script=")?.strip_suffix("/start.sh")).map(String::from)
}

/// GRUB's script for these entries (grub-mkconfig runs it).
pub const GRUB_SCRIPT: &str = "/etc/grub.d/42_bindle_restore";

/// The kernel command line: the ISO's own options (from its loader entry)
/// plus where the image is, copytoram, the stage mount and the start script.
pub fn options(iso_options: &str, w: &Where, mode: Mode) -> String {
    let mut mount_opts = vec!["ro"];
    // /boot inside a Btrfs root: mount the filesystem's top, where `stage` starts.
    let top;
    if !w.boot_apart && w.root_subvol.is_some() {
        top = "subvolid=5".to_string();
        mount_opts.push(&top);
    }
    let mut words: Vec<String> = iso_options
        .split_whitespace()
        .filter(|w| !w.starts_with("copytoram=") && !w.starts_with("script="))
        .map(String::from)
        .collect();
    words.push(format!("img_dev=/dev/disk/by-uuid/{}", w.root_uuid));
    // img_loop starts at the filesystem's top; without this archiso mounts
    // Btrfs's default subvolume, which a `snapper rollback` changes.
    if w.root_subvol.is_some() {
        words.push("img_flags=subvolid=5".into());
    }
    words.extend([
        format!("img_loop={}", on_root_fs(w, IMAGE)),
        "copytoram=y".into(),
        format!("systemd.mount-extra=UUID={}:{LIVE_MOUNT}:{}:{}", w.boot_uuid, w.boot_fstype, mount_opts.join(",")),
        format!("script={}/start.sh", live_stage(w)),
        match mode {
            Mode::Restore => "bindle.restore=1".into(),
            Mode::Rollback => "bindle.rollback=1".into(),
        },
    ]);
    words.join(" ")
}

/// systemd-boot's entry (loader/entries/ENTRY on the ESP).
pub fn loader_entry(w: &Where, options: &str, mode: Mode) -> String {
    let stage = on_boot_fs(w, STAGE);
    format!(
        "# Managed by Bindle\ntitle   {}\nlinux   {stage}/vmlinuz-linux\ninitrd  {stage}/initramfs-linux.img\noptions {options}\n",
        title(mode)
    )
}

fn title(mode: Mode) -> &'static str {
    match mode {
        Mode::Restore => "Bindle: Factory Restore",
        Mode::Rollback => "Bindle: Roll back the system",
    }
}

/// GRUB's environment variable that makes Factory Restore the next start's,
/// once (`grub-editenv set`). grub-reboot would need GRUB_DEFAULT=saved.
pub const GRUB_ONCE: &str = "bindle_restore";

/// GRUB's menu entries, as a /etc/grub.d script (grub-mkconfig runs it):
/// `entries` is each mode with its kernel options. Factory Restore's is the
/// default while GRUB_ONCE is set, which it clears as it starts.
pub fn grub_script(w: &Where, entries: &[(Mode, String)]) -> String {
    let stage = on_boot_fs(w, STAGE);
    let mut s = "#!/bin/sh\n# Managed by Bindle\nexec tail -n +4 \"$0\"\n".to_string();
    for (mode, options) in entries {
        let id = entry_id(*mode);
        if *mode == Mode::Restore {
            s.push_str(&format!(
                "if [ \"${{{GRUB_ONCE}}}\" = 1 ]; then\n    set default={id}\n    set {GRUB_ONCE}=\n    save_env {GRUB_ONCE}\nfi\n"
            ));
        }
        s.push_str(&format!(
            "menuentry '{}' --id {id} {{\n    search --no-floppy --fs-uuid --set=root {}\n    \
             linux {stage}/vmlinuz-linux {options}\n    initrd {stage}/initramfs-linux.img\n}}\n",
            title(*mode),
            w.boot_uuid
        ));
    }
    s
}

/// The start script archiso runs on the first console, for either mode
/// (the kernel command line says which). archiso runs a copy of it from
/// /tmp, so the stage's place in the live system (`live_stage`) is written
/// in. Bindle is copied into memory and every mount of this computer's disk
/// let go, so the installer may erase it, or the rollback may change it.
///
/// After the installer: while this computer's system is still on the disk
/// (its root's UUID still there), a restart goes back to it. Once it is
/// erased and the install didn't finish, a restart would find nothing to
/// start, so the installer is offered again (it is in memory).
pub fn start_script(live_stage: &str) -> String {
    format!(
        r#"#!/bin/sh
# Managed by Bindle
set -u
stage='{live_stage}'
# Tests run this with stand-ins for the live system's files.
cmdline=${{BINDLE_TEST_CMDLINE:-/proc/cmdline}}
home=${{BINDLE_TEST_HOME:-/root}}
if ! cp "$stage/bindle" "$home/bindle"; then
    echo "Bindle isn't in $stage, so the installer can't open. Nothing was changed."
    printf 'Press Enter to restart into this computer'"'"'s system. '
    read -r _
    systemctl reboot
    exit 1
fi
chmod 755 "$home/bindle"
[ -f "$stage/bindle-gui" ] && cp "$stage/bindle-gui" "$home/bindle-gui" && chmod 755 "$home/bindle-gui"
umount {LIVE_MOUNT} 2>/dev/null
# copytoram: nothing needs the disk the image came from any more.
umount /run/archiso/img_dev 2>/dev/null
for l in $(losetup -nO NAME 2>/dev/null); do losetup -d "$l" 2>/dev/null; done
# This computer's system: the filesystem the image came from.
system=$(tr ' ' '\n' <"$cmdline" | sed -n 's/^img_dev=//p' | head -n 1)
while :; do
    if grep -qw 'bindle.rollback=1' "$cmdline"; then
        "$home/bindle" rollback --installed-system
    else
        "$home/bindle" install
    fi
    ok=$?
    udevadm settle 2>/dev/null
    echo
    if [ -n "$system" ] && [ ! -e "$system" ] && [ "$ok" -ne 0 ]; then
        echo "The install didn't finish, and this computer's old system is already erased:"
        echo "restarting now would leave nothing to start. The installer is still here, in memory."
        printf 'Press Enter to try again, type s for a shell, or r to restart anyway: '
        read -r answer
        case "$answer" in
            s) bash -l ;;
            r) systemctl reboot; exit 0 ;;
        esac
        continue
    fi
    if [ "$ok" -ne 0 ]; then
        echo "That didn't finish. Nothing on this computer's disk was erased: restarting goes back to its system."
    elif [ -n "$system" ] && [ ! -e "$system" ]; then
        echo "The new system is installed. Restarting starts it."
    else
        echo "Nothing more to do here. Restarting goes back to this computer's system."
    fi
    printf 'Press Enter to restart, or type a and Enter to start over: '
    read -r answer
    [ "$answer" = a ] && continue
    systemctl reboot
    exit 0
done
"#
    )
}
#[cfg(test)]
mod tests {
    use super::*;

    fn btrfs_esp() -> Where {
        Where {
            root_uuid: "r-1".into(),
            root_fstype: "btrfs".into(),
            root_subvol: Some("@".into()),
            boot_uuid: "B-1".into(),
            boot_fstype: "vfat".into(),
            boot_apart: true,
        }
    }

    const ISO: &str = "archisobasedir=arch archisosearchuuid=2026-11-01-08-42-25-00 copytoram=n";

    #[test]
    fn btrfs_root_with_an_esp() {
        let w = btrfs_esp();
        let o = options(ISO, &w, Mode::Restore);
        assert_eq!(
            o,
            "archisobasedir=arch archisosearchuuid=2026-11-01-08-42-25-00 img_dev=/dev/disk/by-uuid/r-1 \
             img_flags=subvolid=5 img_loop=/@/var/lib/bindle/restore/archlinux-x86_64.iso copytoram=y \
             systemd.mount-extra=UUID=B-1:/run/bindle-restore:vfat:ro script=/run/bindle-restore/bindle-restore/start.sh \
             bindle.restore=1"
        );
        let e = loader_entry(&w, &o, Mode::Restore);
        assert!(e.contains("linux   /bindle-restore/vmlinuz-linux\n") && e.contains("title   Bindle: Factory Restore"));
    }

    #[test]
    fn boot_inside_an_ext4_or_btrfs_root() {
        let ext4 = Where {
            root_fstype: "ext4".into(),
            root_subvol: None,
            boot_uuid: "r-1".into(),
            boot_fstype: "ext4".into(),
            boot_apart: false,
            ..btrfs_esp()
        };
        let o = options("", &ext4, Mode::Rollback);
        assert!(o.contains("img_loop=/var/lib/bindle/restore/archlinux-x86_64.iso"));
        assert!(o.contains("systemd.mount-extra=UUID=r-1:/run/bindle-restore:ext4:ro script=/run/bindle-restore/boot/bindle-restore/start.sh"));
        assert!(o.ends_with("bindle.rollback=1"));
        let btrfs = Where { boot_uuid: "r-1".into(), boot_fstype: "btrfs".into(), boot_apart: false, ..btrfs_esp() };
        let o = options("", &btrfs, Mode::Restore);
        assert!(o.contains(":btrfs:ro,subvolid=5 script=/run/bindle-restore/@/boot/bindle-restore/start.sh"), "{o}");
        let g = grub_script(&btrfs, &[(Mode::Restore, o)]);
        assert_eq!(live_stage_in(&g).as_deref(), Some("/run/bindle-restore/@/boot/bindle-restore"));
        assert_eq!(live_stage_in("linux /x\n"), None);
        assert!(g.contains("linux /@/boot/bindle-restore/vmlinuz-linux ") && g.contains("--set=root r-1"));
    }

    #[test]
    fn scripts_are_valid_shell() {
        let s = start_script("/run/bindle-restore/bindle-restore");
        assert!(std::process::Command::new("sh").args(["-n", "-c", &s]).status().unwrap().success(), "{s}");
        // archiso runs a copy from /tmp: the stage is named, never `dirname "$0"`.
        assert!(s.contains("stage='/run/bindle-restore/bindle-restore'") && !s.contains("$0"), "{s}");
        let g = grub_script(&btrfs_esp(), &[(Mode::Rollback, "r=1".into()), (Mode::Restore, "a=b".into())]);
        assert!(g.contains("menuentry 'Bindle: Roll back the system' --id bindle-rollback {"));
        // grub-mkconfig prints everything after the header lines.
        assert!(g.contains("\nif [ \"${bindle_restore}\" = 1 ]; then\n    set default=bindle-restore\n"));
        assert!(
            g.contains("    save_env bindle_restore\nfi\nmenuentry 'Bindle: Factory Restore' --id bindle-restore {")
        );
    }

    /// Runs the start script with stand-ins: `runs` is each install's exit
    /// status (the first erases "this computer's system"), `answers` what is
    /// typed. Returns (installs run, restarts asked for).
    fn live(runs: &[u8], answers: &str) -> (usize, usize) {
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("bindle-start-{}-{}", std::process::id(), runs.len() + answers.len()));
        let _ = std::fs::remove_dir_all(&dir);
        let (stage, bin, home) = (dir.join("stage"), dir.join("bin"), dir.join("home"));
        for d in [&stage, &bin, &home] {
            std::fs::create_dir_all(d).unwrap();
        }
        let exe = |p: &std::path::Path, body: &str| {
            std::fs::write(p, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        let system = dir.join("system");
        std::fs::write(&system, "").unwrap();
        let codes: Vec<String> = runs.iter().map(u8::to_string).collect();
        exe(
            &stage.join("bindle"),
            &format!(
                "n=$(cat {d}/count 2>/dev/null || echo 0); echo $((n+1)) > {d}/count\n\
                 rm -f {d}/system\nset -- {codes}\nshift $n\nexit ${{1:-0}}",
                d = dir.display(),
                codes = codes.join(" ")
            ),
        );
        exe(&bin.join("systemctl"), &format!("echo x >> {}/restarts", dir.display()));
        for noop in ["udevadm", "umount", "losetup"] {
            exe(&bin.join(noop), "true");
        }
        std::fs::write(
            dir.join("cmdline"),
            format!("archisobasedir=arch img_dev={} bindle.restore=1\n", system.display()),
        )
        .unwrap();
        let mut child = std::process::Command::new("sh")
            .arg("-c")
            .arg(start_script(&stage.display().to_string()))
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("BINDLE_TEST_CMDLINE", dir.join("cmdline"))
            .env("BINDLE_TEST_HOME", &home)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        std::io::Write::write_all(child.stdin.as_mut().unwrap(), answers.as_bytes()).unwrap();
        assert!(child.wait().unwrap().success());
        let count = |f: &str| std::fs::read_to_string(dir.join(f)).map(|s| s.lines().count()).unwrap_or(0);
        let installs = std::fs::read_to_string(dir.join("count")).map(|s| s.trim().parse().unwrap()).unwrap_or(0);
        let restarts = count("restarts");
        let _ = std::fs::remove_dir_all(&dir);
        (installs, restarts)
    }

    #[test]
    fn a_failed_install_after_the_erase_is_offered_again() {
        // Fails once (disk already erased), Enter tries again, it works, Enter restarts.
        assert_eq!(live(&[1, 0], "\n\n"), (2, 1));
        // `r` restarts anyway; the installer isn't run again.
        assert_eq!(live(&[1], "r\n"), (1, 1));
    }

    #[test]
    fn a_finished_install_or_a_change_of_mind_restarts() {
        assert_eq!(live(&[0], "\n"), (1, 1));
        // `a` starts the installer over before restarting.
        assert_eq!(live(&[0, 0], "a\n\n"), (2, 1));
    }
}
