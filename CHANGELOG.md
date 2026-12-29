# Changelog

## 0.1.122 — 2026-12-29

- A malformed message from another program can no longer cut Bindle off from D-Bus (security update of the zbus library).

## 0.1.121 — 2026-12-28

- **CUDA is offered only where the card can run it.** Ollama for NVIDIA was offered on every NVIDIA card, but the CUDA that Arch ships no longer runs on cards from before the RTX 20 and GTX 16 series, so Ollama quietly used the processor. Those cards are now offered Ollama on Vulkan instead.
- **Ollama on Vulkan.** New in the AI section, for graphics cards that CUDA and ROCm leave out: older NVIDIA cards, Intel, and most AMD.

## 0.1.120 — 2026-12-26

- Updated the D-Bus library (zbus 6.7.0).

## 0.1.119 — 2026-12-22

- **Text from outside, such as a program's message, is shown as plain text.** Before, text written like a web page could make the app load a picture from the internet.

## 0.1.118 — 2026-12-22

- **Scroll bars are thin and stay where you can see them.** Every list shows a thin scroll bar while there is more than fits, in uQ's colours and with room of its own, so it never covers a row. Settings › Look and layouts › Windows in uQ sets how wide it is and whether it hides until you scroll (uQ 0.3.112 or newer).

## 0.1.117 — 2026-12-22

- **Earlier versions of your own files (optional).** A new Snapshots module, `home-versions`, takes a snapshot of the home folder every hour, kept for a day, and one a day kept for a month. uQportal 0.31.0 shows them: right-click a file or folder › Earlier versions, to look at one, copy it out or put it back. Not ticked by default, since snapshots hold on to the space of what you delete or rewrite until they are gone. Needs `/home` on a Btrfs subvolume of its own, as Bindle and archinstall set it up; where it isn't, nothing is changed and Bindle says so.
- **uQ comes with what its new helpers use**: `tesseract` with English (Copy text, Super+Shift+T), `noise-suppression-for-voice` (Clear voice for the microphone) and `hyprpicker` (the colour picker), for uQ 0.3.111. Brightness of a monitor on a cable uses `ddcutil`, which the external monitor brightness module installs where Bindle sees such a monitor.

## 0.1.116 — 2026-12-22

- **Changed preferences stand out.** On Bindle's page in uQ Settings, a preference that isn't at its default is tinted, and a button beside it says what the default is and puts it back.
- Every problem this app can report has a way out in uQ's Settings › Problems: a button that fixes it, a page to open or a command to copy. A crash record can be read only by you.

## 0.1.115 — 2026-12-21

- **Bindle rests when nothing happens.** An open Bindle window kept most of a processor core busy on uQ, even idle on a page: KDE's theme code swapped Bindle's control style for its own, whose progress bars animate while hidden. Bindle now keeps the style it was made for, and an idle window uses no processor time.
- **Bindle opens kyko on uQ.** When Bindle needs a terminal of its own (first login, What's new, Undo, "Continue in a terminal"), it now opens kyko, uQ's terminal, first on uQ. On other desktops kyko is used if it's installed and none of the terminals before it is. A terminal set in `$TERMINAL` still comes first.

## 0.1.114 — 2026-12-14

- **uQ's boot splash.** A new uQ desktop module, `boot-splash`, ticked in What's new on uQ systems: starting up and shutting down show your uQ theme's colours with your uQ wallpaper in a card, the uQ logo and three dots, instead of lines of text, and a disk password is asked on the same screen. Needs uQ 0.3.100 (the "Framed" splash).
  - Installs Plymouth and puts its initramfs hook right after `udev` or `systemd` (a mkinitcpio.conf.d drop-in that leaves your HOOKS line alone), so an encrypted disk's password is asked on the splash.
  - Adds `quiet splash loglevel=3 rd.udev.log_level=3 systemd.show_status=auto` wherever the kernel line lives: `/etc/kernel/cmdline` (made from the running line when UKIs are used without one), GRUB's default line and systemd-boot's entries (not the snapshot ones). Words already there stay as they are.
  - Sets Plymouth's theme to uQ's and draws the first splash (Graphite until uQ passes on your theme), which rebuilds the initramfs. After that uQ redraws it by itself when your theme or uQ wallpaper changes.
  - Taken out again: `run0 /usr/local/lib/bindle/splash-cmdline remove` takes `splash` off the kernel line.

## 0.1.113 — 2026-12-14

- **Btrfs installs get Snapper again, with every profile.** The installer's Disk page promises "Btrfs, with snapshots you can roll back to (Snapper)", but archinstall (4.5) ignores the snapshot setting in a config file: it compares the subvolume name `@`, a string there, with a path, finds no default root and skips Snapper without a word. Only the Desktop, Gaming and Developer profiles got snapshots, from Bindle's own `snapper` module; a Minimal install (and a Factory Restore reinstall with it) had none, so Roll back and the snapshot boot menu had nothing to offer. The installer now adds the `snapper` module whenever it lays the disk out as Btrfs, unless it's unticked on the Apps page.

## 0.1.112 — 2026-12-14

- **scdr's scheduler is now scx_uQ.** scdr 0.10.0 renamed scx_devbox to scx_uQ (package `scx-uq-bin`, unit `scx_uq.service`). The scdr module installs and enables the new name, and removes `scx-devbox` or `scx-devbox-bin` once `scx-uq-bin` is in. The two don't conflict, so the AUR helper never stops at a question halfway. Needs scdr 0.10.0.

## 0.1.111 — 2026-12-14

From an audit of Factory Restore, run end to end in a virtual machine set up like a uQ one (GRUB, Btrfs with `@`, the ESP on /boot).

- **Factory Restore opens the installer again.** After the restart the Arch installer started, then stopped with "cp: cannot stat '/tmp/bindle'": archiso runs a copy of the start script from /tmp, and the script looked for Bindle next to itself. It now names the folder Bindle put on /boot. The boot menu's "Bindle: Roll back the system" had the same fault. A start script left on /boot by an older Bindle is rewritten at the next boot-menu update.
- **A failed install after the erase is offered again.** When the install stopped after the disk was erased (a lost connection, a mirror down), the installer said "Restarting goes back to this computer's system" and restarted into an empty disk, with the installer gone. Now it says the old system is already erased and offers to try again (it is still in memory), a shell, or a restart anyway. Before anything is erased, or after a finished install, Enter restarts as before; `a` starts over.
- **The installer finds its image whatever Btrfs's default subvolume is.** The entry mounts the filesystem's top (`img_flags=subvolid=5`): after a `snapper rollback`, which changes the default subvolume, archiso looked for the image in the wrong place.
- **Bindle runs in an older installer.** The installer runs a copy of this computer's Bindle, which an AUR build links against this system's glibc; an installer from before a glibc update (the copy kept for offline use, or one released just before) couldn't run it. Bindle now checks the installer's glibc and, when it's older than Bindle needs, puts this version's static release build there instead (downloaded with its signature checked). Offline with no static build, Factory Restore says so instead of restarting into an installer that can't open.
- **Secure Boot is checked first.** The Arch installer isn't signed for Secure Boot, so with it on the restart failed at the firmware. Factory Restore now refuses with what to do, and `bindle recovery --status` (the Recovery window, uQ Settings' Restore page) says why.

## 0.1.108 — 2026-12-13

- **One CPU scheduler: scdr's own.** The scdr module now installs scx_devbox with scdr and starts it at boot; scdr switches its mode as you work (gaming while a game runs, power saving on power-saver, throughput while the screen is locked) and Settings › Scheduling › Scheduler pins a mode or goes back to the kernel's own scheduler. Needs scdr 0.9.0.
  - The third-party scheduler modules are retired: `scx-schedulers` (bpfland via scx_loader), `scdr-sched-ext` (LAVD and bpfland picked by scdr) and `scdr-devbox`. What's new offers to clean them up: scx_loader is turned off and Bindle's scheduler picks file goes. The scx-scheds package stays until you remove it.

## 0.1.107 — 2026-12-11

- **Printing runs only when something prints.** With no printer, cups-browsed, Avahi and CUPS ran from boot to shutdown: the Printing module enabled cups-browsed, which pulled Avahi and CUPS up and kept them there. Now nothing printer-related starts at boot. CUPS starts when an app prints or asks for printers and stops about a minute later; Avahi starts when something looks for a printer or a `.local` name.
  - cups-browsed is no longer installed or enabled (it only adds printers shared by CUPS servers older than 2.2), and is turned off where Bindle enabled it.
  - Avahi gets its D-Bus name without starting at boot. Before, with only its socket, Add printer found no network printers until something else started Avahi.
  - CUPS's web page is off and finished jobs' files aren't kept for a day: either one kept CUPS running for good. `cupsctl WebInterface=yes` brings the page back (uQ Settings › Printers does it from its button).
  - A CUPS that shares no printers no longer announces them, so its every start doesn't wake Avahi. Turning sharing on (`bindo printer-sharing on`) announces them again.

## 0.1.106 — 2026-12-11

- **Settings page looks like uQ's own.** An icon on every setting row in its uQ Settings page, and Open Bindle in the page header.

## 0.1.105 — 2026-12-11

From a review of every system file Bindle writes, checked against a real uQ machine's boot log.

- **Settings take effect when they're applied, not at the next start.** Sysctl files (hardening, writeback, zram), udev rules, systemd drop-ins and tmpfiles kernel knobs are now loaded right after Bindle writes them (`sysctl -p`, `udevadm control --reload`, `systemctl daemon-reload`, `systemd-tmpfiles --create` for `w` lines only). Before, "Changed since it was set up" in What's new and any module added later did nothing until a restart. A load that fails is reported and never fails the apply.
- **Taking hauler off no longer leaves pacman unable to download.** "Package downloads through hauler" pointed pacman's `XferCommand` and makepkg's `DLAGENTS` straight at `/usr/bin/hauler`: once hauler was removed, every download failed, hauler's reinstall included, and on a first apply pacman was set to use hauler before hauler was installed. Both now use hauler while it is there and curl the moment it isn't.
- **earlyoom spares the desktop.** Arch's settings only protect init, systemd, Xorg and sshd, so under memory pressure earlyoom could end Hyprland, the uQ shell, greetd or PipeWire, and with them the whole session. A drop-in (`earlyoom.service.d/50-bindle.conf`, so `/etc/default/earlyoom` stays the package's) protects the compositor, shell, login screen, D-Bus and audio, and prefers a browser tab or a compiler when it has to choose.
- **Printer discovery has one mDNS stack.** With Private DNS (or systemd-resolved for any reason) next to printing, resolved and Avahi both answered mDNS, and Avahi warned "another mDNS stack… unreliable" at every start. The printing module turns resolved's mDNS off; Avahi keeps it.
- **No Wi-Fi region warning at every start.** wireless-regdb's udev rule failed for each Wi-Fi card while `/etc/conf.d/wireless-regdom` named no country. "Wi-Fi rules for your country" now names the same country there as in its modprobe file.
- **Docker's published ports answer this computer only, and its logs rotate.** Docker writes firewall rules ahead of UFW, so `-p 8080:80` was open to the whole network whatever the firewall said. A new `/etc/docker/daemon.json` (only when there is none) sets `"ip": "127.0.0.1"` and the rotating `local` log driver; `-p 0.0.0.0:8080:80` still opens a port on purpose.
- **Btrfs noatime is checked properly.** "Don't record when files are read" counted as done as soon as any line of `/etc/fstab` had `noatime`, such as an ext4 data drive's, and then never touched the Btrfs lines. It now looks at the Btrfs lines themselves, changes nothing once they all have it, and remounts every Btrfs mount, not only `/`.
- New for Gaming: **No slowdown for split-lock games** (`kernel.split_lock_mitigate = 0`, as SteamOS does).
- New for Developer: **Room for file watchers** (1024 inotify instances per user instead of 128).
- New for Privacy: **No location from nearby Wi-Fi** (GeoClue's Wi-Fi and IP lookups off).

## 0.1.104 — 2026-12-11

- **The system's upkeep jobs stay out of your way** (`background-jobs`, on everywhere): Btrfs scrub and balance, TRIM, the package cache clean-up, manual pages, `pkgfile`, snapshot clean-up, the keyring sync, `locate`'s index and ClamAV's daily signature update run in one background group (`background.slice`) that only gets the CPU when nothing else wants it (`CPUWeight=idle`). systemd has such a group for user sessions but none for the system: units that asked for `background.slice` (oysterAV's checks) landed in a group with as large a share as every desktop app together. oysterAV 0.20.2 ships the same group for its own checks.
- **Btrfs balance really runs weekly.** The timers' own files say monthly, and the weekly period in `/etc/default/btrfsmaintenance` only reaches them through `btrfsmaintenance-refresh`, which nothing ran: on an existing system the balance never ran at all. Bindle now runs it once and turns on its watcher (`btrfsmaintenance-refresh.path`), so a change to that file takes effect by itself.
- **A scrub no longer takes the whole disk.** It read at 1.1 GB/s for three minutes on an NVMe drive, where the idle IO priority it asks for does nothing; it is capped at 400 MB/s per device (about nine minutes for 200 GB).
- **A stale grub-btrfs link goes.** Removing grub-btrfs for "Start an earlier snapshot" left `grub-btrfsd.service` switched on, pointing at nothing; only such dangling links are removed.

## 0.1.102 — 2026-12-10

