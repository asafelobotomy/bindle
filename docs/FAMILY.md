# Bindle, bindleUP and bindaru: who does what

Three tools look after the software on a uQ system. Each has one job, and
none does another's. This page is the map; change it when a job moves.

| | Bindle | bindleUP | bindaru |
|---|---|---|---|
| **Its job** | Set the system up | Keep it up to date | The store |
| **You use it to** | Install Arch from the ISO; pick a profile and modules (an app *with* its settings, drivers, services); re-run or undo a setup; Recovery | Update everything in one run: Arch news, packages, the AUR, Flatpak, firmware, Bindle's apps, rebuilds, leftovers, What's new | Find, install and remove any single package from the repositories and the AUR; switch repositories; scan with oysterAV |
| **Works on** | Modules from Bindle's catalog | What is installed already | One package at a time |
| **Command** | `bindle`, `bindo` | `bindleup` (`bindle upgrade`) | `bindaru` |
| **Window** | `bindle-gui` | `bindleup --gui` (the bindleUP launcher) | `bindaru-gui` |
| **In uQ** | Settings › Bindle (Setup, What's new, History) | Settings › Bindle › Updates, and the bar icon | Settings › Software |
| **Root through** | `pkexec bindle helper` | the same helper, one password per run | `pkexec bindaru helper` |
| **Settings** | `~/.config/bindle/selection.toml` | `~/.config/bindle/upgrade.toml` (`bindle config`) | `~/.config/bindaru/config.toml` (`bindaru config`) |
| **Remembers** | `/var/lib/bindle/record.json` (what each apply set up), snapshots | `~/.local/state/bindle/` (last check, stuck rebuilds) | nothing: pacman's database is the record |
| **Lives in** | this repository | this repository (`crates/bindle-upgrade`) | [asafelobotomy/bindaru](https://github.com/asafelobotomy/bindaru) |

## What each one never does

- **Bindle** doesn't browse or remove single packages, and doesn't upgrade
  the system (an apply's `pacman -Syu --needed` is the one supported way to
  add packages to an Arch system, not an update run).
- **bindleUP** doesn't install anything you didn't have, apart from what
  this Bindle's catalog adds to modules you already chose (What's new). It
  asks nothing: an AUR update whose recipe change looks risky is held back
  (`bindle review` shows it), the rest update without a question.
- **bindaru** doesn't upgrade the system or update a package, and has no
  setting about updates. It has no curated sets and writes no settings for
  the apps it installs.

## Where they meet

- **bindaru sends upgrades to bindleUP.** When the package lists are newer
  than the system (a repository was switched, an upgrade was interrupted),
  installing one package would mix old and new ones. bindaru refuses, says
  why, and its "Open bindleUP" button opens the update window. It does the
  same when pacman fails because the lists are older than the mirrors.
- **bindleUP clears up after bindaru.** What an AUR build needed is
  installed as a dependency, so bindleUP's Orphans stage removes it. AUR
  packages installed in bindaru are updated by bindleUP's AUR stage like
  any other: with paru or yay when one is installed, and by bindleUP itself
  with makepkg when none is (bindaru needs no helper, so its packages must
  not depend on one to stay current).
- **One of them changes packages at a time.** Each has its own root helper
  and its own password prompt, once per run: merging them would tie two
  repositories' releases together. What they share is the lock.
  Bindle's helper holds `/var/lib/bindle/lock` for an apply, an undo or a
  whole bindleUP run; bindaru's helper takes the same lock for an install
  or removal. Whichever starts second stops at once and says the other is
  at work, instead of meeting pacman's database lock halfway through.
- **Bindle respects what you removed.** A package Bindle installed that is
  gone was removed by you, in bindaru or with pacman. `bindle status` and
  Settings › Bindle list it under "You removed", not as a missing piece,
  and What's new (so bindleUP too) leaves it out when its module changes.
  Applying your setup again by hand is the one thing that reinstalls it.
  One exception: oysterAV while its tamper protection is on. Its policy
  file (`/etc/oysterav/policy.toml`) still saying "on" means nobody turned
  protection off before the package went, so bindleUP puts it back. Turn
  it off first (`oyst-cli protection off`) and a removal stays a removal.
- **Both edit pacman.conf, in their own places.** Bindle sets options and
  turns multilib on for the modules that need it. bindaru switches the
  optional official repositories and keeps the ones it adds in
  `/etc/pacman.d/bindaru-repos.conf`, behind one `Include` line. Both check
  the edited file with `pacman-conf` before it replaces the real one.
  bindaru keeps multilib on while packages from it are installed, and
  restores its `Include` line if a `bindle undo` took pacman.conf back to
  before it.
- **bindaru doesn't take the family apart by accident.** It refuses to
  remove `base` or the only kernel. Removing `uq`, `bindle` or `bindaru`
  is allowed, and the confirmation says first what goes with it (the
  desktop; bindleUP, so no more updates; the store itself). With Bindle
  gone, bindaru's messages name `pacman -Syu` where they named bindleUP.
- **Each opens the others, never copies them.** Settings › Bindle has "Open
  bindaru"; bindaru's sidebar and failures have "Open bindleUP"; the bar
  icon and the update notification open bindleUP.

## Building from the AUR

Two engines, on purpose: Bindle's setups and bindleUP use paru (or yay),
which resolves AUR-on-AUR dependencies and whole update runs; bindaru
builds one reviewed recipe with makepkg. Where they do the same thing
they do it the same way:

| | Bindle, bindleUP | bindaru |
|---|---|---|
| Recipe from | the AUR, again, then Arch's GitHub copy of it | the same, in the same order |
| Builds as | you, never root | you, never root |
| What the build needs | paru's pacman calls through the root helper; with no AUR helper, `pacman -S --needed --asdeps` through it | `pacman -S --needed --asdeps` through its helper |
| Installs | root-owned copies with `pacman -U` | root-owned copies with `pacman -U` |
| `-debug` splits | left out | left out |
| Cores | `-jN` unless makepkg.conf or the environment chose | the same |
| Review | the update's recipe diff, same rules; a risky change is held, nothing asked (`bindle review`) | always, before anything is installed |
| Replacing a package | builds first, removes after | not its job |

## Kept in step

`scripts/check-family.sh` (the same file in both repositories, run by the
`family` workflow on every change and weekly) compares a checkout of each:
the uQ kit versions both vendor, the lock path, the AUR review's rules, the polkit defaults
(`auth_admin`, never `_keep`), the launcher ids each opens of the other, and
the AUR sources.

## Shared pieces

- uQ's kits, vendored unchanged and checked in CI by
  `scripts/check-uq-native.sh` in both repositories: `uq-theme` (theme
  follow), `uq-consts`, `uq-diag` (problem codes: `BINDLE-…`,
  `BINDARU-…`), `uq-loc` (400 lines per file).
- The uQ app contract: `config show|set`, `--dry-run --json` (one plan
  document: `summary`, `changes`, `would_refuse`, `reason`), `--ndjson`.
- Versions that work together: the `uq-compat` line in each PKGBUILD, from
  uQ's `compat/family.toml`. bindleUP holds an update back until its
  partners are ready.
- All three come from the AUR (`bindle`, `bindaru`); bindleUP is part of
  the `bindle` package.
