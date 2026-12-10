use super::*;

fn shown(lines: &[&str]) -> Vec<Line> {
    let mut t = Tidy::new();
    lines.iter().map(|l| t.sort(l)).filter(|l| *l != Line::Hide).collect()
}

#[test]
fn a_pacman_upgrade_is_a_few_steps_in_passing() {
    let out = shown(&[
        ":: Synchronizing package databases...",
        " core downloading...",
        ":: Starting full system upgrade...",
        "resolving dependencies...",
        "",
        "Package (2)   Old Version  New Version  Net Change  Download Size",
        "",
        "core/glibc    2.44-1       2.44-2        0.00 MiB      10.38 MiB",
        "extra/go      2:1.27.4-1   2:1.27.5-1    0.24 MiB      42.41 MiB",
        "",
        "Total Download Size:    52.79 MiB",
        ":: Proceed with installation? [Y/n] ",
        "Packages (1) archlinux-keyring-20261204-1",
        " go-2:1.27.5-1-x86_64 downloading...",
        "checking keyring...",
        "upgrading glibc...",
        ":: Running post-transaction hooks...",
        "( 1/16) Generating the configured locale...",
        "Generating locales...",
        "(12/16) Checking which packages need to be rebuilt",
        "foreign\tqbit-plugin-dl-bin",
        "(1/1) Performing snapper pre snapshots for the following configurations...",
        "==> root: 931",
        "snapper snapshots skipped",
    ]);
    assert_eq!(
        out,
        [
            Line::Status("downloading core".into()),
            Line::Status("downloading go-2:1.27.5-1-x86_64".into()),
            Line::Status("upgrading glibc".into()),
            Line::Status("Generating the configured locale".into()),
            Line::Status("Checking which packages need to be rebuilt".into()),
            Line::Status("Performing snapper pre snapshots for the following configurations".into()),
        ]
    );
}

#[test]
fn an_aur_build_keeps_its_warnings() {
    let out = shown(&[
        ":: Resolving dependencies...",
        ":: marked out of date: proton-pass-bin",
        "Aur (1)         Old Version  New Version    Make Only",
        "aur/bindle-bin  0.1.89-1     0.1.94-1       No",
        "",
        ":: Proceed with installation? [Y/n]: ",
        " (1/1) downloading: bindle-bin-0.1.94-1",
        "==> Making package: bindle-bin 0.1.94-1 (Thu 10 Dec 2026 07:27:48 AM GMT)",
        "  -> Downloading bindle-0.1.94-1-x86_64.pkg.tar.zst...",
        "  % Total    % Received % Xferd  Average Speed  Time    Time    Time   Current",
        "                                 Dload  Upload  Total   Spent   Left   Speed",
        "  0      0   0      0   0      0      0      0  --:--:-- \r100  5.51M 100  5.51M   0      0  5.75M",
        "    bindle-0.1.94-1-x86_64.pkg.tar.zst ... Passed",
        "==> WARNING: Using existing $srcdir/ tree",
        "  -> Removing libtool files...",
        "==> WARNING: Skipping verification of source file PGP signatures.",
        "==> ERROR: A failure occurred in build().",
        "==> Finished making: bindle-bin 0.1.94-1 (Thu 10 Dec 2026 07:27:54 AM GMT)",
    ]);
    assert_eq!(out[0], Line::Show(":: marked out of date: proton-pass-bin".into()));
    assert_eq!(out[1], Line::Status("downloading: bindle-bin-0.1.94-1".into()));
    assert_eq!(out[2], Line::Status("building bindle-bin 0.1.94-1 (Thu 10 Dec 2026 07:27:48 AM GMT)".into()));
    assert_eq!(out[3], Line::Status("downloading bindle-0.1.94-1-x86_64.pkg.tar.zst".into()));
    assert_eq!(out[4], Line::Show("==> WARNING: Skipping verification of source file PGP signatures.".into()));
    assert_eq!(out[5], Line::Show("==> ERROR: A failure occurred in build().".into()));
    assert_eq!(out.len(), 6);
}

#[test]
fn mkinitcpio_says_which_image_it_builds() {
    let out = shown(&[
        "==> Building image from preset: /etc/mkinitcpio.d/linux.preset: 'default'",
        "==> Using default configuration file: '/etc/mkinitcpio.conf'",
        "  -> -k /boot/vmlinuz-linux -g /boot/initramfs-linux.img",
        "  -> Running build hook: [base]",
        "==> WARNING: Possibly missing firmware for module: 'qla2xxx'",
        "==> Initcpio image generation successful",
    ]);
    assert_eq!(
        out,
        [
            Line::Status("boot image: /etc/mkinitcpio.d/linux.preset: 'default'".into()),
            Line::Show("==> WARNING: Possibly missing firmware for module: 'qla2xxx'".into()),
        ]
    );
}

#[test]
fn bindles_own_lines_and_errors_stay() {
    let out = shown(&[
        "Asking for administrator rights (once for this run).",
        "snapshot 912 (pre): before this run; snap-pac waits until the run ends",
        "error: failed to commit transaction (conflicting files)",
        "took 31s",
    ]);
    assert_eq!(out.len(), 4);
    assert!(out.iter().all(|l| matches!(l, Line::Show(_))));
}

