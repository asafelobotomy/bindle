//! Unit tests for the `package_conflicts` rule: what one chosen module
//! replaces, no other module of the plan installs; an AUR module's swap waits
//! for its package to build; and a stand-in (`satisfied_by`) is left alone.

use super::*;

fn sway() -> Facts {
    Facts {
        distro_id: "arch".into(),
        cpu_vendor: "amd".into(),
        gpus: vec!["amd".into()],
        ram_mib: 16000,
        ssd: true,
        virt: "none".into(),
        user: "tester".into(),
        home: "/home/tester".into(),
        desktops: vec!["sway".into()],
        desktop_tags: vec!["toolkit:other".into(), "display:wayland".into()],
        ..Default::default()
    }
}

fn installs(p: &Plan) -> Vec<String> {
    p.steps
        .iter()
        .flat_map(|s| match s {
            Step::InstallPackages { packages } | Step::InstallAur { packages } => packages.clone(),
            _ => Vec::new(),
        })
        .collect()
}

fn plan(include: &[&str], f: &Facts) -> Plan {
    let sel = Selection { include: include.iter().map(|s| s.to_string()).collect(), ..Default::default() };
    resolve(&Catalog::arch().unwrap(), f, &sel, &|_| None).unwrap()
}

#[test]
fn desktop_essentials_bring_mako_without_noti_fi() {
    let p = plan(&["desktop-essentials"], &sway());
    assert!(installs(&p).contains(&"mako".to_string()), "{:?}", p.steps);
}

#[test]
fn noti_fi_keeps_mako_out_of_the_desktop_essentials() {
    let p = plan(&["desktop-essentials", "noti-fi"], &sway());
    let pkgs = installs(&p);
    assert!(!pkgs.contains(&"mako".to_string()), "{pkgs:?}");
    assert!(pkgs.contains(&"wl-clipboard".to_string()) && pkgs.contains(&"noti-fi-bin".to_string()), "{pkgs:?}");
    let note = p.notes.iter().find(|(m, n)| m == "noti-fi" && n.contains("`mako`") && n.contains("desktop-essentials"));
    assert!(note.is_some(), "{:?}", p.notes);
    // The note is about mako alone: dunst and swaync were never planned.
    assert!(!p.notes.iter().any(|(_, n)| n.contains("`dunst`") || n.contains("`swaync`")), "{:?}", p.notes);
}

#[test]
fn an_installed_conflict_is_neither_noted_nor_installed() {
    let mut f = sway();
    f.installed.insert("mako".into());
    let sel = Selection {
        include: vec!["desktop-essentials".into(), "noti-fi".into()],
        replace_conflicts: true,
        ..Default::default()
    };
    let p = resolve(&Catalog::arch().unwrap(), &f, &sel, &|_| None).unwrap();
    assert!(!installs(&p).contains(&"mako".to_string()));
    assert!(p.replaced.contains(&("noti-fi".into(), "mako".into())));
    assert!(!p.notes.iter().any(|(_, n)| n.contains("not installing `mako`")), "{:?}", p.notes);
}

fn replacing(include: &[&str], f: &Facts) -> Plan {
    let sel = Selection {
        include: include.iter().map(|s| s.to_string()).collect(),
        replace_conflicts: true,
        ..Default::default()
    };
    resolve(&Catalog::arch().unwrap(), f, &sel, &|_| None).unwrap()
}

fn with(installed: &[&str]) -> Facts {
    let mut f = sway();
    f.installed.extend(installed.iter().map(|s| s.to_string()));
    f.aur_helper = Some("paru".into());
    f
}

#[test]
fn an_aur_swap_removes_nothing_before_its_package_has_built() {
    let p = replacing(&["qbittorrent-enhanced"], &with(&["qbittorrent"]));
    assert!(!p.steps.iter().any(|s| matches!(s, Step::RemovePackages { .. })), "{:?}", p.steps);
    let swap =
        Step::ReplaceWithAur { packages: vec!["qbittorrent-enhanced".into()], remove: vec!["qbittorrent".into()] };
    assert!(p.steps.contains(&swap), "{:?}", p.steps);
    assert!(!installs(&p).contains(&"qbittorrent-enhanced".to_string()));
    assert!(p.replaced.contains(&("qbittorrent-enhanced".into(), "qbittorrent".into())));
}

#[test]
fn a_conflict_left_after_the_aur_package_is_in_is_just_removed() {
    let p = replacing(&["qbittorrent-enhanced"], &with(&["qbittorrent", "qbittorrent-enhanced"]));
    assert!(p.steps.contains(&Step::RemovePackages { packages: vec!["qbittorrent".into()] }), "{:?}", p.steps);
    assert!(!p.steps.iter().any(|s| matches!(s, Step::ReplaceWithAur { .. })));
}

