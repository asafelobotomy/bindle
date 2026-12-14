# Recovery: Roll back, Rebase, Factory Restore

Three ways back when something isn't right, in the Recovery window
(`bindle recovery`, `bindo recovery`) and the terminal (`bindle rollback`,
`bindle rebase`, `bindle restore`). The window runs the same commands and
shows their output; what they do lives in `crates/bindle-core/src/recover/`
(planning, pure), `crates/bindle-run/src/helper/{recover,restore}.rs` (as root)
and `crates/bindle-cli/src/recover_cmd*` (asking and reporting).

| | Stays | Goes | Needs |
|---|---|---|---|
| Roll back | the home folder (`@home`) | system changes since the snapshot, kept aside | Btrfs root in a subvolume (`@`), snapper |
| Rebase | the home folder, packages the user added, Flatpaks, the machine's own settings | changes to the installed packages' config files (kept) | the installer's runs in `/var/log/pacman.log` |
| Factory Restore | nothing on the disk erased | everything | systemd-boot or GRUB, an unencrypted root, about 1.5 GB free |

## Roll back

`bindle rollback [N] [--list]`. The root helper gets only the snapshot number
(`Request::Rollback`); it reads the layout from the mount table itself
(`recover::rollback::layout`) and runs the script `recover::rollback::script`
makes:

1. Mount the filesystem's top (`subvolid=5`), check `<snapshots>/<N>/snapshot`.
2. Rename the root subvolume to `@.bindle-before-rollback-<time>` (never
   deleted here; `bindo rollback-cleanup` does that) and make a writable
   snapshot of N the new `@`. With snapper's directory inside `@`, it moves
   into the new one.
