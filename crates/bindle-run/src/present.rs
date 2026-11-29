//! Text shared by every frontend: step descriptions, the plan review, the
//! install summary and module details.

use bindle_core::builtins::{self, Ctx};
use bindle_core::catalog::{AssetKind, Module};
use bindle_core::{Facts, Plan, Step};

/// What a module installs and changes, for the wizard's detail pane.
/// Builtins are expanded for this machine.
pub fn module_details(m: &Module, facts: &Facts) -> Vec<String> {
    let mut out = Vec::new();
    let mut add = |label: &str, items: &[String]| {
        if !items.is_empty() {
            out.push(format!("{label}: {}", items.join(", ")));
        }
    };
    if let Some(b) = &m.builtin {
        let e = builtins::expand(b, &Ctx { facts, multilib: facts.multilib_enabled });
        if e.aur_bootstrap {
            add("Builds from the AUR", &[builtins::AUR_HELPER.to_string()]);
        }
        add("Installs (for this machine)", &e.packages);
        add("Writes", &e.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>());
        add("Adds to /etc/fstab", &e.mounts.iter().map(|m| m.line().replace('\t', " ")).collect::<Vec<_>>());
        add("Enables", &e.enable);
    }
    add("Installs", &m.packages);
    add("From the AUR", &m.aur);
    let releases: Vec<String> = m
        .releases
        .iter()
        .map(|r| match r.kind() {
            Some(AssetKind::AppImage) => format!("{} {} (AppImage in ~/.local/bin)", r.repo, r.tag),
            _ => format!("{} {}", r.repo, r.tag),
        })
        .collect();
    add("From GitHub, checksum-pinned", &releases);
    add("Replaces if installed", &m.package_conflicts);
    let pacman: Vec<String> =
        m.pacman.iter().map(|(k, v)| if v.is_empty() { k.clone() } else { format!("{k} = {v}") }).collect();
    add("Sets in pacman.conf", &pacman);
    add("Enables repository", &m.repos.iter().map(|r| format!("[{r}]")).collect::<Vec<_>>());
    add("Writes", &m.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>());
    add("Enables", &m.enable);
    add("Adds you to group", &m.groups);
    let cmds: Vec<String> = m
        .root_commands
        .iter()
        .chain(&m.user_commands)
        .map(|c| if c.argv[0] == "sh" { "a setup script (see the review)".into() } else { c.argv.join(" ") })
        .collect();
    add("Runs", &cmds);
    out
}

pub fn plan_lines(p: &Plan) -> Vec<String> {
    let mut out = Vec::new();
    let changes = p.provided.len() + p.pulled_in.len() + p.replaced.len() + p.skipped.len();
    out.push(format!("{} modules selected", p.modules.len()));
    out.extend(p.pulled_in.iter().map(|(dep, by)| format!("  + {dep}, needed by {by}")));
    out.extend(p.replaced.iter().map(|(id, pkg)| format!("  ~ {id} replaces the installed {pkg}")));
    out.extend(p.provided.iter().map(|(id, why)| format!("  ✓ {id}: {why}")));
    out.extend(p.skipped.iter().map(|(id, why)| format!("  - {id} skipped: {why}")));
    if changes > 0 {
        out.push(String::new());
    }
    if p.is_empty() {
        out.push("Nothing to do: this system already matches the selection.".into());
    } else {
        out.push(format!("Steps ({}):", p.steps.len()));
    }
    for (i, step) in p.steps.iter().enumerate() {
        let who = if step.privileged() { "root" } else { "user" };
        out.push(format!("{:>2}. [{who}] {}", i + 1, describe(step)));
        out.extend(written(step).iter().map(|l| format!("           │ {l}")));
    }
    if !p.notes.is_empty() {
        out.push(String::new());
        out.push("Notes:".into());
        out.extend(p.notes.iter().map(|(id, n)| format!("  • {id}: {n}")));
    }
    out.push(String::new());
    out.push(format!("Modules: {}", p.modules.join(", ")));
    out
}

/// The exact lines a step writes, for the review.
pub fn written(step: &Step) -> Vec<String> {
    match step {
        Step::WriteFile { file, .. } => {
            file.content.lines().filter(|l| *l != "# Managed by Bindle").map(String::from).collect()
        }
        Step::MountAtBoot { entries } => entries.iter().map(|e| e.line().replace('\t', "  ")).collect(),
        _ => Vec::new(),
    }
}

