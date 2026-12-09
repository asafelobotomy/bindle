//! The Privacy add-on: what it picks on a uQ desktop with NetworkManager, and
//! the order its settings land in (after oysterAV, whose helper sets them).

use super::*;

fn facts() -> Facts {
    let all = crate::desktops::all().unwrap();
    let d = crate::desktops::by_id(&all, "uq").unwrap();
    let mut f = Facts {
        distro_id: "arch".into(),
        user: "tester".into(),
        home: "/home/tester".into(),
        networkmanager: true,
        desktops: vec!["uq".into()],
        desktop_tags: vec![format!("toolkit:{}", d.toolkit), format!("display:{}", d.display)],
        ..Default::default()
    };
    f.extras.wifi = true;
    f
}

fn plan(f: &Facts) -> Plan {
    let sel = Selection { profile: Some("privacy".into()), ..Default::default() };
    resolve(&Catalog::arch().unwrap(), f, &sel, &|_| None).unwrap()
}

fn position(p: &Plan, pred: impl Fn(&Step) -> bool) -> usize {
    p.steps.iter().position(pred).expect("step in the plan")
}

#[test]
fn privacy_addon_picks_its_apps_and_settings() {
    let p = plan(&facts());
    for id in [
        "tor-browser",
        "mullvad-browser",
        "signal",
        "proton-vpn",
        "proton-mail",
        "proton-pass",
        "proton-authenticator",
        "proton-drive-cli",
        "keepassxc",
        "metadata-cleaner",
        "network-privacy",
        "wifi-mac-privacy",
        "private-dns",
        "webrtc-privacy",
        "firefox-privacy",
        "nts-time",
        "no-coredumps",
    ] {
        assert!(p.modules.contains(&id.to_string()), "{id}: {:?} skipped {:?}", p.modules, p.skipped);
    }
    // Left for the person to choose: they change how the computer behaves.
    for id in ["tor-service", "no-connectivity-ping", "mullvad-vpn", "opensnitch", "proton-mail-bridge"] {
        assert!(!p.modules.contains(&id.to_string()), "{id}");
    }
}

#[test]
fn oysterav_adds_webrtc_prefs_after_firefox_policy_is_written() {
    let p = plan(&facts());
    let policy = position(
        &p,
        |s| matches!(s, Step::WriteFile { file, .. } if file.path == "/etc/firefox/policies/policies.json"),
    );
    let webrtc = position(&p, |s| matches!(s, Step::RunAsRoot { argv, .. } if argv.iter().any(|a| a == "webrtc-on")));
    let oysterav =
        position(&p, |s| matches!(s, Step::InstallAur { packages, .. } if packages.iter().any(|a| a == "oysterav")));
    assert!(policy < webrtc && oysterav < webrtc, "policy {policy}, oysterAV {oysterav}, webrtc {webrtc}");
}

#[test]
fn private_dns_points_resolv_conf_at_resolved_then_asks_oysterav() {
    let p = plan(&facts());
    let tmpfiles = position(
        &p,
        |s| matches!(s, Step::WriteFile { file, .. } if file.path == "/etc/tmpfiles.d/50-bindle-resolv.conf"),
    );
    let dns = position(&p, |s| matches!(s, Step::RunAsRoot { argv, .. } if argv.iter().any(|a| a == "dns-quad9")));
    assert!(tmpfiles < dns);
    assert!(
        p.steps.iter().any(
            |s| matches!(s, Step::EnableUnits { units } if units.contains(&"systemd-resolved.service".to_string()))
        )
    );
}

#[test]
fn without_networkmanager_the_network_settings_are_skipped() {
    let mut f = facts();
    f.networkmanager = false;
    let p = plan(&f);
    for id in ["network-privacy", "private-dns"] {
        assert!(p.skipped.iter().any(|(m, _)| m == id), "{id}");
    }
}

/// The same rule outside the add-on: hauler-browser runs `hauler browser
/// install`, which the hauler module builds from the AUR.
#[test]
fn commands_of_a_module_that_needs_an_aur_module_wait_for_it() {
    let sel = Selection { include: vec!["hauler-browser".into()], ..Default::default() };
    let p = resolve(&Catalog::arch().unwrap(), &facts(), &sel, &|_| None).unwrap();
    let aur = position(
        &p,
        |s| matches!(s, Step::InstallAur { packages } if packages.iter().any(|a| a.starts_with("hauler"))),
    );
    let cmd = position(&p, |s| matches!(s, Step::RunAsRoot { module, .. } if module == "hauler-browser"));
    assert!(aur < cmd, "AUR {aur}, hauler browser install {cmd}");
}