#[test]
fn uqbit_keeps_an_engine_that_is_already_installed() {
    for engine in ["qbittorrent-enhanced-nox", "qbittorrent-nox"] {
        let p = replacing(&["uqbit"], &with(&[engine]));
        assert!(p.replaced.is_empty(), "{:?}", p.replaced);
        assert!(!p.steps.iter().any(|s| matches!(s, Step::RemovePackages { .. } | Step::ReplaceWithAur { .. })));
        let pkgs = installs(&p);
        assert!(pkgs.contains(&"uqbit-bin".to_string()) && !pkgs.contains(&"qbittorrent-enhanced-nox-bin".to_string()));
        assert!(p.aur_fallback.is_empty(), "{:?}", p.aur_fallback);
        // What is recorded for the module is what this system has.
        assert!(p.contents["uqbit"].packages.contains(&engine.to_string()), "{:?}", p.contents["uqbit"]);
        assert!(!p.contents["uqbit"].aur.contains(&"qbittorrent-enhanced-nox-bin".to_string()));
    }
}

#[test]
fn uqbit_without_an_engine_installs_the_binary_with_a_repo_fallback() {
    let p = replacing(&["uqbit"], &with(&["uqbit"]));
    assert_eq!(
        installs(&p).iter().filter(|p| p.contains("qbittorrent")).collect::<Vec<_>>(),
        ["qbittorrent-enhanced-nox-bin"]
    );
    assert_eq!(p.aur_fallback.get("qbittorrent-enhanced-nox-bin").map(String::as_str), Some("qbittorrent-nox"));
}

#[test]
fn an_app_built_from_source_is_swapped_for_its_bin_once() {
    let p = replacing(&["uqview", "uqbit"], &with(&["uqview", "uqbit", "qbittorrent-nox"]));
    let swap = Step::ReplaceWithAur {
        packages: vec!["uqview-bin".into(), "uqbit-bin".into()],
        remove: vec!["uqview".into(), "uqbit".into()],
    };
    assert!(p.steps.contains(&swap), "{:?}", p.steps);
    // Once the -bin is in, its stem counts as installed and nothing is swapped or removed.
    let mut f = with(&["uqview-bin", "uqbit-bin", "qbittorrent-nox"]);
    f.provided.extend(["uqview".to_string(), "uqbit".to_string()]);
    let p = replacing(&["uqview", "uqbit"], &f);
    assert!(p.replaced.is_empty(), "{:?}", p.replaced);
    assert!(
        !p.steps.iter().any(|s| matches!(s, Step::ReplaceWithAur { .. } | Step::InstallAur { .. })),
        "{:?}",
        p.steps
    );
    assert!(f.has_package("uqview") && !f.installed.contains("uqview"));
}

#[test]
fn a_swapped_module_keeps_its_engine_fallback() {
    let p = replacing(&["uqbit"], &with(&["uqbit"]));
    let swap = Step::ReplaceWithAur { packages: vec!["uqbit-bin".into()], remove: vec!["uqbit".into()] };
    assert!(p.steps.contains(&swap), "{:?}", p.steps);
    assert_eq!(p.aur_fallback.get("qbittorrent-enhanced-nox-bin").map(String::as_str), Some("qbittorrent-nox"));
}

#[test]
fn scdr_removes_the_old_scx_devbox_once_scx_uq_is_in() {
    let mut f = sway();
    f.installed.extend(["scdr-bin", "scx-devbox-bin"].map(String::from));
    let sel = Selection { include: vec!["scdr".into()], replace_conflicts: true, ..Default::default() };
    let p = resolve(&Catalog::arch().unwrap(), &f, &sel, &|_| None).unwrap();
    let at = |pred: &dyn Fn(&Step) -> bool| p.steps.iter().position(pred).unwrap_or_else(|| panic!("{:?}", p.steps));
    // scx-uq-bin conflicts with nothing, so it goes in with the AUR helper, not a swap.
    let aur = at(&|s| matches!(s, Step::InstallAur { packages } if packages == &["scx-uq-bin"]));
    let removed = at(&|s| matches!(s, Step::RemovePackages { packages } if packages == &["scx-devbox-bin"]));
    assert!(aur < removed, "{:?}", p.steps);
    assert!(!p.steps.iter().any(|s| matches!(s, Step::ReplaceWithAur { .. })), "{:?}", p.steps);
}