- **"Open What's new" opens What's new, not Bindle's whole setup.** After bindleUP applied the ticked What's new items by itself, the optional ones (17 new privacy and security extras since 0.1.93, for example) were counted against the apply bindleUP had just made, so they vanished unseen: the notification still said "21 to review", but the window found nothing and showed the full setup (Welcome, Profile, Choose…) in its place. Optional items now count as new from the last What's new *you* went through (applied or skipped in the window, the terminal or uQ Settings; stored as `reviewed` in `~/.local/state/bindle/whats-new.json`), else from the Bindle that first set the computer up. bindleUP's own apply no longer counts as looking.
- **What's new opened by itself is only What's new.** Opened from bindleUP, its notification, or `bindle whats-new`: with nothing picked the button is Close, and Not now, Skip this version and Close all close the window. With nothing new it says so ("Nothing new: this computer has everything Bindle would set up for you") instead of starting the setup; only a computer Bindle never set up gets a "Set up Bindle" button. The optional group is now "New since you last looked", and the header counts from the version you last reviewed.
- bindleUP's Container apps check no longer reports "couldn't check (unrecognized subcommand 'box')" when the installed bindaru predates boxes (0.1.24); the same run usually updates it.

## 0.1.101 — 2026-12-10

- **"Ask before new USB devices work" no longer stops USBGuard from starting.** Bindle wrote its input-device rules (`/etc/usbguard/rules.d/50-bindle-input.conf`) readable by everyone, and usbguard-daemon refuses to start while any rules file is: the service failed at every boot, so no USB device was being checked at all. The file is now root-only (0600); What's new rewrites it on existing systems, and the catalog check rejects any usbguard file that isn't.
- **The boot check no longer warns about a kernel that boots the classic way.** With one kernel in a unified kernel image and a second one (`linux` next to `linux-zen`) on mkinitcpio's default `vmlinuz` + initramfs preset, every kernel update printed "no boot image holds the installed kernel": a `/boot/vmlinuz-<kernel>` that matches the installed kernel now counts as its boot image.
- **Btrfs maintenance also balances, weekly and lightly** (`btrfs-maintenance`, now "Btrfs scrub and balance"): it hands back blocks that are nearly empty (at most 10% used), so a Btrfs disk can't end up with every block handed out while `df` still shows tens of GB free, the state in which metadata can no longer grow and writes fail.

## 0.1.100 — 2026-12-10

- **Factory Restore and "Keep the installer on this computer" work again.** They stopped with "the ISO's signature isn't a good one by a key of Arch's" on every try, with a perfectly good download: archlinux-keyring (20261204) ships pacman's Arch keyring ASCII-armored, and gpgv, which checks the ISO, only reads binary keyrings, so it found no Arch key at all. Bindle now turns an armored keyring into a binary one (in a private temporary folder, removed afterwards) before checking. Checked against the real 2026.12.01 ISO.
- When the check does fail, the message now says why: a damaged download, a key pacman's keyring doesn't have, or an expired or revoked key.

## 0.1.99 — 2026-12-10