pub fn describe(step: &Step) -> String {
    match step {
        Step::EditPacmanConf { options, enable_repos } => {
            let mut parts: Vec<String> =
                options.iter().map(|(k, v)| if v.is_empty() { k.clone() } else { format!("{k}={v}") }).collect();
            parts.extend(enable_repos.iter().map(|r| format!("enable [{r}]")));
            format!("edit /etc/pacman.conf: {}", parts.join(", "))
        }
        Step::RemovePackages { packages } => {
            format!("remove {} (replaced by the modules above)", packages.join(" "))
        }
        Step::InstallPackages { packages } => {
            format!("full system upgrade, then install ({}): {}", packages.len(), packages.join(" "))
        }
        Step::WriteFile { module, file } if file.mode == 0o644 => format!("write {} [{module}]", file.path),
        Step::WriteFile { module, file } => format!("write {} (mode {:o}) [{module}]", file.path, file.mode),
        Step::EnableUnits { units } => format!("systemctl enable {}", units.join(" ")),
        Step::DisableUnits { units } => {
            format!("systemctl disable {} (replaced by the modules above)", units.join(" "))
        }
        Step::RemoveFiles { paths } => format!("remove {} (written for a module you replaced)", paths.join(" ")),
        Step::MountAtBoot { entries } => {
            let dirs: Vec<&str> = entries.iter().map(|e| e.dir.as_str()).collect();
            format!("add to /etc/fstab, to mount at startup: {}", dirs.join(", "))
        }
        Step::AddToGroups { user, groups } => format!("usermod -aG {} {user}", groups.join(",")),
        Step::RunAsRoot { module, argv } | Step::RunAsUser { module, argv, .. } => {
            format!("{} [{module}]", argv.join(" "))
        }
        Step::RebuildInitramfs => "mkinitcpio -P".into(),
        Step::InstallReleases { assets } => {
            let names: Vec<String> = assets.iter().map(|a| format!("{} {}", a.name, a.tag)).collect();
            format!("download and install from GitHub (checksum-pinned): {}", names.join(", "))
        }
        Step::BootstrapAurHelper { package } => format!("build and install {package} from the AUR"),
        Step::ReplaceWithAur { packages, remove } if packages.is_empty() => {
            format!("remove {} (replaced by the modules above)", remove.join(" "))
        }
        Step::ReplaceWithAur { packages, remove } => {
            format!("build {} from the AUR; once built, it replaces {}", packages.join(" "), remove.join(" "))
        }
        Step::InstallAur { packages } => format!("paru -S --needed {}", packages.join(" ")),
    }
}

/// Summary of what the installer chose, for `bindle archinstall` and the
/// wizard's first screen.
/// What the installer set up, for the first screen of every frontend.
#[derive(Debug, Clone, serde::Serialize)]
pub struct InstallSummary {
    /// "Installed 2026-11-08 by archinstall", when Bindle could tell.
    pub installed: Option<String>,
    /// Where the summary comes from (archinstall's log, pacman.log, the live system).
    pub source: String,
    /// Known fields only, in display order.
    pub rows: Vec<(String, String)>,
    /// Modules the installer already set up: (module id, why).
    pub provided: Vec<(String, String)>,
    pub advice: Vec<String>,
}

