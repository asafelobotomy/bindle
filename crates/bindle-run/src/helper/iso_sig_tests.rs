//! Real gpg keys and signatures: an armored keyring like archlinux-keyring's
//! (since it switched to armor) and a binary one both check an ISO.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;

struct Rig {
    dir: PathBuf,
    fpr: String,
}

fn gpg(home: &Path, args: &[&str]) -> std::process::Output {
    let out = Command::new("gpg").env("GNUPGHOME", home).arg("--batch").args(args).output().expect("gpg runs");
    assert!(out.status.success(), "gpg {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    out
}

/// A signing key, an "ISO" signed with it, and the key exported both ways.
fn rig(name: &str) -> Option<Rig> {
    if Command::new("gpg").arg("--version").output().is_err() || Command::new("gpgv").arg("--version").output().is_err()
    {
        eprintln!("gpg/gpgv missing: skipped");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("bindle-isosig-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let home = dir.join("home");
    fs::create_dir_all(&home).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
    gpg(
        &home,
        &["--passphrase", "", "--quick-gen-key", "Test Releng <releng@example.org>", "ed25519", "sign", "never"],
    );
    let list = String::from_utf8(gpg(&home, &["--with-colons", "--list-keys"]).stdout).unwrap();
    let fpr = list.lines().find_map(|l| l.strip_prefix("fpr:")).unwrap().trim_matches(':').to_string();
    fs::write(dir.join("archlinux-x86_64.iso"), b"pretend installer image").unwrap();
    let iso = dir.join("archlinux-x86_64.iso");
    let sig = dir.join("archlinux-x86_64.iso.sig");
    gpg(&home, &["--yes", "--output", sig.to_str().unwrap(), "--detach-sign", iso.to_str().unwrap()]);
    gpg(&home, &["--yes", "--armor", "--output", dir.join("armored.gpg").to_str().unwrap(), "--export"]);
    gpg(&home, &["--yes", "--output", dir.join("binary.gpg").to_str().unwrap(), "--export"]);
    fs::write(dir.join("revoked"), "").unwrap();
    Some(Rig { dir, fpr })
}

impl Rig {
    fn check(&self, ring: &str) -> Result<()> {
        let d = &self.dir;
        verify_with(
            &d.join(ring),
            &d.join("revoked"),
            &d.join("archlinux-x86_64.iso"),
            &d.join("archlinux-x86_64.iso.sig"),
        )
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn an_armored_keyring_checks_a_good_iso() {
    let Some(r) = rig("armored") else { return };
    assert!(fs::read(r.dir.join("armored.gpg")).unwrap().starts_with(b"-----BEGIN PGP"));
    r.check("armored.gpg").expect("good signature through an armored keyring");
}

#[test]
fn a_binary_keyring_still_works() {
    let Some(r) = rig("binary") else { return };
    r.check("binary.gpg").expect("good signature through a binary keyring");
}

#[test]
fn a_changed_iso_is_refused_and_says_why() {
    let Some(r) = rig("bad") else { return };
    fs::write(r.dir.join("archlinux-x86_64.iso"), b"something else").unwrap();
    let e = r.check("armored.gpg").unwrap_err().to_string();
    assert!(e.contains("isn't a good one") && e.contains("damaged"), "{e}");
}

#[test]
fn a_revoked_key_is_refused() {
    let Some(r) = rig("revoked") else { return };
    fs::write(r.dir.join("revoked"), format!("{}\n", r.fpr)).unwrap();
    let e = r.check("armored.gpg").unwrap_err().to_string();
    assert!(e.contains("revoked"), "{e}");
}

#[test]
fn no_temporary_files_are_left() {
    let Some(r) = rig("clean") else { return };
    let before = leftovers();
    r.check("armored.gpg").unwrap();
    assert_eq!(leftovers(), before);
}

fn leftovers() -> usize {
    let me = format!("bindle-isosig-{}-", std::process::id());
    fs::read_dir(std::env::temp_dir())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(&me))
        .count()
}

/// The real thing, by hand: `BINDLE_REAL_ISO=dir/with/iso+sig
/// BINDLE_REAL_KEYRINGS=/usr/share/pacman/keyrings cargo test -- --ignored real_arch_iso`.
#[test]
#[ignore = "needs a downloaded Arch ISO and archlinux-keyring"]
fn real_arch_iso() {
    let iso_dir = PathBuf::from(std::env::var("BINDLE_REAL_ISO").expect("BINDLE_REAL_ISO"));
    let rings =
        PathBuf::from(std::env::var("BINDLE_REAL_KEYRINGS").unwrap_or_else(|_| "/usr/share/pacman/keyrings".into()));
    verify_with(
        &rings.join("archlinux.gpg"),
        &rings.join("archlinux-revoked"),
        &iso_dir.join("archlinux-x86_64.iso"),
        &iso_dir.join("archlinux-x86_64.iso.sig"),
    )
    .expect("the real ISO checks out");
}
