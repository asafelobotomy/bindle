# Agent notes for Bindle

Fresh-install setup wizard for Linux (Arch first). Rust workspace; TUI-first; installed from the AUR.

## Layout

| Path | What |
|---|---|
| `crates/bindle-core` | `detect` (facts, no root), `install` (archinstall log / pacman.log reconstruction), `desktops`, `catalog` (TOML, validated), `builtins` (hardware-computed modules; `drives` generates one module per mountable drive), `plan` (pure resolver; `plan/content.rs` per-module content), `whatsnew` (pure "What's new" diff + `catalog/changes.toml`), `recover` (pure Roll back / Rebase / Factory Restore: snapper listings, rollback script, stock set, boot entries; `bootmenu`: the boot menu's snapshot entries), `pacman_conf`, `fstab` |
| `crates/bindle-run` | apply engine shared by frontends: `apply` (orchestrator, `Progress` trait), root `helper` (`helper/recover.rs`, `helper/restore.rs`: rollback, config reset, Factory Restore), `session` (one helper per run, shared with bindleup), `bridge` (AUR helper's `sudo pacman` through that helper), JSON `protocol`, `client`, `snapshot` (also the per-module record), `record` (the ledger), `whatsnew` (record, picks), `whatsnew_state` (skip, hide), `sys`, `selection`, `present` (text every frontend shows) |
| `crates/bindle-gui` | `bindle-gui`: desktop wizard, cxx-qt + Kirigami (`qml/`, `src/model.rs` holds the wizard state without Qt, `src/theme.rs` reads uQ's tokens; `--upgrade`: the bindleup window, `UpgradeMain.qml` over `src/upgrade.rs` + `upgrade_backend.rs`; `--recovery`: the Recovery window, `RecoveryMain.qml` over `src/recovery.rs` + `recovery_backend.rs`). Not a default workspace member: needs Qt 6 and Kirigami |
| `crates/bindle-cli` | `bindle` binary: clap CLI, ratatui wizard (`src/tui`), `apply.rs` (terminal frontend over `bindle-run`), `whatsnew_cmd.rs` + `tui/whatsnew.rs`, `recover_cmd.rs` + `recover_cmd/` (`recovery`, `rollback`, `rebase`, `restore`), `firstlogin.rs`, `terminal.rs` |
| `crates/bindo` | `bindo` recipe runner library: TOML `recipe` format, `book` (shipped `recipes/*.toml`, installed modules' `[[module.recipe]]`, then `/usr/share`, `/etc`, `~/.config` overrides), `args`, `show` (listing, help, completions), `exec` (pkexec/run0, never sudo). CLI in `bindle-cli/src/bindo_cmd.rs` |
| `crates/bindle-upgrade` | `bindleup`: `probe` (looks, no root; `probe_system.rs`), `system` (pure parsers: df, dkms, power, pin, vercmp), pure `plan` (`plan_pre`, `plan_pkgs`, `plan_after`, `plan_close`), `prefs` (`upgrade.toml`), `releases` (pins by install source), `recipe_review` + `recipe_scan` (AUR update review: recipe diff, risky lines held; `bindle review` in `bindle-cli/src/review_cmd.rs`), `selfupdate` (signed release), `setup` (new features, drift), `run` (+`run_actions`; root helper + user commands, keeps going), `report`. CLI in `bindle-cli/src/upgrade_cmd.rs` |
| `catalog/` | Module data (`arch/*.toml`) + `desktops.toml`, `profiles.toml` (bases and `addon = true` add-ons) and `changes.toml` (What's new: modules added, retired, renamed per version), embedded at compile time; add files to `ARCH_FILES`; `make check-packages` |
| `packaging/archinstall` | `bindle_plugin.py` (embedded into `bindle iso` and `bindle install`), `bindle_disk_editor.py` (`bindle install`'s manual partitioning: archinstall's disk menu) |
| `packaging/polkit` | the polkit action (`io.github.asafelobotomy.bindle.policy`) pkexec shows for the root helper |
| `install.sh` | curl bootstrap for the live ISO → `bindle install` (no arguments) or `bindle iso` (`iso` or any options) |
| `crates/bindle-cli/src/install_cmd.rs`, `tui/install/` | `bindle install`: the one-wizard live-ISO install (archinstall unattended underneath) |
| `crates/bindle-cli/src/iso.rs`, `tui/iso.rs` | `bindle iso`: archinstall's menu with Bindle's preset; preset in `bindle-core/src/install/preset.rs` |
| `tests/vm/` | QEMU end-to-end install test (`run.sh`, guest scripts); artifacts in git-ignored `.work/` |
| `branding/` | `bindle.svg` (the icon) and `png/` sizes from `scripts/icons.sh`; rerun it after editing the SVG (a unit test checks) |
| `uq/pages/bindle`, `tests/uq` | uQ Settings' Bindle page (QML + `logic.js`, `uq_api = 3`); every file must be listed in `crates/bindle-cli/src/firstlogin/uq_page.rs` (a test checks). QML tests: `QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner -import tests/uq/stub -input tests/uq/tst_page.qml`; logic: `node --test 'tests/uq/*.test.mjs'` |
| `docs/` | DESIGN (why), CATALOG (schema), ROADMAP, ISO, GUI (bindle-gui, the update window, uQ integration), ARCHINSTALL (detection, first login, welcome apps), APPLY, DRIVES (fstab, mounting other drives), BINDO (recipes), UPGRADE (bindleup), UPGRADE-PATH (What's new after upgrading Bindle), RECOVERY (Roll back, Rebase, Factory Restore), VM-TEST |

## Family

Bindle sets a system up, bindleUP updates it, bindaru (its own repository) installs and removes
single packages: `docs/FAMILY.md` is the map, and a change that moves a job updates it. Two rules
follow from it: nothing Bindle does by itself brings back a package the user removed
(`whatsnew::pick::removed_since`), and no store or package-search feature belongs here. The
helper's lock (`bindle-run` `LOCK`) is shared with bindaru's helper, and `scripts/check-family.sh`
(the `family` workflow) checks the points where the two repositories meet: change both sides together.

## Verify

```bash
make test          # unit tests (catalog validation runs here)
make lint          # fmt --check + clippy -D warnings
make gui-test      # bindle-gui clippy + tests (needs qt6-declarative, kirigami)
make gui-shots     # every screen offscreen, per uQ theme fixture, into dist/shots/
cargo run -p bindle-cli -- detect
cargo run -p bindle-cli -- plan --profile gaming
cargo run -p bindle-cli -- bindo                # list recipes; `bindo -n <recipe>` prints, runs nothing
cargo run -p bindle-cli -- upgrade --check      # what bindleup would do; `-n` prints every command
cargo run -p bindle-cli -- upgrade --gui -n     # the update window, dry run (needs bindle-gui built)
cargo run -p bindle-cli -- whats-new --list      # what this Bindle adds or changes here; `--sandbox <dir> --yes` rehearses applying it
```

`apply`, `undo`, `first-login install`, `upgrade`, `rollback`, `rebase`, `restore` and admin `bindo` recipes change the system. While developing,
use the hidden `--sandbox <dir>` (apply/undo/wizard) or `--root <dir>`
(first-login), `upgrade --dry-run`/`--sandbox <dir>` and `bindo --dry-run`: they run unprivileged and only record commands. Never test apply
on the host with sudo; use an Arch VM. `bindle iso` refuses to run outside the
live ISO (archinstall wipes disks); use `bindle iso --dry-run`, or the real thing in a VM with `tests/vm/run.sh` (docs/VM-TEST.md). Bindle itself refuses to run apply as root.

## Conventions
- Keep `plan::resolve` pure; new behaviour that touches the system belongs in the executor.
- Prefer drop-in files with `# Managed by Bindle` over editing distro files.
- New hardware-dependent logic is a builtin with unit tests driven by `Facts`.
- Keep files at or under ~400 lines (XZram convention).