3. Take `subvolid=` off the root's fstab line (the new `@` has another id).
4. When /boot is its own partition (Bindle's default: the ESP), its kernels
   belong to no snapshot: the rolled-back system's own `vmlinuz` go there
   (`/usr/lib/modules/*/pkgbase`) and `mkinitcpio -P` runs in it, or the next
   start would boot a kernel whose modules it hasn't got.
5. A failure part way puts everything back: the old `@`, and /boot's files
   (copied first).

The record is `/var/lib/bindle/rollback.json`. `bindo rollback` and
`rollback-cleanup` come with the snapper module.

**From the boot menu.** With the installer kept on the computer (below), the
menu has "Bindle: Roll back the system": the Arch ISO starts with
`bindle.rollback=1` and runs `bindle rollback --installed-system`, which reads
the layout from the system's fstab (`layout_from_fstab`) and the snapshots
from snapper's `info.xml` files, then runs the same script (the ESP mounted
from fstab's UUID).

## Start an earlier snapshot (from the boot menu)

The `snapshot-boot` module (Snapshots, on by default with snapper, ticked in
What's new where snapper is installed) is for when the system won't start.
GRUB gets a submenu "Start an earlier snapshot (Bindle)", systemd-boot gets
"Snapshot …" entries: the newest snapper snapshots (10 in GRUB, 5 in
systemd-boot), each "N  date  description".

**Starting one.** The entry starts the kernel with
`rootflags=subvol=/<snapshots>/N/snapshot ro bindle.snapshot=N` (the rest of the
command line is the image's own: a UKI's `.cmdline`, or the running one). The
initramfs hook `bindle-snapshot` (`/etc/initcpio/install/bindle-snapshot`, added
to every image by `/etc/mkinitcpio.conf.d/50-bindle-snapshot.conf`; a late hook
with busybox, `bindle-snapshot-root.service` with systemd's) runs
`catalog/files/bindle-snapshot-root.sh`:

1. A bind of the read-only snapshot at `/run/bindle/snapshot/lower` (private,
   so the overlay doesn't show there too) and an overlay on the root with a
   tmpfs upper: what changes stays in memory, gone at the next start.
2. When the snapshot has no modules for the running kernel, the system's own
   root (named by the snapshot's fstab) lends them (a bind mount), and its
   Bindle goes first on PATH (`/usr/local/bin/bindle`), so a snapshot taken with
   an older Bindle can still be kept.
3. A pacman hook in the overlay refuses every transaction (an update would
   change the real system's kernels on /boot); bindleUP refuses too.
4. `/run/bindle/snapshot-boot` (`number=`, `kernel=`, `modules=own|lent|none`).

`systemd.mask=systemd-remount-fs.service` is on the entry's command line: the
snapshot's fstab names `/` with the subvolume it was taken from.

**Keeping it.** `bindle rollback` there defaults to the snapshot started
(the Recovery window shows "Keep this system"); the layout comes from
`rollback::snapshot_start` (the lower mount and the snapshot's fstab), the
list from snapper's `info.xml` files (snapper itself refuses an overlay root),
and the record is written straight into the new root. The restart that
follows is the boot menu's default entry, the rolled-back system: nothing is
left selected (the trap CachyOS users hit with Limine).

**Kernels.** A snapshot starts with an image whose kernel it has modules for:
the boot partition's own (UKIs in `EFI/Linux`, or `vmlinuz-<pkgbase>` +
`initramfs-<pkgbase>.img`), else a kept copy, else today's kernel with its
modules lent (the title says "(today's kernel)"). Copies are kept on the ESP
in `bindle/recovery/<version>/` with `kept.conf`: `bindle boot-menu keep` (pacman
hook before a kernel changes) copies each installed kernel's image when there
is room (size + 32 MiB); `bindle boot-menu prune` (after every transaction)
deletes copies of kernels still installed (pacman owns their vmlinuz) and all
but the newest per kernel package, then updates the menu. With /boot inside
the Btrfs root, GRUB starts each snapshot's own kernel from the snapshot.

**Keeping the menu current.** GRUB's `/etc/grub.d/41_bindle_snapshots` only
sources `/boot/grub/bindle-snapshots.cfg` at each start, so a new snapshot
needs no grub-mkconfig: `bindle boot-menu update` rewrites that file (and the
systemd-boot entries) after every pacman transaction and, through
`bindle-boot-menu.path`, whenever `/.snapshots` changes. `bindle boot-menu
clear` removes the entries and kept kernels. Pure parts:
`crates/bindle-core/src/recover/bootmenu.rs`; the root side:
`crates/bindle-cli/src/recover_cmd/bootmenu.rs`. It replaces grub-btrfs
(retired in 0.1.94), which couldn't start a snapshot writable or with its own
kernel on a separate /boot, and had no systemd-boot or UKI support.

**Testing.** A QEMU/OVMF rig (Arch from pacstrap, GPT image assembled with
sgdisk and dd, serial console autologin, `grub-editenv set next_entry=
"bindle-snapshots>bindle-snapshot-N"` or `bootctl set-oneshot` to pick the
entry): GRUB + UKI with the systemd initramfs, the busybox initramfs, and
systemd-boot.

## Rebase

`bindle rebase [--undo-config ID]`:

- **Stock** is every package named in the installer's pacman runs
  (`pacman -r /mnt …` in pacman.log) plus every package Bindle's record lists.
- Reinstalls (`pacman -S`, not `--needed`) the stock packages that are
  installed, and puts back the ones that were removed (the review lists them:
  one removed on purpose may conflict with what replaced it).
- Resets the stock packages' changed config files (`pacman -Qkk`: size or
  checksum differs; a new modification time alone isn't a change) to the
  package's version from pacman's cache. Each changed copy is kept in
  `/var/lib/bindle/rebase/<id>/`; `--undo-config <id>` puts them back.
  `recover::rebase::KEEP` is never touched: accounts, fstab, crypttab,
  hostname, hosts, locale, vconsole, mkinitcpio, GRUB's defaults, the kernel
  command line, sudoers, the mirror list, machine-id, SSH and saved networks.
  The helper checks each file again (`ResetConfig`).
- A snapper snapshot first, where snapper is set up.
- Applies Bindle's saved selection again (`bindle apply --from … --yes`,
  which asks for the password a second time).

## Factory Restore

`bindle restore`, after typing ERASE (the window asks for it too):

1. The Arch ISO and its signature: downloaded from the Arch mirror when
   online, else the copy kept on the computer; neither: refused.
2. The root helper copies it to `/var/lib/bindle/restore/archlinux-x86_64.iso`
   and checks that copy (`gpgv` against pacman's Arch keyring, a revoked key
   refused): a user's file could change after a check, root's can't.
3. The ISO's kernel and initramfs, a copy of Bindle and `start.sh` go in
   `/boot/bindle-restore/`; a boot entry (`loader/entries/bindle-restore.conf`,
   or GRUB's `/etc/grub.d/42_bindle_restore`) starts the ISO with
   `img_dev=<root> img_loop=<the ISO> copytoram=y`,
   `systemd.mount-extra=<the /boot filesystem>:/run/bindle-restore`,
   `script=/run/bindle-restore/…/start.sh` and `bindle.restore=1`.
4. That entry is the next start's, once: `bootctl set-oneshot`, or for GRUB
   `grub-editenv set bindle_restore=1`, which the entry clears as it starts
   (grub-reboot needs `GRUB_DEFAULT=saved`, which archinstall doesn't set).
5. In the live system, `start.sh` copies Bindle into memory, lets go of the
   disk (the ISO is in memory: `copytoram`) and runs `bindle install`.
   archiso runs a copy of the script from /tmp, so the stage's path is
   written into it (`restore::start_script`). When the install stops after
   the disk was erased (the root's UUID, `img_dev`, is gone), the script
   offers the installer again instead of a restart into an empty disk. With
   `bindle.restore=1` the disk the ISO came from isn't the boot medium to
   protect but the one to offer, pre-selected and marked "this computer's
   disk now" (`livesys::medium::restore_specs`). Nothing is erased until the
   wizard's last question; quitting restarts into the system as it was.

The installer runs a copy of Bindle. A build linked against the system's
glibc (the AUR package) may need a newer glibc than the ISO has
(`arch/pkglist.x86_64.txt`): then this version's static release build
(`bindle-x86_64`, its signed SHA256SUMS checked by the client, the sha256
again by the helper) goes on /boot instead (`recover::live`). On Btrfs the
entry mounts the filesystem's top (`img_flags=subvolid=5`), whatever the
default subvolume is.

Refused: Secure Boot on (the ISO's kernel isn't signed for it), an encrypted root (the ISO's initramfs can't read a file inside
it: use a USB stick), Limine and rEFInd, and GRUB with /boot on Btrfs (GRUB
can't write its environment there, so "once" would be "always").
`bindle restore --cancel` takes the entry away.

**Keeping the installer** (`bindle restore --keep-image on|off`, the window's
switch): a checked copy stays on the computer, for Factory Restore without
the internet and, on Btrfs with snapper, the boot menu's "Roll back the
system" entry. Off deletes the copy, the staged files and that entry.

## Snapshots by hand

`bindle snapshot list|create|delete|settings|set` (uQ Settings' Restore page
runs these):

- `list [--json]` and `settings [--json]` ask snapper as the user first (it
  answers when the config's `ALLOW_USERS`/`ALLOW_GROUPS` let them), then the
  root helper (`Request::Snapshots`, `SnapperSettings`). `--no-ask` exits
  with status 3 instead of asking for the password.
- `create [DESCRIPTION]` takes a `single` snapshot with snapper's `number`
  cleanup and prints its number (`CreateSnapshot`; the description is cut to
  one line of 100 characters).
- `delete N... [--yes]` (`DeleteSnapshots`; never 0, the running system).
- `set KEY VALUE` changes one automatic-snapshot setting
  (`SetSnapperSetting`): `TIMELINE_CREATE` yes/no, `TIMELINE_LIMIT_*` and
  `NUMBER_LIMIT[_IMPORTANT]`. `recover::snapper_config::check` lists what's
  allowed and is checked again as root; nothing else in the config changes.

`bindle recovery --status` prints what this computer allows as JSON
(`recover::status`): `rollback` and `restore` are null or why not,
`imageKept`, `snapper` and `bootMenu` are true or false, `snapshotStart` the
snapshot started from the boot menu (else null). The Recovery window reads the same.

## Testing

Never on the host: `--sandbox <dir>` and `--dry-run` record or print the
commands. In the VM (`tests/vm/`, docs/VM-TEST.md) on a saved install.