- **The daily update check is a background job.** `bindo update-notify` now runs `bindleup --check` in the background slice with idle CPU and disk priority (`CPUWeight=idle`, `Nice=19`, `IOSchedulingClass=idle`) and `MemoryHigh=1G`, the setting uQ's apps share for background jobs. A check unit an older Bindle wrote is updated on its next run.
- **The notification's Update button keeps its window.** It started the update window inside the check's own systemd unit, which ends when the check returns, taking the window with it (and it would have run at the check's priority). Under systemd the window now starts as an app of its own (`systemd-run --user`, in `app.slice`).

## 0.1.98 — 2026-12-10

- **bindleUP updates apps from other distros' packages** (new stage `boxes`, "Container apps"): when bindaru 0.1.24+ installed a .deb or .rpm app in one of uQ's Distrobox boxes (`uq-ubuntu`, `uq-fedora`), bindleUP checks the boxes with the other network checks (`bindaru box updates`), lists what is new, and updates them as you with `bindaru box upgrade` (packages and the vendors' own update sources inside the box). No boxes, no stage. uQ's bar counts these updates too. `--skip boxes` leaves it out.
- apt's and dnf's narration inside a box follows the quiet-output rules: unpacking and setting up show on the status line, errors stay.

## 0.1.97 — 2026-12-10

- **GutCheck in the Developer profile** (`gutcheck`, ticked with Developer on a desktop): repo health for everything in `~/Projects`, from the AUR's `gutcheck-bin`. Bindle runs `gutcheck --cli setup --uq`, which sets the workspace folder, turns GutCheck's own tray icon off and scans hourly at idle priority with a systemd user timer. uQ's bar gets a GutCheck icon with a dot when a repo needs you (work only on this computer, errors, failing CI). `gutcheck --cli setup --uq --off` stops the timer.

## 0.1.96 — 2026-12-10

- **bindleUP's terminal output is short and readable.** pacman, paru, makepkg and mkinitcpio no longer narrate every step on your terminal: their steps, package tables, download progress, compiler output and install-script hints stay out of sight, while warnings, errors and notices (`:: uQ was updated…`) are still shown. What is happening right now (`… upgrading glibc`, `… building kyko`) shows on one line that is redrawn. Stages with nothing to do no longer get a heading, and the end is a short summary (failures first, then what was done, then one line for everything up to date). Replayed against real runs, a 4,000-line update now shows about 20 lines. The update window's log follows the same rules.
- **The whole output is still kept**, every line, in `~/.cache/bindle/upgrade-<time>.log` (now for terminal runs too; the end of the run says where). `bindleup --verbose` shows it all as it comes, like before.
- Hyprland being within uQ's tested range is no longer shown as a note: it goes with "enough room; power is fine".

## 0.1.95 — 2026-12-09

- **Your computer's name stays off networks, for everyone** (`network-quiet`, on in every profile): DHCP no longer sends the hostname and IPv6 uses temporary addresses that change. What's new sets it up on existing systems. The Privacy add-on's `network-privacy` now only adds the per-network wired address.
- **Ask before new USB devices work** (`usbguard`, ticked by the Privacy add-on): what is plugged in when Bindle runs is allowed; anything new stays off until you allow it, and uQ asks "Allow this device?" (uQ 0.3.89+). Devices that are only a keyboard or mouse always work, so a new keyboard can't lock you out. People in `wheel` may allow devices; it starts with the next restart. The policy is never written empty.
- **Flathub: verified apps only** (`flathub-verified`, off unless picked): Flathub's verified subset. Apps already installed from Flathub that aren't verified stop updating; the note says how to undo it.

## 0.1.94 — 2026-12-09

- **Start an earlier snapshot from the boot menu.** When an update leaves the system unable to start, the boot menu now lists the newest snapper snapshots: a "Start an earlier snapshot (Bindle)" submenu in GRUB, "Snapshot …" entries in systemd-boot, with UKIs or a plain kernel and initramfs. The one you pick starts as it was, and whatever changes while it runs stays in memory, so trying one costs nothing. To keep it, run `bindle rollback` there or press "Keep this system" in the Recovery window; a plain restart goes back to the normal system. New module `snapshot-boot` (Snapshots), on by default with snapper and ticked in What's new where snapper is installed.
- **The kernel from before each kernel update is kept** on the boot partition (`bindle/recovery/`, one per kernel package, only when there's room), so a snapshot from before the update starts with the kernel it was taken with. A snapshot with no kernel of its own left borrows today's kernel and its modules.
- While a snapshot started from the boot menu runs, pacman and bindleUP refuse to change it: nothing would last, and an update would change the real system's kernels.
- `bindle rollback` works from such a snapshot, defaulting to it, and `bindle recovery --status` says `snapshotStart` and `bootMenu`.
- grub-btrfs is retired in favour of `snapshot-boot` (it couldn't start a snapshot writable, or with its own kernel when /boot is a separate partition).

## 0.1.93 — 2026-12-09

- **A Privacy add-on.** The wizard's add-ons now offer Privacy next to Gaming and Developer, built from what Tails, Whonix, Kicksecure and secureblue do by default and kept to what an everyday desktop lives with. It ticks Proton's apps (VPN, Mail, Pass, Authenticator and the Drive command line), Tor Browser, Mullvad Browser, Signal, KeePassXC, Metadata Cleaner, Firefox without telemetry, and these settings:
  - **Tell networks less about you** (`network-privacy`): your computer's name stays out of DHCP, IPv6 uses temporary addresses, and each wired network sees its own stable random address (Wi-Fi already did, with `wifi-mac-privacy`).
  - **Private DNS** (`private-dns`): systemd-resolved takes over lookups and oysterAV sets Quad9 over DNS-over-TLS with LLMNR off; change or undo it in oysterAV › Security › Firewall.
  - **WebRTC** (`webrtc-privacy`): oysterAV's browser policy keeps your local and real address out of video calls.
  - **Authenticated time** (`nts-time`): chrony sets the clock from NTS servers (Cloudflare, Netnod, PTB), two of which must agree; systemd-timesyncd is turned off.
  - **No crash memory dumps** (`no-coredumps`): a crashed app's memory, which can hold passwords and messages, isn't kept on disk.
- **A Privacy category** with the rest, one tick away: LibreWolf, Tor for other apps (tor, torsocks, nyx), OnionShare, SimpleX Chat, Session, BleachBit, Cryptomator, VeraCrypt, Mullvad VPN, and no NetworkManager connectivity checks. What's new offers them all to existing systems, unticked.
- **Fix: a module that needs an AUR module waits for it.** Its root commands and services ran before the AUR packages were built, so on a fresh setup "Browser downloads through hauler" ran `hauler browser install` before hauler was there. They now run after the AUR step, as the AUR module's own do.

## 0.1.91 — 2026-12-09

- **bindleUP reviews AUR updates and holds the risky ones.** Before the AUR stage it diffs each update's recipe (PKGBUILD, install script and the rest) against the recipe of the version you have, straight from the AUR's history, and checks the lines the update adds with the same rules as bindaru's review. An update whose new lines pipe a download into a shell, call sudo, decode hidden text or write outside the package is held back and named (`held back: foo's new recipe needs a look: … see bindle review foo`); everything else updates as before. Nothing is asked and it's still one password. Softer findings (no checksum, plain HTTP, a new install script, eval) are only mentioned.
- **`bindle review`** lists what is held; `bindle review foo` shows the findings and the diff and lets that exact recipe through on the next run (`--allow` without asking, `--json`). A later change to the recipe is reviewed again.
## 0.1.90 — 2026-12-09

- **The update window no longer freezes while the AUR builds.** A package whose build prints thousands of lines a second (grub copying its source tree, for one) made bindleUP's window "Not Responding": every line sent the whole 400-line log to the window, which couldn't keep up. Output now reaches the window at most about seven times a second, so it stays responsive and ends on the newest line; the full log is still saved to `~/.cache/bindle/upgrade-<time>.log`. The build itself no longer waits on the window either.
- serde 1.0.230 (1.0.229 was yanked).

## 0.1.89 — 2026-12-07

- **uQ's own icon packs.** Three new modules in Icon packs, `icons-uq-ring`, `icons-uq-island` and `icons-uq-line`, install uQ's own icons from the AUR (`uq-icons`, CC0): Ring (uQ's default), Island and Line, each drawn in every uQ theme's colours and changing with the theme. uQ Settings' icon pack gallery installs them by these ids. Papirus's description no longer calls it uQ's default.
- Security: serde_json 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
- uQ's shared kits are current: uq-theme 1.2.0 and uq-consts 1.2.0 (inside a Flatpak, uQ's theme and folders are found on the host, where uQ writes them), and the Settings page is checked against uQ 0.3.85.

## 0.1.88 — 2026-12-06

- **uQ wallpapers.** A new `uq-wallpapers` module in uQ desktop installs uQ's own wallpaper collection from the AUR: 46 pictures anyone may use freely (CC0), photos from Wikimedia Commons and paintings from the Cleveland Museum of Art, in collections for times of day, seasons, landscapes, sea, cities and paintings. It is pre-selected with uQ, and What's new offers it ticked on uQ systems.

## 0.1.87 — 2026-12-06

- **Bindle downloads through Hauler.** When Hauler is installed, Bindle's own downloads (release files, bindleUP's self-update, `bindle recover` restores) go through `hauler curl`, so they show in Hauler. Without Hauler, Bindle uses curl as before.
- **New opt-in module "pacman and makepkg through Hauler"** (`hauler-system`, Downloads, off by default). It sets pacman's XferCommand and makepkg's DLAGENTS to `hauler curl`, and turns on Hauler's "From the system" hand-off. pacman then downloads one package at a time (its parallel downloads don't apply to XferCommand), while each package uses Hauler's segmented download. Remove the module to go back.
- **New module "Browser downloads through hauler"** (`hauler-browser`, Downloads, opt-in, needs Hauler 0.3.1). It installs Hauler's extension into Chromium, Chrome, Brave, Vivaldi and Edge from this computer (`hauler browser install`, signed with the computer's own key, no web store) and lets your browsers reach Hauler (`hauler browser connect`). Browser downloads then follow Hauler's "From the browser" setting.

## 0.1.85 — 2026-12-06

- **Event sounds for every app on uQ.** uQ's essentials now include libcanberra, so GTK and other apps that play event sounds use the sound pack chosen in uQ Settings › Sound › Sounds (uQ 0.3.81's six sound packs).
- **Update notifications have a sound:** Bindle's reminders ask for the sound theme's update sound (`software-update-available`), which uQ's packs have.

## 0.1.84 — 2026-12-06

- **Icon packs.** A new Icon packs category offers nine popular packs: Papirus, Breeze, Adwaita and Tela Circle from the Arch repositories, and Tango, Colloid, Qogir, WhiteSur and Kora from the AUR. Each one's description gives its licence. Tango is the only public-domain one (like CC0); the others are free licences (GPL, LGPL, CC-BY-SA), installed as their own packages. uQ Settings › Appearance › Cursor and icons installs them with one click. They are not offered in What's new.
- **`bindle apply --only --with <module>`** applies exactly those modules (and what they need), without a profile or the default modules, and adds them to your saved selection instead of replacing it.

## 0.1.83 — 2026-12-06

- **uQexec, uQ's Windows app support.** The new `uqexec` module (uqexec-bin from the AUR) is one of uQ's apps, pre-selected on first login, and What's new offers it to existing uQ setups. Open a Windows `.exe` or `.msi` and uQexec installs it in a Wine folder and sandbox of its own, with its programs and their icons in the app menu. Apps run on Wine, or Proton for games, and see only Documents, Downloads, Pictures, Music and Videos unless you allow more. It brings Wine (about 1 GB with Mono and Gecko).

## 0.1.82 — 2026-12-06

- **USB drive formats installs ntfsprogs.** Arch moved the programs that format, rename and repair NTFS drives (mkfs.ntfs, ntfsfix, ntfslabel) out of `ntfs-3g` into `ntfsprogs`, so the module stopped giving them. It now installs `ntfsprogs` with `exfatprogs` and `dosfstools`, and What's new offers it ticked on systems that have `ntfs-3g`. `ntfs-3g` itself is no longer needed: the kernel opens NTFS drives (uQ prefers its newer driver, which keeps a hibernated Windows drive read-only). An installed copy stays.

## 0.1.81 — 2026-12-05

- **One broken prebuilt package no longer holds up the rest of bindleUP.** When a prebuilt package's download failed its checksum check (kyko-bin 1.4.3 on the AUR had a wrong one, since fixed), bindleUP stopped the AUR stage there: the other prebuilt packages went in, but none of the waiting AUR updates did. Now the AUR helper's updates go ahead, and the app whose prebuilt failed is updated from source as before. The stage still shows the failure.
- **What's new carries on past an AUR package that didn't build.** It stopped at that step and left the rest undone. When nothing was removed (the installed app stays), it now applies the other items and leaves that one for the next run, which says so.

## 0.1.80 — 2026-12-05

- Errors, codes and ids have a Copy to clipboard icon beside them that copies exactly what they say (uQ's uq-copy kit).

## 0.1.79 — 2026-12-04

- **Go on works after Bindle updates itself.** When a run updated Bindle, the update window couldn't start the new Bindle ("Couldn't open the new window: No such file or directory"), so the rest of the run (rebuilds, uQ, config files, What's new) stayed waiting. The window restarted itself through the path Linux keeps for the running program, which names the old, deleted file ("/usr/bin/bindle-gui (deleted)") once pacman has put the new one in its place. Bindle now starts the file that is at that path now, everywhere it starts itself again. The fix is in the Bindle that does the updating, so the update to 0.1.79 itself can still stop there once: close the window and run bindleUP again.

## 0.1.78 — 2026-12-04

- **A choice looks the same as everywhere in uQ.** In Bindle's window the category shown and a filter that is on are a solid fill in the accent colour with a frame, and the one under the pointer or the keyboard is the same fill and frame seen through. The More filters menu follows it (uQ's `UqPick`, from `uq-consts` 1.1.0). Profile and app cards keep their tick marks.

## 0.1.77 — 2026-12-04

- `bindle-bin` keeps its licence under `/usr/share/licenses/bindle-bin`. 0.1.76 said so, but was built before the shared -bin packaging change reached Bindle's release workflow.
- The release's `SHA256SUMS` matches the package the -bin build publishes.

## 0.1.76 — 2026-12-04

- **bindleUP stops compiling uQ's apps.** Until now only the apps in your saved selection moved to their prebuilt packages, so an app installed any other way (kyko, hauler, emobie, noti-fi, XZram and the rest on a typical uQ system) was still built from source on every update: most of an hour. bindleUP's AUR stage now swaps every installed source build that has a prebuilt package (`uq` for `uq-bin`, `kyko` for `kyko-bin`, and so on) before anything else, whether or not it has an update waiting. Each one is a download checked against its sha256, and all of them go in as one pacman transaction that takes the source package out as the prebuilt one goes in, or changes nothing. Later updates of those apps are downloads too. Eight apps swapped in 42 seconds on a test system.
- A source build of Bindle itself takes `bindle-bin` when it updates first, instead of compiling the new Bindle.
- **scdr and its scx_devbox scheduler install prebuilt** (`scdr-bin`, `scx-devbox-bin`), like the other apps.
- Catalog: `prebuilt` names source-to-prebuilt pairs a module's `package_conflicts` doesn't already give.
- `bindle-gui --version` and `--help` answer on the terminal. Without a display they used to abort before printing anything.
- `bindle-bin` keeps its licence under `/usr/share/licenses/bindle-bin` (uQ's shared -bin packaging).

## 0.1.75 — 2026-12-03

- **The uQ developer setup clones every uQ app.** uQword, uQbit and uqportal were missing from the list it clones into `~/Projects`; a system that already has the setup gets the three at its next What's new.
- `bindleup --version` prints the version instead of "unexpected argument".

## 0.1.74 — 2026-12-03

- **The update window applies the new Bindle's What's new.** When a run updates Bindle from the AUR, the window now hands over to the new Bindle by itself, with the same password: it checks again and goes on, so What's new comes from the new release's catalog instead of the old one saying "as Bindle set it up". The same happens when Bindle updates first. Before, the window kept the old Bindle (What's new stayed one release behind on every run that updated Bindle) or waited for a click on Go on.
- **AUR updates skip the apps' test suites.** bindleUP builds with `--nocheck` (paru and yay through `--mflags`, and its own makepkg path), so a `check` in makepkg.conf no longer runs each app's whole release test suite on every update; the release CI already ran it.
- The Bindle row no longer says "this copy can't update itself" for the AUR's Bindle: the AUR update brings it.

## 0.1.73 — 2026-12-03

- **uQ's apps install prebuilt: nothing compiles.** Each uQ app module now installs the app's `-bin` AUR package (`uq-bin`, `bindle-bin`, `kyko-bin`, `noti-fi-bin`, `uqview-bin` and the rest), the release's own build of the same source package, so first-login setup and bindleUP download them instead of compiling for most of an hour. A system with the source packages swaps each for its `-bin` once, through What's new: the `-bin` is downloaded first and the source package goes only when it is in. A `-bin` counts as its app everywhere Bindle checks (`uq-bin` is uQ), and bindleUP updates `bindle-bin` first like `bindle`. scdr stays a source build for now. A module swapping its package keeps its repo fallback (uqbit's engine).

## 0.1.72 — 2026-12-03

- **Kate (KWrite) and Marknote are hidden on uQ.** uQword is uQ's text editor and Markdown notes app, so the two KDE modules no longer show on uQ. They stay available on other desktops, and copies already installed stay installed.
- **Desktop notifications move to zbus 6.** bindleUP's "update ready" notification uses zbus 6; zbus 5's split-out crates were flagged unmaintained, and `deny.toml` now ignores no advisories. Building Bindle now needs Rust 1.89.
- **No more AppImage.** Bindle installs from the AUR (`bindle`), or from the static binary that `install.sh` fetches on a live ISO; the AppImage build and its release asset are gone.

## 0.1.71 — 2026-12-03

- **oysterAV is part of the core.** With oysterAV 0.10.0, Bindle turns its tamper protection on (the guard that keeps the scanners running, the root-owned quarantine, the one recorded off switch) and adds oysterAV to pacman's `HoldPkg`, so pacman asks once more before removing it. If oysterAV disappears while its protection is still on, bindleUP puts it back. Nothing stops an administrator: `oyst-cli protection off` turns protection off, and after that a removal stays a removal, as with any other package.
- **Catalog:** a `pacman` value starting with `+` adds to a list option and keeps what was there; `kept_while` names the file checks under which a module's missing package is put back.

## 0.1.70 — 2026-12-03

- **bindleUP updates Bindle first again.** When other AUR updates had to go in an order (a uQ app waiting for the new uQ), Bindle waited too, so the old Bindle did the whole run and its older catalog found nothing in What's new. Now only a partner Bindle itself needs makes it wait, and if it does update later in a run, the new Bindle applies What's new once the run is done, with the same password.
- **uQ's new apps come with bindleUP.** On a system with uQ, apps a Bindle release adds to uQ (uQword, uqportal, uQ Tasks) are ticked in What's new, so bindleUP sets them up; other optional extras are still only listed.
- **Faster AUR updates.** Build tools installs sccache, and bindleUP's AUR builds use it, so an app's update recompiles mostly its own code (roughly half the time for a new version). Packages from one recipe (xzram and xzram-gui) build in one run. Each stage that takes 10 seconds or more says how long it took.

## 0.1.69 — 2026-12-02

- **uQ Tasks, uQ's task manager.** The new `uqtasks` module installs it from the AUR (uqtasks 0.2.0): apps and processes grouped by app with CPU, memory and graphics use, End task, a Performance view with a graph for every device, and scdr's priorities (scdr 0.6.0 adds Show in uQ Tasks to its page and widget). It is one of uQ's apps, pre-selected on first login, and What's new offers it to existing uQ setups. `uq-dev` clones its repo too.

## 0.1.68 — 2026-12-02

- **uqportal, uQ's own file picker.** A new uQ desktop module (pre-selected on uQ) installs `uqportal` from the AUR and runs `uqportal enable`, so Firefox, Brave, Electron and Flatpak apps that ask for a file or an Open with choice get uQ's dialogs: uQ's theme, search, previews, and copy, paste, rename and trash like a file manager. What's new offers it to existing uQ setups; `uqportal disable` goes back.

## 0.1.67 — 2026-12-02

- **PDFs open in uQview on uQ, and Okular is no longer installed there.** uQview 0.2.0 reads PDFs (pages, zoom, find, contents, thumbnails, links, passwords), so uQ's everyday apps leave Okular out, as they already leave out Gwenview and KCalc. The `uqview` module makes uQview the app for PDFs when none is set or the app is Okular (which Bindle chose for PDFs before); a different app you picked stays. Okular already installed stays installed; remove it in bindaru if you don't want it.

## 0.1.66 — 2026-12-02

- **uQword is uQ's text editor**, in place of KWrite and Marknote. The new `uqword` module (from the AUR) is one of uQ's apps, pre-selected on first login; `text-editor` (KWrite) and `marknote` are no longer part of uQ's set, though both stay in the catalog for other desktops and anyone who wants them. uQword becomes the app for text files unless one other than KWrite, Kate or Okular's viewer was chosen. What's new offers it to existing uQ setups.

## 0.1.65 — 2026-12-02

- **Screen recording on uQ.** uQ 0.3.56 records the screen on Shift+Print (an area, a window or the whole screen, stopped from the bar) with `gpu-screen-recorder`, which uQ's essentials now install. uQ also draws its own area picker for screenshots now, so `slurp` is no longer installed for uQ; a copy you already have stays. What's new offers it to existing uQ setups.

## 0.1.64 — 2026-12-02

- **Dolphin's right-click menu, noted.** uQ 0.3.55, oysterAV 0.7.1, crumbs 0.8.7 and kyko 1.3.5 each add an entry to Dolphin's right-click menu: Set as wallpaper on pictures, Scan with oysterAV on files and folders, Uninstall with crumbs… on AppImages and launchers, and Open in kyko on folders. They arrive with the packages from the AUR; Bindle's module notes and What's new now say where to find them.

## 0.1.63 — 2026-12-02

- **One keyring on uQ.** uQ 0.3.57 keeps every saved password, KDE apps' too, in GNOME Keyring, which its login screen unlocks. The new `one-keyring-uq` module (on by default with uQ) takes out the KDE Wallet lines `kwallet-at-login-wm` added to greetd's and ly's login files, so no second wallet opens at login, and `kwallet-at-login-wm` no longer applies on uQ. `kwallet-pam` stays installed; nothing else is removed.
- **No playerctl with uQ.** uQ 0.3.57's shell drives the media keys itself, so uQ's essentials no longer list playerctl. A copy already installed stays. (brightnessctl was never Bindle's on uQ: it was uQ's own dependency, and leaves with uQ 0.3.57 as an orphan bindleUP clears.)

## 0.1.62 — 2026-12-01

- **Programs are looked up with uQ's shared kit.** The CLI, the task runner and bindleUP each had their own "is this program on `PATH`" code. They now use `on_path` from uQ's `uq-fs` kit (`crates/bindle-core/src/uq_fs.rs`, pinned in `uq/native.toml`), the same code the other uQ apps use. Nothing changes in how Bindle looks or behaves.
- CI: the settings page job and the tag-on-release job are uQ's shared workflows, called from here.

## 0.1.61 — 2026-11-30

The five things the audit of Bindle, bindleUP and bindaru left as they were, now addressed (with bindaru 0.1.13).

- **bindleUP updates AUR packages without paru or yay.** A system with no AUR helper (put together by hand, or with AUR packages installed in bindaru, which needs none) had its AUR stage skipped, so those packages never updated. bindleUP now checks them against the AUR itself and builds the newer ones with makepkg: what a build needs comes from the repositories through the run's root helper, as dependencies the Orphans stage clears. One password, nothing new left installed. A package that needs another AUR package which isn't installed is named and left as it is.
- **Bindle, bindleUP and bindaru never change packages at the same time.** bindaru's helper now takes the lock Bindle's helper holds. Whichever starts second stops at once and says the other is at work.
- **uQbit's downloads always have a scanner.** uQbit 0.7.0 scans finished downloads with oysterAV, or with ClamAV when oysterAV isn't installed. The uQbit module now installs ClamAV and starts its signature updates, so the scan works whichever you chose.
- `scripts/check-family.sh` and the `family` workflow compare the points where Bindle and bindaru meet (uQ kit versions, the lock, the password policy, the launchers each opens of the other, where AUR recipes come from) on every change and weekly. `docs/FAMILY.md` has the new sections.

## 0.1.60 — 2026-11-30

From an audit of Bindle, bindleUP and bindaru as a set: each keeps to its own job, and they hand work to each other. The map is in `docs/FAMILY.md`.

- **What you remove stays removed.** A package Bindle installed that you later took off, in bindaru or with pacman, was reported as a missing piece, and came back by itself the next time bindleUP applied a change to its module. Bindle now treats it as your choice: `bindle status` and Settings › Bindle list it under "You removed", and What's new leaves it out and says so. Applying your setup again by hand still installs it.
- **bindleUP is in the app menu.** The updater had a bar icon, a notification and a command, but no launcher of its own. "bindleUP" now opens the update window (or bindleup in a terminal where the window can't start), and bindaru's "Open bindleUP" uses it from uQ Settings.

## 0.1.59 — 2026-11-30

- **Video and music players no longer close the moment sound starts after Bindle installs RealtimeKit.** Since 0.1.54 Bindle (and so bindleUP) installs rtkit on systems that lacked it. The desktop portal reads RealtimeKit's limits once, when it starts, and in a session that began before rtkit was there it kept telling apps the realtime time limit is 0. Every app that plays sound through PipeWire itself (reelo, mpv) set that limit and was killed by the kernel as soon as its audio thread went realtime: the window closed about a second after opening, with nothing in the log but `status=9/KILL`. The RealtimeKit module now restarts the portal when it answers 0, so the fix needs no logout. If this is happening to you now, logging out and in (or `systemctl --user restart xdg-desktop-portal`) also ends it.

## 0.1.58 — 2026-11-29

- **bindleUP applies What's new itself.** `bindle whats-new` no longer has to be run after an update: the run's last stage applies the new and changed modules of this Bindle (what `bindle whats-new --yes` applies), with a Bindle snapshot first so `bindle undo` reverts it. Only optional extras are left for `bindle whats-new`, where you pick them.
- **bindleUP asks nothing.** No list to confirm at the start, no y/n question, no pacman or paru prompt, no build-file review and no pager. Every question is answered yes: packages that conflict with a new one are removed as pacman proposes, firmware updates are installed, orphaned packages are removed. `bindleup --choose` brings the list back. Three safety stops stay: Arch news that asks for a manual step, a big upgrade on low battery, and a failed snapshot hold the package upgrade and say so at the end, without asking.
- **One password for the whole run.** The password is asked once at the start and covers every root step to the end. paru's own password prompts (run0 or sudo, one per package) are gone from What's new and `bindle apply` too: its pacman calls go through the run's root helper. When Bindle updates itself mid-run, the new Bindle takes the running helper over instead of asking again.
- **A newer Bindle from the AUR goes first.** When Bindle is installed as a package and the AUR has a newer one, bindleUP updates it before anything else and carries on as the new Bindle, so its new modules and fixes apply in the same run.

## 0.1.57 — 2026-11-29

- **Bindle no longer removes a package before its replacement exists.** When a module installed from the AUR replaced an installed package, Bindle removed the old one first and built the new one afterwards. If the build failed, both were gone: that is how a system lost uQbit's engine when `qbittorrent-enhanced-nox-bin` failed its checksums. The replacement is now built first; only when it has built is the old package removed and the new one installed. A replacement that can't be built leaves the old package in place, and the rest of the setup carries on.
- **uQbit keeps the engine you have.** An installed `qbittorrent-enhanced-nox` (the source build) or Arch's `qbittorrent-nox` already gives uQbit what it runs, so Bindle no longer swaps it for the prebuilt binary. 0.1.56 did, which gained nothing on a system that had already built it.
- **uQbit always gets an engine.** The prebuilt engine is a third-party AUR package, and one of its source files changed upstream without its checksum being updated. When it can't be built, Bindle installs Arch's own `qbittorrent-nox` in its place and says so. uQbit works the same with it; only the Enhanced fork's own extras (banning leeching clients) are absent. If your system lost its engine to 0.1.56, run Bindle again (`bindle whats-new` or bindleUP) to get one.

## 0.1.56 — 2026-11-28

- **uQbit's engine no longer compiles during setup.** The uQbit module built qBittorrent Enhanced Edition's headless engine from source (`qbittorrent-enhanced-nox`), the longest step of a first setup and the likeliest to fail. It now installs `qbittorrent-enhanced-nox-bin`, the Enhanced project's own release binary of the same engine, in seconds. On a system that has the source build, Bindle swaps it for the binary the next time it applies (bindleUP does this); torrents and settings are untouched, as they live in uQbit's own profile.

## 0.1.55 — 2026-11-28

Fixes from a first-install audit: a fresh Arch system set up from the Bindle ISO with the uQ desktop.

- **A first setup that installs uQ is planned for uQ.** Bindle planned for the desktop it found, and before the setup that is the plain Hyprland archinstall leaves. So a new uQ system also got CopyQ, a Satty screenshot key, VLC and mpv, and the qt6ct theme settings with their own mouse pointer, all things uQ replaces. The plan now uses the desktop a chosen module is about to install.
- **The installer replaces what its choices conflict with.** archinstall's Hyprland brings dunst, so the pre-reboot setup skipped noti-fi and the first login had the wrong notification service. `install-target` now applies with `--replace-conflicts`, as an interactive apply offers to.
- **One app that fails to build no longer stops the setup.** When an AUR package failed, the apply stopped at that step: no login screen, no `uqctl setup`, no services. Bindle now finishes the setup without the modules that need the failed package, then says which ones were left out and to run Bindle again for them. A desktop's own package failing still stops, as nothing after it could work.
- **uQ is not taken for KDE Plasma.** uQ's Qt integration pulls in `plasma-workspace` as a dependency, which was Bindle's sign of Plasma. Every uQ system counted as "uQ and Plasma": Konsole, Gwenview and the other Plasma apps were installed and modules for non-Plasma desktops were skipped. Plasma is now recognised by `plasma-desktop`.
- **noti-fi takes over notifications during the installer too.** `notify takeover --now` needs a running session and failed before the first boot, leaving a manual step. Without a session Bindle now runs `notify takeover`, which takes effect at login.
- **Text files and PDFs open in the right app on uQ, Hyprland and other window managers.** Nothing chose a default, so a text file opened read-only in Okular and a PDF in the browser. Text files now open in KWrite and PDFs in Okular (Papers on GTK desktops), unless you have chosen an app already.
- **The Developer profile no longer installs uQ on other desktops.** Its uQ developer setup is for uQ systems only and is skipped elsewhere, but the uQ desktop it requires stayed in the plan. A module that was only pulled in by another now goes when that one is skipped.
- **"Missing pieces" no longer lists commands that run on every apply.** A setup command with no check of its own is planned each time, so the Bindle page and `bindle status` reported steps "would run again" on a system where nothing was missing.

## 0.1.54 — 2026-11-27

- **RealtimeKit for audio is set up on every desktop, not only where Bindle installed PipeWire.** rtkit was part of the PipeWire module, which Bindle skips when archinstall already set up PipeWire, and archinstall doesn't install rtkit, so those systems logged "RTKit error: ServiceUnknown" in every session and ran audio at normal priority. rtkit is now its own module, **RealtimeKit for audio** (`audio-realtime`, in the Desktop, Gaming and Developer profiles, and pulled in by the PipeWire module). What's new offers it on systems set up before.
- **`bindle status` prints a summary.** It listed each step's full command line, so a setup command that is a shell script printed the whole script. It now prints one line per kind of step with what it covers (`Run 3 setup commands: A friendlier terminal shell, …`); `bindle status --json` still lists every step.

## 0.1.53 — 2026-11-27

- **bindleUP clears Bindle's old AppImage copies of apps that now come from the AUR.** Before 0.1.49 Bindle installed some apps as AppImages in `~/.local/bin` with a `bindle-<app>.desktop` launcher. Once the AUR package is installed, that old copy was a second entry in the app menu, and with `~/.local/bin` first on `PATH` it ran instead of the package. The Bindle apps stage now finds those copies, and launchers whose AppImage is gone, and removes them (asked, default yes). An old copy no package replaces yet stays.

## 0.1.52 — 2026-11-27

- **ReShadeLinux and qbit Plugin Manager are back, from the AUR.** Both are now AUR packages (`reshadelinux-bin` and `qbit-plugin-dl-bin`, their release AppImages unpacked, so no FUSE is needed), so Bindle offers them again with every other uQ app from the AUR. A copy Bindle installed as an AppImage before goes once the package is in. What's new offers them on systems set up before.

## 0.1.51 — 2026-11-26

- **bindleUP never installs an app version its partners aren't ready for.** uQ and its apps now say in their packages which versions of each other they work with (`conflicts=('uq<0.3.41')`, from uQ's new `compat/family.toml`). Before the AUR stage, bindleUP reads each update's new relations from the AUR and holds back one that can't be met yet, for example an app that needs an oysterAV release not on the AUR yet, or a uQ that would break an app with no update for it yet. Everything else still updates, and the stage says what waits and for what (`held back: …`). Partners updating in the same run go in the order pacman needs (uQ before the app that needs the new uQ), so paru never stops half way on a conflict.

## 0.1.50 — 2026-11-26

- **oysterAV's module installs everything its checks run.** It now also installs unhide (hidden processes and ports) and Lynis (the hardening audit). oysterAV runs those as root from the distro packages only, so without them the checks were missing, and oysterAV tried to build its own copy of unhide, which failed its runtime setup.

## 0.1.49 — 2026-11-26

- **Bindle offers uQ's apps from the AUR only.** Every app by asafelobotomy that Bindle installs comes from its one AUR package (crumBS and romforge as their prebuilt `-bin` packages, so no Rust or Node toolchain is needed); nothing comes from a GitHub release any more, and the catalog tests refuse a release pin of uQ's own apps or two packages of the same app.
- **Bindle itself moves to its AUR package.** The new `bindle` module (in the Desktop, Gaming and Developer profiles, next to the AUR helper) installs the `bindle` AUR package, then points `/usr/local/bin/bindle` and `bindle-gui`, the copy the installer made, at `/usr/bin`, so `bindle`, `bindleup`, `bindo` and the login hooks keep working by the same paths and Bindle updates with the rest of the AUR. Before the build it removes the installer's copies of the files the package ships (uQ Settings' page, bindleUP's bar icon, the problem codes), which pacman would otherwise refuse as conflicts; if the build fails, they come back. What's new offers it on systems set up before. `first-login refresh` and `remove --purge` leave the package's files alone.
- **ReShadeLinux and qbit Plugin Manager leave Bindle for now.** They were the last two apps Bindle installed as AppImages from GitHub; they come back once their AUR packages are up. A copy you already have stays installed.
- The AUR package no longer runs the test suite while it builds (CI tests every release), which roughly halves its build time during setup.

## 0.1.48 — 2026-11-26

- **A password typed into the terminal no longer turns up after bindleUP.** bindleUP asks for the password in polkit's dialog, but nothing read the terminal meanwhile, so a password typed there (before the dialog had opened, or after self-update's second dialog) stayed in the terminal's input queue: it echoed into pacman's output and, when bindleUP ended, landed at the shell's prompt, where Enter ran it as a command and saved it in the shell's history. Now the terminal doesn't echo while the dialog is up, and what was typed into it then, or during the unattended run, is thrown away when the helper starts, before each pacman question on the terminal (so a stray `y` can't answer one) and when bindleUP ends. `bindle apply` and the other commands that ask for the password do the same. bindleUP also says to type the password in the dialog, not the terminal.

## 0.1.47 — 2026-11-26

- **Snapshots by hand: `bindle snapshot`.** List the system's snapper snapshots, take one now (`bindle snapshot create "Before the party"`), delete old ones, and see or change how many automatic snapshots snapper keeps (`bindle snapshot settings`, `bindle snapshot set TIMELINE_LIMIT_DAILY 7`). Changes ask for the password once; only the automatic-snapshot settings can be changed this way. uQ Settings' new Restore page uses these.
- **`bindle recovery --status`** prints, as JSON, which of Roll back and Factory Restore this computer allows and why not, whether the installer is kept, and whether snapper is set up, so uQ Settings can show only what works here.

## 0.1.46 — 2026-11-26

- **One AUR app that can't install no longer keeps the others out.** Bindle installs the chosen AUR apps in one paru run, and paru stops the whole run at the first failure, so one broken package left every app after it uninstalled ("`paru -S … emobie av-morning-star romforge-bin` failed (exit status: 1)"). When that run fails, each app now gets its own run (and one more try), and the step names only the ones that didn't go in.
- **emobie installs from the AUR after an earlier Grant.** emobie's Grant, used from its AppImage or a build, copied its polkit action into `/usr/share/polkit-1/actions` without a package owning it; the AUR package ships the same file, so pacman refused it as a conflict. The emobie module now removes that copy before the AUR step when no package owns it (emobie 0.9.7 stops making it).

## 0.1.45 — 2026-11-26

- **bindleUP's bar icon shows on Bindle installed from its release.** The icon had the same `[requires] bins = ["bindle"]` condition that hid uQ Settings' Bindle page until 0.1.43: uQ looks it up in `/usr/bin` only, so with Bindle in `/usr/local/bin` the icon stayed hidden (`uqctl integrations list`: "hidden: needs /usr/bin/bindle"). `first-login install` and `refresh` now write the icon without it, like the page. Updating to 0.1.45 with bindleUP fixes it by itself, since the new Bindle writes its uQ files again.

## 0.1.44 — 2026-11-25

- **A failed AUR build no longer hides what happened.** paru builds AUR packages one after another and fails the whole run when any one of them fails, so a single broken build made bindleUP's AUR stage say only "`paru -Sua …` failed (exit status: 1)", with paru's own error long scrolled past. The stage's result now names the packages that didn't upgrade (`not upgraded: kyko 0.2.2-1 → 1.3.2-1`), and in the update window and uQ Settings, where paru's output comes line by line, it adds paru's error and makepkg's (`packages failed to build: … (A failure occurred in check().)`).
- **What did upgrade still counts.** The packages paru upgraded before the failure used to count as not upgraded, so the uQ stage said "no uQ update" after uQ itself had just been upgraded from the AUR, and skipped `uqctl setup --apps`; the reboot check missed them too. bindleUP now compares the installed versions after a failed stage and treats those packages as upgraded.

## 0.1.43 — 2026-11-24

- **uQ Settings' Bindle page shows on Bindle installed from its release.** The page asked uQ to show it only while `/usr/bin/bindle` exists, which is true for the AUR package but never for Bindle in `/usr/local/bin` (the live-ISO and release install), so uQ kept it hidden. `first-login install` now writes the page without that condition (`first-login remove --purge` takes it away), and also installs Bindle's problem codes (`/usr/share/uq/diag/bindle.toml`), so `uqctl explain BINDLE-…` and Settings › Problems know them there too.
- **The page and bar icon follow Bindle's updates.** bindleup replaced only the programs, so the page, bindleUP's bar icon, the launcher and the password message stayed as the first install wrote them. A new `bindle first-login refresh` (root) writes them again without touching the login hooks, and bindleup runs it after Bindle updates itself. On a machine updated to 0.1.43 by an older Bindle, run `sudo bindle first-login refresh` once.
- **What's new offers uQview** to setups made before Bindle 0.1.31, when it joined uQ's apps. It becomes the app for pictures only if you haven't chosen one.

## 0.1.42 — 2026-11-23

- **One source for uQ's shared values.** Bindle now vendors uQ's uq-consts 1.0.0: the window's `Theme` is uQ's `UqThemeBase.qml` (same colours, shape, type and motion as every uQ app, with Bindle's desktop-palette fallbacks off uQ), and bindle's uQ settings page and widget folders come from `uq_consts.rs`, with a test that they match. uq-theme moves to 1.1.0, so tokens' `motion` block (uQ's Reduce motion setting) is honoured. CI checks every vendored kit with uQ's single `scripts/check-uq-native.sh` and `uq/native.toml`, replacing the two separate check scripts.

## 0.1.41 — 2026-11-22

- **Zsh comes with its plugins.** The Zsh module now also installs zsh-autosuggestions, zsh-syntax-highlighting and zsh-history-substring-search, which kyko 1.1 loads (with a saved history, a completion menu and Up/Down history search) when your own .zshrc doesn't. A new optional **fzf-tab** module (Terminals & shells, from the AUR) turns zsh's completion menu into a fuzzy search with previews. What's new offers it to Zsh users.

## 0.1.40 — 2026-11-22

- **A failed update step shows on uQ's Problems page.** When a bindleUP stage fails (the system packages, the AUR, Flatpak…), in a terminal, the update window or uQ Settings, bindleUP writes it to your journal as `BINDLE-004` under the name `bindle`. uQ 0.3.36 reads it there, so Settings › Problems and `uqctl log` list it, and `uqctl explain BINDLE-004` says what to do. Older uQ versions ignore it.

## 0.1.39 — 2026-11-22

- **bindleUP stops rebuilding the same AUR packages on every run.** rebuild-detector flags a package when one of its files links a library that isn't there; for a package that ships prebuilt files (codeql, nvidia-580xx-utils with its optional GTK 2 panel) a rebuild changes nothing, so every bindleUP run rebuilt them again, and rebuilding the driver package regenerated the boot images each time. After the Rebuilds stage bindleUP now looks again and remembers each package the rebuild didn't clear, at that version (`~/.local/state/bindle/rebuild-stuck.json`). That version isn't rebuilt again; it is listed under Rebuilds instead, with `checkrebuild -v` to see why. A new version of the package is tried again.
- **One snapshot pair per bindleUP run.** With snap-pac installed, a run used to leave a pre and post snapshot for every pacman call (each AUR install and rebuild too): about ten per run, so snapper's number limit kept only a few runs of history. bindleUP now takes one "bindleup" pre snapshot before the packages stage and its post after the last stage, and snap-pac skips its own snapshots for the pacman calls in between (`SNAP_PAC_SKIP`). If the run is cut short, the root helper still takes the post as it exits. Without snap-pac the run gets the same pair in place of the single snapshot it had.
- **The last checks see what the rebuilds changed.** After rebuilds ran, uQ, config files, orphans, services and Reboot are planned again from a fresh look, so a rebuilt DKMS module or a regenerated boot image is checked before Reboot says whether restarting is safe.

## 0.1.38 — 2026-11-22

- **Bindle's problems show in uQ.** Bindle now uses uQ's shared uq-diag module (`crates/bindle-core/src/uq_diag.rs`, uq-diag 1.0.1). A crash of `bindle`, bindleUP or the Bindle window leaves a crash record that uQ 0.3.35 lists on Settings › Problems with a report to copy. Bindle's warnings and errors have codes (`BINDLE-001` the window couldn't open, `BINDLE-002` a background task such as the daily update check failed, `BINDLE-003` a setting in upgrade.toml was ignored), explained in plain words by `uqctl explain` and the Problems page from `/usr/share/uq/diag/bindle.toml`. Under systemd (the update-check timer) Bindle writes uQ's log format so the journal files warnings as warnings; in a terminal its messages are unchanged. CI checks the vendored copy matches the release, and a test keeps the codes and the list in step.

## 0.1.37 — 2026-11-22

- **kyko is uQ's terminal.** kyko (from the AUR) is back in the catalog under Terminals & shells and is pre-selected with uQ's own apps in place of kitty, which leaves uQ's essentials. uQ opens kyko on SUPER+Return and falls back to kitty where kyko is not installed; a kitty you already have stays. What's new offers it to existing uQ installs.

## 0.1.36 — 2026-11-22

- **Bindle, bindleUP and Recovery move like the desktop.** Hover and press colours fade in 100 ms instead of snapping, and fades, slides and toasts use uQ's shell speeds (100, 140 and 220 ms) with an ease-out curve instead of a mix of 100 to 200 ms and linear easing. The speeds are `Theme.motionFast`, `motionBase`, `motionSlow` and `Theme.easing`, matching uQ's `shell/core/Motion.qml`.

## 0.1.35 — 2026-11-21

- **uQbit, uQ's torrent app.** A new `uqbit` module (Downloads, from the AUR) runs qBittorrent Enhanced Edition's headless engine (qbittorrent-enhanced-nox, replacing a plain qbittorrent-nox) in the background with a window that follows the uQ theme; no qBittorrent window is installed. uQ pre-selects it in place of qBittorrent. It becomes the app for magnet links and .torrent files unless something other than qBittorrent already has them, and can sit beside the qBittorrent modules. It also installs Python, which qBittorrent's search plugins need. What's new offers it on upgrade.

## 0.1.34 — 2026-11-21

- **The windows follow uQ's theme without polling.** Bindle, bindleUP and Recovery used to check uQ's theme file once a second; they now use uQ's shared uq-theme module (`crates/bindle-gui/src/uq_theme.rs`, uq-theme 1.0.0), which watches the file and also catches uQ swapping the whole theme folder.
- AppStream metadata (`io.github.asafelobotomy.bindle.metainfo.xml`), so software centres show Bindle; the desktop entry lists one main category (`System;`).

## 0.1.33 — 2026-11-21

- **One update window at a time.** Clicking uQ's Bindle bar icon again (or running `bindleup --gui` twice) opened a second update window that could start a second update while the first ran. A second start now brings the open update window forward; the Recovery window works the same way.
- **uQ developer setup** also clones uQview, kyko and AV Morning Star into `~/Projects`.

## 0.1.32 — 2026-11-20

- **AUR updates finish in the update window again.** When the window updated AUR packages, paru's password-free `sudo` started a second Bindle window instead of passing the pacman command on, so the AUR step sat waiting for that window, and its Qt messages ("Failed to register with host portal", "QWaylandTextInputv3::disableSurface") filled the window's output. paru's `sudo` now runs `bindle` itself, and `bindle-gui` never opens a window when started that way.

## 0.1.31 — 2026-11-20

- **uQview is uQ's picture viewer.** A new `uqview` module (from the AUR) is one of uQ's apps, pre-selected on first login: it views pictures in uQ's theme, marks up screenshots and sets a picture as the wallpaper, and becomes the app for pictures unless you already chose one. On uQ the everyday apps no longer include Gwenview. A Gwenview Bindle installed earlier stays; remove it with crumBS if you don't want it.

## 0.1.30 — 2026-11-20

- **reelo is uQ's media player.** uQ pre-selects reelo (from the AUR) instead of VLC and mpv, and makes it the default for video and music unless another player was chosen. What's new offers it to uQ users upgrading. Other desktops keep the VLC and mpv module.

## 0.1.29 — 2026-11-20

- **No system-config-printer on uQ.** uQ's Settings now has its own Printers page, so the printer settings window is its own module (Printing & scanning), installed with Printing only on desktops without one: not on uQ, Plasma or GNOME. Systems that already have it keep it. The Printers page comes with uQ 0.3.25.

## 0.1.28 — 2026-11-20

- **bindleUP in uQ's bar.** A bindleUP icon in the Status island shows how many updates are ready; click it for the list, Update… and Check now (a middle click opens the update window). A new preference, "Show the bindleUP icon" (Preferences → uQ bar in uQ Settings, `bar_icon` in upgrade.toml), shows it only when updates are ready (the default) or always. Every check now saves what it found, and `bindle updates` reads it without the network. Hiding the icon needs uQ 0.3.22; an older uQ always shows it.

## 0.1.27 — 2026-11-20

- **asafelobotomy's apps come from the AUR.** emobie, appOFholding, hauler, AV Morning Star, romforge (`romforge-bin`), scale_tail and XZram are installed from the AUR like uQ, noti-fi, scdr and crumBS already were, so the AUR stage of bindleUP keeps them up to date and Bindle no longer pins their GitHub releases. appOFholding, hauler and XZram keep their package names, so the copies Bindle installed update in place. What's new offers the change for each; the emobie, romforge, AV Morning Star and scale_tail AppImages Bindle put in `~/.local/bin` are removed once the package is in (only while Bindle's own menu entry for them is still there).

## 0.1.26 — 2026-11-19

- **bindleUP rebuilds AUR packages by itself.** Packages a library update broke are rebuilt with paru (no review, no question), named in the Rebuilds row, in the terminal, the window and uQ Settings alike; the window and uQ Settings now update the AUR too, instead of leaving it to a terminal.
- **No false "don't restart yet" on unified kernel images.** A system whose mkinitcpio presets write UKIs (or with UKIs on the EFI partition) keeps no `initramfs-*.img` in /boot, so that is no longer reported missing. When boot images or DKMS modules really are missing, they are built without a question, and the row says "builds the missing … then restart".
- **emobie starts at login again.** Pinned to emobie 0.9.2, which rewrites a login entry that pointed at a file name an update had removed, and to appOFholding 0.12.2, whose updates now move an app's URL handlers and login entries to its new file name.

## 0.1.25 — 2026-11-19

- **No more CopyQ error popups on uQ.** uQ keeps its own clipboard history (uqlip, Super + Shift + V), so Bindle no longer sets up CopyQ there. A CopyQ it installed earlier is offered for clean-up in What's new and `bindle plan`, which ends its "Command copyq onClipboardChanged, exit code 1" notifications.

## 0.1.24 — 2026-11-19

- **bindleUP asks once, then runs by itself.** At a terminal it first lists what it would update (packages, AUR, apps, Flatpak, rebuilds, firmware, orphan clean-up), all switched on: Enter starts, numbers switch items off. Questions that default to "no" (an Arch news post asking for a manual step, upgrading on battery) are asked in the same place. After that comes the one password and no more y/n, no pacman prompts and no AUR build-file review; problems are listed at the end. An unattended run now waits when the snapshot failed, instead of upgrading without one. `--yes` still skips the list.
- **Newer romforge.** Pinned to romforge 0.20.0, which also opens ROMs from your file manager and brings the command line and app closer together. Its uQ window rules match DuckStation, Azahar and PPSSPP by the app IDs they set (plus a second rule for six more emulators), and the AppImage can add its games to uQ search from Settings (your own files, removable).

## 0.1.23 — 2026-11-18

- **bindleUP's AUR bridge trusts fewer package files.** `pacman -U` through the one-password bridge now only takes a plain package file (not a link) owned by you or root that group and others can't write, so a package dropped in `/tmp` by another account is refused.

## 0.1.22 — 2026-11-18

- **Faster `list`, `detect`, `plan` and `status`.** `bindle list` no longer inspects the machine, so it prints at once (`bindle list --here` adds the drive modules and the "n/a here" marks). The other commands run their system probes (pacman, lsblk, id, getent, systemd-detect-virt) side by side, read package groups (`pacman -Sgg`, the slowest probe) only when something asks for them, and keep that answer in `~/.cache/bindle/package-groups` until a sync database changes.

## 0.1.21 — 2026-11-18

- **Newer appOFholding.** Pinned to appOFholding 0.12.1, which only checks uQ's theme while its window is showing.

## 0.1.20 — 2026-11-18

- **bindleUP asks for the password once.** The root helper now starts before the first stage (when anything needs it), and what used to ask on its own goes through it: the AUR helper's `sudo pacman` calls (a per-run socket, `pacman` only, package files only for `-U`), Flatpak's system installation and fwupd's updates. Start it, enter the password, walk away (`--yes` also answers pacman's and the AUR's own questions). A run that replaces Bindle itself still asks a second time, in the new Bindle.
- **bindleUP starts faster.** Its look at the system ran every check one after the other; the network ones (Bindle's release, the news, `checkupdates`, the AUR, Flatpak, fwupd) and the local ones now run side by side, as do the closing looks (`checkrebuild`, `dkms`, orphans, failed units). AUR builds use all cores (`MAKEFLAGS=-jN`) when nothing else sets it.
- **A short "What's new in Bindle X.Y.Z" after Bindle updates.** The first time a newer Bindle opens (the wizard, the update window after bindleUP replaced Bindle, or the terminal), a popup lists up to four highlights of that release, taken from this changelog, with "Open What's new" for the per-item review and "Dismiss". It shows once per version, never on a fresh install, and bindleUP's notification carries the same summary.

## 0.1.19 — 2026-11-18

- **oysterAV installs chkrootkit too**, next to ClamAV and rkhunter, so its scans have all three rootkit and malware scanners.
- **Newer romforge.** Pinned to romforge 0.18.1.

## 0.1.18 — 2026-11-17

- **Newer hauler, XZram and appOFholding.** Pinned to hauler 0.2.1, XZram 0.7.1 and appOFholding 0.12.0; all three now follow the uQ theme.

## 0.1.17 — 2026-11-17

- **oysterAV installs by default on desktop, gaming and developer profiles**, along with ClamAV and rkhunter, and starts the signature updater (`freshclam`), so its first scan has something to check against. A boot-guard status recipe was added.
- **Newer romforge and AV Morning Star.** Pinned to romforge 0.18.0 and AV Morning Star 0.4.3, which follows the uQ theme.

## 0.1.16 — 2026-11-17

- **A module Bindle retired no longer breaks a selection saved before.** Selections saved by Bindle 0.1.8 to 0.1.10 list the ArtCraft apps (pdfcraft, photocraft, wordcraft…) that 0.1.11 retired; every command that read the file (`bindle whats-new`, `bindle status`, `apply --from`, bindleUP's setup check) stopped with "unknown module `pdfcraft`" or, in bindleUP, said "nothing from Bindle to compare". Retired ids are now skipped; a name that never existed is still an error.

## 0.1.15 — 2026-11-17

- **bindleUP no longer holds the restart for the kernel copy kernel-modules-hook keeps.** After a kernel upgrade, the running kernel's modules stay as a copy no package owns; bindleUP counted it as an installed kernel, said "don't restart yet: nvidia isn't built for" it and offered a build that can't work (its headers are gone). It now ignores that copy for DKMS and boot-image checks, and treats it as the sign the running kernel was replaced, so the reboot line says so.

## 0.1.14 — 2026-11-17

- **bindleUP checks unified kernel images.** The Reboot stage reads the kernel inside each UKI on the EFI partition and flags one that holds a kernel which is no longer installed (the leftover "previous" image that broke a boot), or an installed kernel no image holds ("don't restart yet", then `mkinitcpio -P`). Same rule as the boot guard; it works without `objcopy` and through the root helper when the partition is root-only.

## 0.1.13 — 2026-11-17

- **Newer appOFholding and emobie.** appOFholding 0.11.0 can add an AppImage from a link and go back to an earlier version from uQ Settings; emobie 0.9.1 (0.9.0 never shipped) brings its uQ Settings page and command line.
- **Newer hauler, appOFholding and romforge.** Pinned to hauler 0.2.0, appOFholding 0.10.0 and romforge 0.17.0, which can check what they download or install with oysterAV (off by default). scale_tail is now 0.7.0 and XZram 0.7.0.
- **The Bindle page's Setup tab sums up what is missing** instead of listing every step: "Install 82 packages", "Write 23 settings files", "Turn on 10 services and timers", "Run 16 setup commands", each with the names under it. "Show every step" opens the full list, and a script shows as its first line. `bindle status --json` gained a `groups` list for it.
- **Boot guard** (new module, on by default): a pacman hook refuses a kernel or mkinitcpio change while `/boot` (or `/efi`) is listed in fstab but not mounted, and another warns after a kernel change when a unified kernel image on the boot partition holds a kernel that is no longer installed, or an installed kernel has no image. A leftover image (a "previous" copy) first in the GRUB menu started an old kernel whose modules the upgrade had removed, so `/boot` and the firewall failed to load after a reboot.

## 0.1.12 — 2026-11-16

- **uQ Settings' Bindle page is rebuilt** (needs uQ 0.3.0 or later; `sudo bindle first-login install` writes the new files): five tabs. **Setup** (the profile and what is missing, Pick apps again), **Updates** (bindleUP: what each stage would do, Update now with progress and a preview first, or one stage alone), **What's new** (apply what Bindle ticks, with a preview), **History** (what Bindle changed, Undo with a preview) and **Preferences** (every bindleUP setting, the daily check, per-app update sources).
- **New command line for it**: `bindle config show|set|reset` (bindleUP's preferences and the daily check as typed keys, instead of editing `upgrade.toml`), `bindleup --ndjson` (an unattended run as one JSON event per line; the AUR is left to a terminal) and `bindleup --check --ndjson`, `bindleup --dry-run --json` (what an update would change), `bindle undo --list --json` and `undo --dry-run --json`, `bindle whats-new --dry-run --json`. `bindleup --json` now also works with `--dry-run`.

## 0.1.11 — 2026-11-16

- **`bindleupgrade` is now bindleUP, and the command is `bindleup`** (`bindle upgrade` still works). Nothing else about it changes. The old `/usr/local/bin/bindleupgrade` link is no longer installed or recognised; a daily-check timer made by `bindo update-notify on` points at the old path, so run `bindo update-notify on` again to rewrite it. The window is titled "bindleUP · System update".
- **appOFholding 0.8.1** (was 0.5.0): updating apps from local files, dropped AppImages moved into the library by default, and readable radio buttons and check boxes in the Gruvbox themes.
- **kyko is no longer offered** until it has a stable release: Bindle now pins only stable, CI-green tagged releases, and kyko has had previews only. What's new lists it as a clean-up; a kyko you already have stays installed.
- **The ArtCraft suite is no longer offered** (PhotoCraft, LightCraft, FilmCraft, VectorCraft, EffectCraft, DesignCraft, PdfCraft, WordCraft, DeckCraft, GridCraft): they are still in alpha, and Bindle now offers only stable apps. What's new lists them as a clean-up; copies you have stay installed. They come back once they leave alpha.
- **`make check-pins`** (and CI): fails a pinned release that is a draft, a pre-release or not CI-green, or whose asset changed, and lists newer stable releases, or for a failing pin the last good one; `scripts/check-pins.py --bump` moves the pins there.

## 0.1.10 — 2026-11-16

- **Opt-in choices** (offered, never ticked by default): don't freeze when memory runs out (MGLRU thrashing protection); `noatime` on Btrfs; night light on window managers (gammastep at the timezone's location, no location service); Firefox without telemetry or studies (a system policy); hardware video decoding in Firefox on NVIDIA desktops (libva-nvidia-driver; it turns off Firefox's media sandbox); GnuPG's passphrase in a window; a gentler lockout after wrong passwords (5 tries, 2 minutes); Wi-Fi address privacy (random while scanning, stable per network); firejail; auditd; real-time audio for music apps.
- New bindo recipes: `sleep-check` (sleep mode, wake devices, recent sleeps, AMD's s2idle checker) and `usbguard` (allow only the USB devices plugged in now); `health` says when an AMD CPU runs without CPPC.
- **Hardware Bindle now recognises** (it reads the maker and model, USB and PCI devices, monitors and the battery; each module applies only where found):
  - Thunderbolt docks approved (bolt, and Plasma's settings page); fan curves on desktops (CoolerControl, opt-in); fingerprint for sudo, run0 and admin prompts (opt-in); brightness for external monitors (ddcutil); the webcam of 2021+ Intel laptops (libcamera); security keys and smartcard readers; a bigger console font on high-resolution screens; more game controllers (game-devices-udev) and Xbox controllers over Bluetooth (xpadneo); temperature sensors on desktops.
  - ASUS ROG and TUF laptops (asusctl), 8th-generation ThinkPads' slow-down fix (throttled), Framework's light sensor and tools, Dell's settings tools; handheld gaming PCs (InputPlumber: ROG Ally, Legion Go, MSI Claw, Steam Deck); Huion and XP-Pen tablets (OpenTabletDriver); HP and Epson printer and scanner drivers.
  - An opt-in charge limit at 80% where the battery supports one (not on Plasma or GNOME, which have their own).
  - Hybrid NVIDIA laptops power the GPU off when idle (Turing) or get Dynamic Boost (Ampere and newer). The fingerprint module now needs a fingerprint reader, not just a laptop. VM disk images on Btrfs skip copy-on-write.
- **Everyday defaults from the ArchWiki, CachyOS and other distros** (23 modules, most on by default, each one package or drop-in file; What's new offers them):
  - System: logs and crash dumps kept under 1 GB; drivers keep loading after a kernel update until you restart (kernel-modules-hook); a list of new .pacnew files after each update; 15-second stop timeouts instead of 90; writeback in small batches with 8 GB or more of memory (no frozen desktop copying to USB); NMI watchdog off; no audio clicks on desktops; Wi-Fi rules for your country (from the timezone); light kernel hardening that leaves debuggers, Flatpak and games alone.
  - Desktop: the GNOME keyring unlocked at login on greetd and ly (uQ, window managers); KDE Wallet on Plasma, and on Hyprland and other greetd/ly logins (uQ's login screen needs its own change); folders open in Dolphin or Files on window managers, not in whichever app claimed folders last (kitty, an editor); Dolphin searches by file name only outside Plasma (Baloo stops reading every file); Dolphin gets Plasma's extras on uQ and Hyprland: Open as administrator, the file type editor, AVIF/HEIF/JPEG XL and AppImage thumbnails, iPhones; video thumbnails in Dolphin (the thumbnailer packages, and dropping a stale preview-plugin list from dolphinrc that kept Dolphin from using them); ssh-agent for the session; hardware video decoding in Chromium, Brave, Chrome and Vivaldi on Intel and AMD; Flatpak apps follow your theme; qt6ct and one cursor on window managers, Qt following GTK on GNOME; CJK text in your language's shapes; bash suggests packages for unknown commands; screen locking on Sway and niri; a sign-in prompt for captive Wi-Fi on window managers.
  - Gaming: ntsync for Wine and Proton; 10 GB shader caches.
  - Power profiles on desktops too, not only laptops. Intel graphics get the right video driver for their generation (i965 for Haswell and older, Quick Sync on newer). NVIDIA's 580 driver for older cards gets its suspend services (the 595+ open driver doesn't need them).
- **More bindo recipes (24 → 64 shipped), some after Universal Blue's ujust and similar tools.** Fixes (new): `restart-audio`, `bt-headset-fix`, `restart-network`, `downgrade`. Security (new): `tpm-unlock`, `secure-boot`, `encrypted-dns`, `save-panics`, each refusing a setup it could leave unable to start. System: `firmware-update`, `bios`, `changed-configs`. Setup: `virtualization`, `distrobox`, `tailscale`, `input-group`. Toggles: `sysrq`. Diagnose (new): `report` (one file to share when asking for help), `disk-usage`, `health` (drive SMART, temperatures, battery wear), `network` (says what doesn't work), `boot-time`, `gpu`. Maintenance: `trim`, `scrub`, `clean-cache`, `clean-coredumps`, `rebuild-boot`, `dkms-rebuild`, `unlock-pacman`, `aur-rebuild`. Apps (new): `flatpak-repair`, `default-browser`, `default-apps`. Toggles: `autologin`, `hibernate` (only where systemd resumes by itself: UEFI and a systemd-based initramfs), `wake-on-lan`, `printer-sharing`.
- **Recovery: Roll back, Rebase and Factory Restore.** A Recovery window (`bindle recovery`, `bindo recovery`) and terminal commands, each explaining what stays and what goes before anything runs. See docs/RECOVERY.md.
  - `bindle rollback`: pick a snapper snapshot; it becomes the system from the next start, the current one kept aside (`bindo rollback-cleanup` deletes it later). The kernels on /boot follow the snapshot, so it starts with matching modules. Btrfs with snapper.
  - `bindle rebase`: the system as installed again, Bindle's setup included: reinstalls those packages, puts back removed ones, resets their changed config files (your copies kept; `--undo-config` puts them back), applies Bindle's setup again. Your home, your own packages and the machine's own settings stay.
  - `bindle restore`: Factory Restore. Downloads and checks the Arch ISO (or uses the one kept on the computer when offline), then restarts into Bindle's installer from it with this computer's disk picked; nothing is erased until the installer's last question. `--keep-image on` keeps a checked copy, which also adds "Roll back the system" to the boot menu for when the system won't start.

- **Bazaar is the Flathub app store.** With Flatpak, Bindle now installs Bazaar on every desktop and makes it open Flathub's Install buttons and `.flatpakref` files. Flatseal (what each Flatpak app may reach) and Warehouse (manage installed Flatpaks: batch remove, clear data, roll back) come with it. Discover and GNOME Software can be picked on any desktop too (before: only on Plasma and GNOME), no longer pre-selected.
- **Screenshots of an area on Print.** On Hyprland, Sway, niri, labwc, i3, bspwm, awesome and qtile, Print now lets you select part of the screen and opens it in satty to mark up: Enter saves it to Pictures/Screenshots, the copy button puts it on the clipboard too (`bindle-screenshot`: grim and slurp on Wayland, maim on X11). Bindle adds the binding to the window manager's own config between `BEGIN Bindle` and `END Bindle` lines, starting from the window manager's default config when there's none; on Hyprland it waits for the config Hyprland writes at its first start. `bindo screenshot-key-remove` takes it out again. Flameshot is no longer installed with i3, bspwm, awesome and qtile.
- **Clipboard history is CopyQ, with a tray icon.** Wherever Bindle sets up clipboard history (every desktop but Plasma, GNOME, COSMIC and the ones with their own), CopyQ now keeps it, Wayland included: click the tray icon to paste something from earlier. Items go 30 days after they were copied; the tray menu switches that to 60 or 90 days or forever (also `bindo clipboard-keep`). It replaces the cliphist history; What's new offers to remove cliphist's service.
- Not shown any more: Welcome's "archinstall enabled zram with default sizing" advice once Bindle's zram module has tuned swap.
- Setting the system up from the live ISO no longer stops at snapper: `snapper create-config` now runs without D-Bus inside the chroot, where the bus belongs to the live system.
- Self-update trusts only the new release key (`CCFF 34EE … DE41 DF9C`). `install.sh` still accepts the retired key `75C4 0FA1 … E02D 69FC`, but only for releases up to v0.1.9, so `BINDLE_VERSION=v0.1.8` still installs.

## 0.1.9 — 2026-11-15

- **A second release signing key.** Bindle and `install.sh` now also trust `CCFF 34EE 4CC0 AE7C C686 5E92 7C23 0DE2 DE41 DF9C`, alongside `75C4 0FA1 … E02D 69FC`. This release is signed by the first key; releases after it are signed by the new one. Update to this release before the next one, or self-update will refuse it.
- **What's new after upgrading Bindle.** Every apply now records, in its snapshot, the Bindle version and what each module puts on the system. A newer Bindle compares that record with your saved selection planned by its catalog: new modules for this computer, modules it now sets up differently (with the exact changes, file diffs included), modules that left Bindle (with an optional clean-up), and optional modules new in this version. Pick what to apply; it goes through the usual review and snapshot, so `bindle undo` reverts it. `bindle whats-new` (also `--list`, `--json`, `--yes`), a terminal page, a page in the window (`bindle-gui --whats-new`), `bindo whats-new`; it opens by itself the first time a newer Bindle runs, and after bindleupgrade updates Bindle. Installs from before records are compared with what is installed. The record also lives in a ledger that outlives snapshots and follows `bindle undo` (`/var/lib/bindle/record.json`, and the user's for applies that needed no root). Single packages, files and services can be left out of an item; modules you took out of your setup are their own group; "Not now" asks again next time, "Skip this version" waits for a newer Bindle, and "Hide" drops an item until it changes again. See docs/UPGRADE-PATH.md.
- New `bindo` (also `bindle bindo`): Bindle's recipe runner, like Universal Blue's `ujust`. `bindo` lists named system tasks by category; `bindo <recipe> --help` shows one, its arguments and its script; `bindo <recipe> [args]` runs it. 24 shipped recipes: system info, kernel, errors, failed services, logs; cache, journal and thumbnail cleaning, orphans, `.pacnew` merging, mirrors, keyring repair, `update`, `update-notify`, `upgrade-prefs`; re-running parts of Bindle's setup (`setup`, `add`, `printer`, `undo`, `whats-new`), `completions`; Bluetooth, SSH and Wi-Fi toggles. Recipes are TOML (no `just` needed), can be added or overridden in `/etc/bindle/recipes` and `~/.config/bindo/recipes`, and `[admin]` ones ask for the password through polkit (pkexec, else run0). Tab completion: `bindo completions bash|zsh|fish`. See docs/BINDO.md.
- New `bindleupgrade` (also `bindle upgrade`): the whole system updated in one guided run. Reads the Arch news since your last upgrade first (and holds the upgrade when a post asks for a manual step), takes a snapper snapshot, refreshes stale mirrors, shows and installs package updates, then the AUR (paru), Bindle's pinned release apps, Flatpak and (with `--firmware`) firmware; afterwards lists `.pacnew` files and orphans and says when a reboot is due. Every stage can be skipped (`--skip`, `--only`), a failed stage doesn't stop the others, and a table sums up each stage at the end. `--check` only reports. See docs/UPGRADE.md.
- `bindle first-login install` links `/usr/local/bin/bindo` and `/usr/local/bin/bindleupgrade` to `bindle`.
- Every approval goes through polkit (`pkexec`): `bindle apply`, `undo` and `bindleupgrade` no longer ask through sudo in a terminal; on a console pkexec asks as text. Only the live-ISO install inside arch-chroot still uses its passwordless sudo grant, where nobody is asked.
- bindleupgrade runs `pacman -Syu` on your terminal, so pacman asks its own questions (replacements, conflicts) instead of failing on them; `--yes` keeps the unattended `--noconfirm`.
- bindleupgrade keeps each pinned app on the source it came from: only copies Bindle installed from its releases are updated, ones from the Arch repos or the AUR are left alone. Preferences in `~/.config/bindle/upgrade.toml` (`bindo upgrade-prefs`) switch that per app or for all, and set the mirror-refresh age and the news window.
- `bindleupgrade --gui`: the update in Bindle's desktop window (same look and parts as the wizard). Check lists what each stage would do with a switch per stage (leave it out, upgrade, remove orphans, "I've read the news", install firmware); Update shows each stage beside the output and ends on a result table with Restart, "Update the AUR" in a terminal and the log.
- bindleupgrade checks more before and after upgrading: Bindle's own new release (verified against its signed SHA256SUMS, installed, then the run goes on with it); free space on `/`, `/boot` and the EFI partition and battery power before package upgrades (thresholds in the preferences); Hyprland updates beyond uQ's pin, which pacman would refuse; AUR packages a library update broke (rebuild-detector, now installed with paru), rebuilt; uQ's setup again after uQ updates, and its login screen kept on; services that newly failed; new Bindle features for this machine and files that changed since Bindle wrote them; DKMS modules and boot images for the new kernel before offering a restart ("don't restart yet" with the fix). Flatpak removes unused runtimes after updating; fwupd's list is refreshed when old.
- bindleupgrade: "new features" counts only modules that would change something (before, every module looked new, since planning one alone also brought the profile's defaults); after a kernel update it offers to build missing DKMS modules and boot images instead of only naming the commands, and reads /boot through the root helper when it is root-only; a `--check` no longer refreshes fwupd's list; after a uQ update it no longer runs `uqctl reload` (the old uqd would render the new templates) and says to log in again.
- `bindo update-notify on`: a daily user timer runs `bindleupgrade --check --notify`; its notification's Update button opens the update window.
- The update window shows the stages the news, battery or a switched-off upgrade hold back as held (they no longer count as work), and ends with "don't restart yet", "Open Bindle" for new features, and "Go on" after Bindle updated itself.
- bindleupgrade asks for the password once: if it is dismissed, later stages fail at once instead of asking again.
- Catalog modules can carry bindo recipes (`[[module.recipe]]`), listed once the module is installed: `snapshot`/`snapshots` (snapper), `firewall` (ufw), `power-profile`, `printers`/`printing-restart`, `flatpak-clean`.
- The desktop window is redesigned around showing what happens. Welcome puts "Already working" beside "Bindle suggests". Profile picks a base (Minimal, Desktop) and any add-ons on top (Gaming, Developer; `addon = true` in `profiles.toml`). Choose shows a category's modules in groups, as a grid, list or compact view, with search, filters (selected, recommended, hide what isn't available, only safe changes), Select all / Select none per group, and details opening inline under the group. A new Summary page is an editable receipt of every pick. Review starts with what the run costs (password, restart, undo), then Will install, Will change and Left alone. Apply shows the running step large, then Restart now, Undo these changes, Open the log and a few things to try first.
- Other drives can be mounted at startup: Bindle detects filesystems the system doesn't use itself and offers one module per drive (Hardware → "Drives to mount at startup", nothing pre-selected). Each is mounted by UUID with `nofail` under `/mnt/<label>`, in one marked block in `/etc/fstab` that a re-run replaces rather than duplicates; `bindle undo` restores the file. See docs/DRIVES.md.
- New modules for the desktop, profiles: `everyday-apps` (file manager, archive manager, image and PDF viewers, calculator and a disk tool matching the desktop, on desktops that came without them), `spellcheck` (dictionaries for the system language), `disk-formats` (exFAT, FAT and NTFS tools), `appimage` (FUSE 2, so AppImages run), `bash-completion`, `vpn-plugins` (OpenVPN in NetworkManager), `clipboard-history` (on bare Wayland desktops) and `copyq` (on X11 window managers). Offered, not pre-selected: `marknote` (Markdown notes; pre-selected with uQ) and `xournalpp` (handwritten notes, PDF annotation).

- NVIDIA's own driver is now the recommended one wherever it can be installed, with the open-source driver as the other choice. New module `nvidia-legacy` (NVIDIA driver for older cards): GTX 750/900/10-series and Titan V cards (Maxwell, Pascal, Volta) get `nvidia-580xx-dkms` and `nvidia-580xx-utils` from the AUR, with the kernel's headers and, with multilib, the 32-bit libraries. It is pre-selected on those cards; before, they got nouveau and a note. Untick it (or pick the open-source driver on `bindle install`'s Hardware page) to stay on nouveau. Kepler and older cards still get nouveau.
- With NVIDIA's own driver (nvidia-open-dkms, nvidia-dkms, nvidia-580xx-dkms, nvidia-470xx-dkms, installed by Bindle or already there), the initramfs no longer carries nouveau and the 100+ MiB of NVIDIA firmware it declares: Bindle writes `/etc/mkinitcpio.conf.d/zz-bindle-nvidia.conf`, with HOOKS copied from mkinitcpio.conf minus `kms` (Arch wiki: NVIDIA, Early loading) and, on hybrid laptops, the integrated GPU's driver (`i915`, `xe` or `amdgpu`) in MODULES to keep its early KMS, then runs `mkinitcpio -P`. mkinitcpio.conf itself is not edited. Back on nouveau, the drop-in is removed and the images rebuilt. Check with `lsinitcpio -a /boot/initramfs-linux.img | grep nouveau` (for a UKI, extract it first: `objcopy -O binary --only-section=.initrd /boot/EFI/Linux/arch-linux.efi initrd.img`): nothing found.
- `bindle install`'s Hardware page names the graphics choices plainly ("NVIDIA's own driver", "NVIDIA open-source driver (nouveau)") and says which one is recommended and why.
- New module `text-editor` (KWrite): a plain notepad, pre-selected with uQ and with Hyprland, which had no text editor to choose. With uQ it was installed silently as part of the desktop; it is now listed and can be unticked.
- New module `kyko` (drop-down terminal for uQ, by asafelobotomy), from its v0.0.2 release package. Offered, not pre-selected: 0.0.2 is an early preview without the drop-down window.
- `bindle install` shows one progress screen for the whole install instead of archinstall's scrolling output: the steps (disk, base system, boot loader, users and desktop, your apps and setup, with "Step 3 of 16" while Bindle sets the system up), the latest lines beside them, and Enter to restart at the end. A failed install stays on the failed step with the last lines. Everything printed is kept in `/var/log/bindle-install.log`, on the ISO and in the new system.
- `bindle install`: `p` on the Disk page is manual partitioning. It opens archinstall's own disk editor for that one step (keep another system, several disks, LVM, its own encryption) and returns to the wizard with the layout; `x` goes back to Bindle's whole-disk layout.
- `bindle install` no longer says "Arch is installed" when archinstall refused the configuration and installed nothing.
- `bindle install` has two more pages. Hardware lists what Bindle recommends for the detected machine (graphics driver, kernel, boot loader, zram swap, power profiles, Bluetooth, audio) and every row can be changed with ←/→; before, the recommendations were only shown and the kernel and boot loader were fixed. Apps lists everything the profile and desktop install, each one untickable with Space (`m` still opens the full bindle wizard, now from this page instead of Review).
- Setting up the new system before the reboot (`bindle install`, `bindle iso`) no longer stops at the first sudo prompt. archinstall's own `/etc/sudoers.d/00_<user>` rule asks for a password and sorted after Bindle's temporary grant, so it won; the grant is now `zz-bindle-install`.
- The uQ desktop also installs KWrite (`kate`), the screenshot tools uQ binds to Print (`grim`, `satty`, `slurp`, `wl-clipboard`) and `gnome-keyring`, which uQ's login screen now unlocks with your password.
- The uQ module runs `uqctl setup --apps`, so GTK, Qt (qt6ct and Kvantum) and the terminals follow uQ's theme from the first login. Before, uQ's own Settings and every Qt app stayed in the default light style under a dark uQ theme. Existing files are never overwritten; the step re-runs until `qt6ct.conf` loads uQ's colours, so installs from earlier releases pick it up at the next apply.
- PipeWire audio installs `rtkit`, so PipeWire and WirePlumber get realtime audio threads instead of logging "RTKit error: ServiceUnknown" at every login.
- Pre-Turing NVIDIA GPUs (GTX 10xx and older) no longer get nvidia-open from the live-ISO install, which left the card without a driver: the preset picks nouveau ("All open-source" on hybrid laptops). On a system that already has nvidia-open on such a card, the wizard now says to replace it with nvidia-580xx-dkms instead of keeping it.
- `bindle install` (also `bindleinstall`, and what `install.sh` now starts): the whole install from the live ISO in one wizard with the bindle wizard's look and keys. Network (Wi-Fi asked once, saved into the new system) → Desktop and profile with the hardware recommendations → Disk (Btrfs with Snapper or ext4, optional encryption) → You → Review (`m` changes the apps in the bindle wizard). archinstall runs unattended underneath; the first boot lands in the finished desktop. `install.sh iso` keeps the archinstall-menu flow.
- `bindle iso` now sets the new system up before the first reboot: at archinstall's last hook, Bindle applies the chosen profile inside the new system (`arch-chroot`, as its user, while the ISO is online), including the AUR helper and uQ. User commands that need a running session are saved and run once at first login. The first login lands in a finished desktop; Bindle only opens if a step didn't finish. `--setup-at-first-login` keeps the old behaviour.
- Inside a chroot (setting up the new system from the live ISO), the root helper starts through the install's temporary passwordless sudo grant instead of pkexec, and enables services without starting them.
- Downloading the pinned AUR helper (paru-bin) retries twice and then falls back to Arch's GitHub copy of the AUR (same commits, so the pinned commit and checksum still apply). AUR installs through the helper get one more try, since the AUR often drops connections when busy.
- When Bindle fails in the terminal it opened (first login, or the window's "Continue in a terminal"), it no longer just closes: Enter tries again (finished steps are skipped), `s` opens a shell to fix the cause (e.g. `nmcli device wifi connect <name> --ask`), `q` closes. A fresh desktop may have no other way to open a terminal.
- `bindle iso` carries the ISO's Wi-Fi over: the networks you joined with `iwctl` are saved in the new system as NetworkManager connections (root-only keyfiles), so the first boot is online instead of failing at the first pacman step. Open and WPA2/WPA3-transition networks; 802.1X ones aren't carried.
- The `rustup` module sets the stable toolchain before the AUR builds, not after them. With the developer profile, every Rust AUR package (noti-fi, scdr) failed with "rustup could not choose a version of cargo to run". User commands can say `before_aur = true` (docs/CATALOG.md).
- Apply checks the internet connection before it changes anything, and stops with a plain message saying what's wrong (no connection, no DNS, or archlinux.org unreachable) and how to connect, instead of failing at step 1 with pacman's mirror errors. On a fresh install the live ISO's Wi-Fi doesn't carry over, so this was the first thing to go wrong.
- `makepkg-parallel` builds on half the cores (`MAKEFLAGS` and `CARGO_BUILD_JOBS`), not all of them: a full-core Rust build can run a laptop out of memory and get killed by earlyoom.
- The desktop window starts a polkit agent when it opens (polkit-kde, hyprpolkitagent, lxqt, polkit-gnome or mate, whichever is installed). archinstall's Hyprland installs one but never starts it, so on the first login Apply couldn't ask for the password and sent you to a terminal. On desktops that run their own agent the extra one fails to register and exits.
- New module `proton-pass-cli`: Proton Pass on the command line (`pass-cli`), from the AUR's `proton-pass-cli-bin` (Proton's release binary). The AUR package named `pass-cli` is an unrelated password manager that installs the same command, so `pass-cli login` failed after it was installed by mistake; the module replaces it (after you confirm, or with `--replace-conflicts`).
- New module `scdr-devbox`: scx_devbox, scdr's own sched_ext scheduler for development with LLM agent apps (the focused window and short tool calls first, builds wait; scdr hands it the focused app). From the AUR's `scx-devbox`, split from `scdr` from its next release. Conflicts with `scdr-sched-ext` and `scx-schedulers`, so only one thing starts a scheduler.

## 0.1.8 — 2026-11-11

- uQ hand-off (uQ Phase 5): while the first-login wizard is open in a uQ session, Bindle holds `$XDG_RUNTIME_DIR/uq/welcome.defer` so uQ's Welcome waits; when the wizard ends it removes the file and runs `uqctl welcome`. A crash still lets Welcome open (uQ ignores a defer file older than 30 minutes).
- The defer file is created as soon as the login hook starts, before Bindle waits for the desktop's own welcome apps, so uQ (which decides about 20 s after login) never opens Welcome on top of the wizard.
- Closing the terminal window the first-login wizard runs in (SIGHUP), logging out (SIGTERM) or an interrupt (SIGINT) now still removes the defer file and runs `uqctl welcome`, so uQ's Welcome opens in that session instead of at the next login. The same when the wizard's terminal process returns early (already done, or not a regular user session) after taking the hold over.
- The `uq` module installs `greetd` and runs `uqctl greeter enable` as root, so uQ's own login screen replaces the one archinstall set up from the next boot (`run0 uqctl greeter disable` switches back). Needs a uq release with the login screen on the AUR.
- `bindle status [--json]`: the selection Bindle last applied for you, when, and the steps applying it again would run.
- uQ Settings gets a "Re-run setup" page (`uq/pages/bindle/`, installed by `bindle first-login install` with `/usr/lib/bindle/bindle` linking to Bindle): shows the profile and when it last ran, "Pick apps again" opens Bindle (`bindle open --detach`), and "Check for missing pieces" lists what isn't in place.

## 0.1.7 — 2026-11-10

- New module `uq-dev` (uQ developer setup, developer profile, only with uQ): clones uQ and its apps into `~/Projects` over HTTPS, installs the build and test tools, and points to `uq-dev` (session, run, promote, rollback) from the uq package.
- uQ is now the recommended desktop: `bindle iso` pre-selects it. `uq` is on the AUR, and the fresh-VM install of uQ with scdr, crumbs and noti-fi passes.
- New modules `appofholding` (AppImage manager, from its v0.5.0 release package) and `scale_tail` (Tailscale tray, from its v0.5.1 AppImage; pulls in `tailscale`).
- uQ's own apps: new modules `scdr` (process priorities; replaces ananicy-cpp and system76-scheduler after importing their rules), `scdr-sched-ext` (scdr picks the sched_ext scheduler; conflicts with `scx-schedulers`), `noti-fi` (notifications; replaces mako, dunst, swaync) and `crumbs` (uninstaller and cleaner). `bindle iso` pre-selects scdr, crumbs and noti-fi with uQ.
- Modules that install from the AUR or a release enable their units and run their root commands after that install. `replace_after_install` removes their `package_conflicts` after it too.
- `when` takes `installed:<package>`.

## 0.1.6 — 2026-11-09

- Logo: the bundle is a knotted, lumpy cloth hanging from a tie round the
  stick, and the stick's far end is hidden behind it.
- The icon everywhere: PNG sizes (16–512) next to the SVG for first-login
  installs and the AppImage, a PNG `.DirIcon`, the desktop window's own icon
  (X11 and window lists), and the README.

## 0.1.5 — 2026-11-09

- New logo: a traveller in a fedora, seen from behind, with the bindle over
  the shoulder and its bag in the foreground.

## 0.1.4 — 2026-11-09

- The Bindle icon is flipped vertically.
- `bindle undo` marks a snapshot undone once it is fully restored, so running
  it again steps back to the apply before instead of repeating the newest one.
  After an apply was re-run, the first run's file changes were only reachable
  with `bindle undo <id>`.
- `install.sh`: a failed download no longer ends in `dir: unbound variable`
  from the cleanup trap; the temporary directory is removed.
- `bindle first-login snippet` warns when no `--sha256` is given.

## 0.1.3 — 2026-11-08

- The desktop window opens at first login on graphical sessions (falling back
  to the terminal wizard when it can't start), and from the app menu
  (`bindle open`). Releases ship `bindle-gui-x86_64`, signed with the rest;
  `install.sh` verifies it when a release lists it; `bindle iso` installs it
  with `kirigami` and `qt6-declarative` for graphical profiles.
- Desktop wizard, second part: Apply and Done screens. The window runs the
  reviewed plan with live per-step status and output, asks for the password
  through pkexec (a new polkit action, installed by `first-login install`,
  explains why), offers a terminal when no polkit agent is running, and on
  success saves the selection like `bindle apply`. `bindle-gui --sandbox`
  applies in a sandbox as the CLI does.
- Desktop wizard, first part (`bindle-gui`, Qt 6 + Kirigami): Welcome,
  Profile, Choose (with search and module details) and Review screens, themed
  from uQ's tokens and following uQ theme changes live; the desktop's Qt
  theme elsewhere. Applying from the window comes next. `make gui-shots`
  renders every screen per uQ theme.
- Internals: the apply engine (orchestrator, root helper, protocol,
  snapshots, downloads, selection files and shared text) moved into a new
  `bindle-run` crate, which reports progress through a `Progress` trait. The
  terminal output is unchanged. This prepares the desktop wizard planned in
  docs/GUI.md (cxx-qt + Kirigami, themed by uQ).
- Clearer wizard and output:
  - Shorter category names, modules grouped logically within each category,
    and consistent "What it does (tool)" names for system modules.
  - The Pick screen's detail pane lists what a module installs, enables,
    writes and runs (hardware modules are expanded for this machine), and
    shows the category's description while the category list is focused.
  - Reasons a module doesn't apply read as English ("needs Arch Linux",
    "not for a virtual machine") instead of raw tags.
  - The review leads with what changes (replacements, skips) and the steps;
    long lines wrap under their step. The module list moves to the end.
  - Apply prints one line per step instead of three; undo says up front that
    packages stay installed and confirms when it's done.
  - The install summary hides fields Bindle couldn't determine.
  - The ISO pre-install screen fits an 80-column console.
- New **Internet** category. Firefox, Thunderbird, Signal,
  Telegram, Element, qBittorrent and the download apps move here (module ids
  are unchanged). New:
  - Browsers: Chromium, Brave, Brave Origin, Vivaldi, Zen, Google Chrome.
  - Proton: Mail, Mail Bridge, VPN, Pass, Authenticator, Drive CLI.
  - Syncthing (as a user service), Nextcloud client, Tailscale,
    qBittorrent Enhanced Edition (alternative to qBittorrent).
- New **AI tools** category: Claude Code, Claude Desktop, Codex CLI, Gemini
  CLI, Grok Build, GitHub Copilot CLI, opencode, Cursor, LM Studio, and Ollama
  with CUDA or ROCm backends.
- More opt-in modules:
  - Desktop: Nerd Fonts (Developer profile), Yakuake (Plasma), Obsidian, Spotify.
  - Development: modern CLI tools (Developer profile), fish, Zsh, kitty,
    Alacritty, VSCodium, virt-manager with QEMU/libvirt.
  - Hardware: scanning (SANE + airscan with Skanpage or Document Scanner),
    fingerprint login, Solaar, Piper, OpenRGB, Android tools.
  - Gaming: Prism Launcher.
  - Security: Timeshift (alternative to snapper), OpenSnitch.
- Catalog review (November 2026):
  - New default `audio-firmware` (sof-firmware etc.).
  - Network printer discovery.
  - NVIDIA VA-API decoding.
  - Better reflector settings.
- New opt-in modules:
  - System: man pages and pkgfile, thermald, earlyoom, sched_ext schedulers,
    grub-btrfs, Btrfs scrub, sbctl.
  - Desktop: LibreOffice, media players, password managers, mail and chat,
    backups, qBittorrent, Flathub in Discover / GNOME Software.
  - Development: Go, Java 21, .NET, Zig, mise, Bun/Deno/pnpm, Distrobox,
    Code - OSS, Zed, Helix, Ghostty, Jujutsu, git and C/C++ tools.
  - Gaming: gamescope, Protontricks, ProtonUp-Qt, GOverlay, LACT, Discord or
    Vesktop, Bottles, emulators, Moonlight. Steam adds `steam-devices`.
- New **Creative** category:
  - GIMP, Krita, Inkscape, darktable, RawTherapee, digiKam, Kdenlive, OBS
    Studio, Audacity, HandBrake, Blender.
  - The ArtCraft suite (PhotoCraft, LightCraft, FilmCraft, VectorCraft,
    EffectCraft, DesignCraft, PdfCraft, WordCraft, DeckCraft, GridCraft),
    marked alpha and installed from pinned GitHub releases.

- asafelobotomy's apps as opt-in modules: XZram (Performance, alternative to
  the zram module), oysterAV (Security, AUR), romforge and ReShadeLinux
  (Gaming), emobie (Desktop), AV Morning Star, hauler and qbit Plugin Manager
  (Internet).
- Modules can install pinned, checksummed GitHub release assets
  (`[[module.release]]`): Arch packages via `pacman -U`, AppImages to
  `~/.local/bin` with a desktop entry.

## 0.1.2 — 2026-11-08

(0.1.1 was tagged but never released: its release build failed.)

Fixes from the November 2026 audit.

### Safer installs
- A non-UTF-8 byte in pacman or makepkg output no longer kills the
  transaction mid-way.
- An installed NVIDIA driver (Arch, legacy branches, or a derivative's
  kernel-specific package) is kept instead of replaced by a conflicting one.
- Modules that conflict with installed packages (rustup vs rust, PipeWire vs
  PulseAudio/JACK, TLP vs power-profiles-daemon, Node.js LTS vs nodejs) offer
  to replace them after you confirm; with `--yes` they're skipped unless
  `--replace-conflicts` is given.
- On Arch derivatives, Arch-only modules (reflector, linux-zen) are skipped and
  NVIDIA drivers are left to the distro's own tool.

### Apply and undo
- `bindle undo` reverts a failed apply together with the re-run that finished
  it, and keeps going past files it can't restore (reporting them).
- Directories created by apply are removed on undo.
- Group changes go to the user running Bindle, never `$SUDO_USER`.
- Only one apply or undo runs at a time; Ctrl-C no longer kills the root
  helper mid-step.
- pacman.conf edits leave prose comments alone, keep CRLF, and are checked
  with `pacman-conf` before they're written.
- Snapper setup on an `@.snapshots` layout resumes cleanly after a failure.

### AUR
- The paru bootstrap builds from a pinned, checksummed AUR commit and
  installs root-owned copies; `-debug` packages are skipped.
- Interactive applies let paru/yay show PKGBUILDs for review.

### Live ISO
- Releases are GPG-signed (`SHA256SUMS` + `SHA256SUMS.sig`); `install.sh`
  verifies the signature against its embedded key and refuses anything else,
  pins "latest" to one tag, requires HTTPS, and validates its environment.
- `bindle iso` checks three signals that it's on the Arch live ISO.
- `--silent` requires and shows the target disks; the merged config is deleted
  afterwards.
- A user config's repositories no longer drop the gaming profile's multilib.

### First login
- The launch lock follows its owner process, so a long wizard isn't doubled.
- Bindle offers to remove its first-login hooks once every user is done.
- Install detection survives logs with invalid UTF-8.

### Project
- CI: actions pinned to SHAs, `cargo deny`, an MSRV job, unit and AUR name
  checks, a 400-line file rule; releases build with a pinned toolchain.
- Stricter catalog validation; CLI and helper-protocol integration tests.

## 0.1.0

First release.
