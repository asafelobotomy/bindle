//! Tests for selfupdate.rs.
use super::*;

#[test]
fn versions_and_tags() {
    assert!(newer("0.1.8", "v0.1.9") && newer("0.1.8", "v0.2.0"));
    assert!(!newer("0.1.8", "v0.1.8") && !newer("0.1.9", "v0.1.8"));
}

#[test]
fn tags_from_the_network_are_checked() {
    for ok in ["v0.1.9", "v10.20.30", "v0.2.0-rc.1", "v1.0.0-beta2"] {
        assert!(valid_tag(ok), "{ok}");
    }
    for bad in [
        "",
        "v",
        "0.1.9",
        "v0.1",
        "v0.1.9.1",
        "v0.1.x",
        "v0.1.9-",
        "v0.1.9-a/b",
        "v0.1.9/../..",
        "../v0.1.9",
        "v0.1.9\n",
        "v0.1.9 ",
        "v.1.9",
        "v0..9",
        "v0.1.9-rc_1",
    ] {
        assert!(!valid_tag(bad), "{bad:?}");
    }
}

#[test]
fn the_signed_version_must_name_a_newer_tag() {
    assert!(check_version("v0.1.9\n", "v0.1.9", "0.1.8").is_ok());
    assert!(check_version("v0.1.9", "v0.1.9", "0.1.8").is_ok());
    // An old signed release served as the latest one.
    assert!(check_version("v0.1.7\n", "v0.1.9", "0.1.8").is_err());
    assert!(check_version("v0.1.9\n\n", "v0.1.9", "0.1.8").is_err());
    assert!(check_version(" v0.1.9\n", "v0.1.9", "0.1.8").is_err());
    // Same or older than the running one.
    assert!(check_version("v0.1.8\n", "v0.1.8", "0.1.8").is_err());
    assert!(check_version("v0.1.7\n", "v0.1.7", "0.1.8").is_err());
    let err = check_version("v0.1.7\n", "v0.1.7", "0.1.8").unwrap_err().to_string();
    assert!(err.contains("not downgrading"), "{err}");
}

#[test]
fn download_refuses_bad_or_older_tags_before_touching_anything() {
    let dir = std::env::temp_dir().join(format!("bindle-selfupdate-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("keep"), b"").unwrap();
    let loc = Location::AppImage("/nonexistent/Bindle.AppImage".into());
    assert!(download("../../x", "0.1.8", &loc, &dir).is_err());
    assert!(download("v0.1.7", "0.1.8", &loc, &dir).is_err());
    assert!(download("v0.1.8", "0.1.8", &loc, &dir).is_err());
    // Refused before the old download directory was cleared.
    assert!(dir.join("keep").exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn where_bindle_runs_decides_what_is_replaced() {
    let yes = |_: &Path| true;
    let no = |_: &Path| false;
    assert!(matches!(location(Path::new(INSTALLED), None, &no), Location::Installed { .. }));
    let app = Path::new("/home/u/Apps/Bindle.AppImage");
    assert_eq!(
        location(Path::new("/tmp/.mount/usr/bin/bindle"), Some(app), &yes),
        Location::AppImage(app.display().to_string())
    );
    assert!(matches!(location(Path::new("/x"), Some(app), &no), Location::Elsewhere(_)));
    assert!(matches!(location(Path::new("/home/u/bindle/target/debug/bindle"), None, &yes), Location::Elsewhere(_)));
    assert_eq!(files(&Location::Installed { gui: true }).len(), 2);
    assert_eq!(files(&Location::AppImage("/a".into()))[0], ("Bindle-x86_64.AppImage", "/a".to_string()));
    assert!(files(&Location::Elsewhere("/x".into())).is_empty());
}

#[test]
fn checksums_and_signatures() {
    let sum = "a".repeat(64);
    let sums = format!("{sum}  bindle-x86_64\n{}  *Bindle-x86_64.AppImage\n", "B".repeat(64));
    assert_eq!(sum_for(&sums, "bindle-x86_64"), Some(sum));
    assert_eq!(sum_for(&sums, "Bindle-x86_64.AppImage"), Some("b".repeat(64)));
    assert_eq!(sum_for(&sums, "bindle"), None);
    let status = format!("[GNUPG:] GOODSIG X\n[GNUPG:] VALIDSIG {SIGNING_FPR} 2026-11-11 1\n");
    assert!(valid_signature(&status, SIGNING_FPRS));
    assert!(valid_signature(&status, &["0000", SIGNING_FPR]));
    assert!(!valid_signature("[GNUPG:] VALIDSIG 0000 2026", SIGNING_FPRS));
    // The retired key (signed up to v0.1.9) can't sign an update.
    let retired = "[GNUPG:] VALIDSIG 75C40FA127FBF8D4FBF9E710FAC40EFFE02D69FC 2026-11-15 1";
    assert!(!valid_signature(retired, SIGNING_FPRS));
    assert!(!valid_signature(&status, &[]));
    assert!(KEY.starts_with("-----BEGIN PGP PUBLIC KEY BLOCK-----"));
}

/// install.sh, the release workflow and this file trust the same keys.
#[test]
fn every_copy_trusts_the_same_keys() {
    let line = |text: &str, key: &str| -> String {
        let l = text.lines().find(|l| l.trim_start().starts_with(key)).unwrap();
        l.split_once(['=', ':']).unwrap().1.trim().trim_matches('"').to_string()
    };
    let want = SIGNING_FPRS.join(" ");
    assert_eq!(line(include_str!("../../../install.sh"), "SIGNING_FPRS="), want);
    assert_eq!(line(include_str!("../../../.github/workflows/release.yml"), "SIGNING_FPRS:"), want);
    assert!(SIGNING_FPRS.contains(&SIGNING_FPR));
}

#[test]
#[ignore = "downloads this version's release from GitHub"]
fn own_static_build_is_downloaded_and_checked() {
    let dir = std::env::temp_dir().join(format!("bindle-own-{}", std::process::id()));
    let (path, sha) = download_own("bindle-x86_64", &dir).unwrap();
    let data = fs::read(&path).unwrap();
    assert_eq!(sha.len(), 64);
    assert!(!bindle_core::recover::live::is_dynamic(&data), "the release's bindle-x86_64 is static");
    let _ = fs::remove_dir_all(&dir);
}