#[test]
fn optional_dependencies_and_removals_stay_quiet() {
    let out = shown(&[
        "Optional dependencies for python-build",
        "    python-pip: to use as the Python package installer (default) [installed]",
        "    python-uv: to use as the Python package installer",
        "python-build: install reason has been set to 'installed as dependency'",
        "uq-bin-0.3.86-1: parsing pkg list...",
        "  en_US.UTF-8... done",
        "checking dependencies...",
        ":: python-keyring optionally requires python-pluggy: devpi client",
        "Package (9)               Old Version     Net Change",
        "python-editables          0.6-1            -0.04 MiB",
        ":: Do you want to remove these packages? [Y/n]",
        "Successfully built oysterav-0.16.0-py3-none-any.whl",
        ":: uQ was updated. Log out and back in to start the new version.",
    ]);
    assert_eq!(out, [Line::Show(":: uQ was updated. Log out and back in to start the new version.".into())]);
}

#[test]
fn a_build_passes_by_on_the_status_line_but_its_errors_stay() {
    let out = shown(&[
        "==> Starting build()...",
        "   Compiling serde v1.0.229",
        "warning: unused field `authors` in `workspace.package`",
        "error[E0425]: cannot find value `x` in this scope",
        "    Finished `release` profile [optimized] target(s) in 5m 19s",
        "==> Tidying install...",
        "==> WARNING: Package contains reference to $srcdir",
        "usr/bin/appofholding-gui",
        "/etc/uq/greeter.toml.pacnew",
        ":: uQ was updated. Log out and back in to start the new version.",
    ]);
    assert_eq!(out[0], Line::Status("Compiling serde v1.0.229".into()));
    assert_eq!(out[2], Line::Show("error[E0425]: cannot find value `x` in this scope".into()));
    assert_eq!(out.len(), 5, "{out:?}");
    assert!(matches!(&out[4], Line::Show(l) if l.starts_with(":: uQ was updated")));
}

#[test]
fn install_scripts_and_whats_new_lists_stay_quiet() {
    let out = shown(&[
        "upgrading scdr...",
        "systemctl enable --now scdrd",
        "    -o /etc/scdr/rules.d/50-ananicy.toml",
        "warning: /etc/uq/greeter.toml saved as /etc/uq/greeter.toml.pacsave",
        "upgrading uq...",
        ":: uQ was updated. Log out and back in to start the new version.",
        ":: Running post-transaction hooks...",
        "10 modules selected",
        "+ aur-helper, needed by uqview",
        "Steps (8):",
        "1. [root] edit /etc/pacman.conf: HoldPkg=+oysterav",
        "[1/8] edit /etc/pacman.conf: HoldPkg=+oysterav",
        ":: kyko-bin-1.4.3-1 and kyko-1.4.3-1 are in conflict. Remove kyko? [y/N]",
        "Updating runtime/org.freedesktop.Platform/x86_64/26.08",
    ]);
    let kept: Vec<&Line> = out.iter().filter(|l| matches!(l, Line::Show(_))).collect();
    assert_eq!(kept.len(), 3, "{out:?}");
    assert!(matches!(kept[0], Line::Show(l) if l.starts_with("warning: /etc/uq/greeter.toml")));
    assert!(matches!(kept[2], Line::Show(l) if l.starts_with("[1/8]")));
}

#[test]
fn nothing_else_is_lost() {
    let out = shown(&["error: target not found: foo", "Some new line a tool prints"]);
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(|l| matches!(l, Line::Show(_))));
}

#[test]
fn a_box_update_is_a_few_steps_in_passing() {
    let log = [
        " Upgrading uq-ubuntu...",
        "Hit:1 http://archive.ubuntu.com/ubuntu noble InRelease",
        "Reading package lists...",
        "Calculating upgrade...",
        "The following packages will be upgraded:",
        "  libzstd1 tar",
        "2 upgraded, 0 newly installed, 0 to remove and 0 not upgraded.",
        "Get:1 http://security.ubuntu.com/ubuntu noble-security/main amd64 tar amd64 1.35 [253 kB]",
        "Fetched 559 kB in 1s (669 kB/s)",
        "(Reading database ... 45%",
        "Preparing to unpack .../tar_1.35+dfsg-3ubuntu0.5_amd64.deb ...",
        "Unpacking tar (1.35+dfsg-3ubuntu0.5) over (1.35+dfsg-3ubuntu0.4) ...",
        "Setting up google-chrome-stable (160.0-1) ...",
        "E: Sub-process /usr/bin/dpkg returned an error code (1)",
    ];
    assert_eq!(
        shown(&log),
        [
            Line::Status("unpacking tar".into()),
            Line::Status("setting up google-chrome-stable".into()),
            Line::Show("E: Sub-process /usr/bin/dpkg returned an error code (1)".into()),
        ]
    );
}