pub fn install_summary(f: &Facts) -> InstallSummary {
    use bindle_core::install::{self, Source};
    let r = &f.install;
    let dash = || "—".to_string();
    let opt = |v: &Option<String>| v.clone().unwrap_or_else(dash);
    let yes = |v: Option<bool>| v.map_or_else(dash, |b| if b { "yes".into() } else { "no".into() });
    let source = match r.source {
        Source::ArchinstallLog => "archinstall's logged config (exact)",
        Source::PacmanLog => "rebuilt from pacman.log (inferred)",
        Source::Unknown => "no installer record found; showing the live system",
    };
    let installed = (r.installed_at.is_some() || r.installer.is_some())
        .then(|| format!("Installed {} by {}", opt(&r.installed_at).get(..10).unwrap_or("—"), opt(&r.installer)));
    let source = match &r.archinstall_version {
        Some(v) => format!("{source} · archinstall {v}"),
        None => source.to_string(),
    };
    let data = bindle_core::desktops::all().unwrap_or_default();
    let names: Vec<String> = f
        .desktops
        .iter()
        .map(|id| bindle_core::desktops::by_id(&data, id).map_or(id.clone(), |d| d.name.clone()))
        .collect();
    let desktops = if names.is_empty() { "no desktop detected".into() } else { names.join(", ") };
    let mut storage = vec![r.root_fs.clone().unwrap_or_else(|| f.root_fs.clone())];
    storage.extend(r.encryption.clone().filter(|e| e != "no_encryption"));
    storage.extend(r.snapshots.clone());
    let greeter = match (&r.greeter, &f.display_manager) {
        // Compare loosely: plasma-login-manager runs as plasmalogin.service.
        (Some(g), Some(dm)) if !g.replace('-', "").starts_with(&dm.replace('-', "")) => format!("{g} (running: {dm})"),
        (g, dm) => g.clone().or(dm.clone()).unwrap_or_else(dash),
    };
    let swap = match (r.zram, &r.zram_algorithm) {
        (Some(true), Some(a)) => format!("zram ({a})"),
        (Some(true), None) => "zram".into(),
        (Some(false), _) => "no zram".into(),
        _ => {
            if f.zram_active {
                "zram (active)".into()
            } else {
                dash()
            }
        }
    };
    let rows = [
        ("Profile", r.profile.as_ref().map_or(desktops.clone(), |p| format!("{p} · {desktops}"))),
        ("Plasma", opt(&r.plasma_flavor)),
        ("Greeter", greeter),
        ("Graphics", opt(&r.gfx_driver)),
        ("Kernels", if r.kernels.is_empty() { dash() } else { r.kernels.join(", ") }),
        ("Bootloader", format!("{}{}", f.bootloader, if r.uki == Some(true) { " · UKI" } else { "" })),
        ("Storage", storage.join(" · ")),
        ("Swap", swap),
        (
            "Network",
            // archinstall's network_config types, in words.
            r.network.as_deref().map_or_else(dash, |n| match n {
                "nm" => "NetworkManager".into(),
                "nm_iwd" => "NetworkManager (iwd backend)".into(),
                "iso" => "copied from the ISO".into(),
                other => other.into(),
            }),
        ),
        ("Audio", opt(&r.audio)),
        ("Bluetooth", yes(r.bluetooth)),
        ("Power", opt(&r.power)),
        ("Printing", yes(r.printing)),
        ("Firewall", opt(&r.firewall)),
        ("Fonts", if r.fonts.is_empty() { dash() } else { format!("{} packages", r.fonts.len()) }),
        ("32-bit (multilib)", yes(r.multilib.or(Some(f.multilib_enabled)))),
        (
            "Locale",
            [&r.locale, &r.keyboard, &r.timezone].iter().filter_map(|x| x.as_deref()).collect::<Vec<_>>().join(" · "),
        ),
        ("Extra pkgs", if r.extra_packages.is_empty() { dash() } else { r.extra_packages.join(" ") }),
    ];
    // Unknown values say nothing; leave them out.
    let rows = rows.into_iter().filter(|(_, v)| !v.is_empty() && v != "—").map(|(k, v)| (k.to_string(), v)).collect();
    InstallSummary {
        installed,
        source,
        rows,
        provided: r.provided().into_iter().collect(),
        advice: install::advisories(f),
    }
}

/// The install summary as text: `bindle archinstall` and the terminal
/// wizard's first screen (short lines: it opens in terminals as small as 80×24).
pub fn install_lines(f: &Facts) -> Vec<String> {
    let s = install_summary(f);
    let mut out: Vec<String> = s.installed.into_iter().collect();
    out.push(format!("Source: {}", s.source));
    out.push(String::new());
    out.extend(s.rows.iter().map(|(k, v)| format!("  {k:<11} {v}")));
    if !s.provided.is_empty() {
        out.push(String::new());
        out.push("Already set up — Bindle will build on these, not redo them:".into());
        out.extend(s.provided.iter().map(|(id, why)| format!("  ✓ {id:<16} {why}")));
    }
    if !s.advice.is_empty() {
        out.push(String::new());
        out.push("Suggestions:".into());
        out.extend(s.advice.iter().map(|a| format!("  • {a}")));
    }
    out
}
