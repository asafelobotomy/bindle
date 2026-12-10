//! The Arch ISO's signature, checked against pacman's own keyring of Arch's
//! developers (archlinux-keyring) and the keys it no longer trusts.
//!
//! archlinux-keyring ships `archlinux.gpg` ASCII-armored, and gpgv only reads
//! binary keyrings: given the armored file it finds no key at all (NO_PUBKEY).
//! So an armored keyring is turned into a binary one first, with gpg, in a
//! private folder that is removed afterwards.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, anyhow, bail};

pub const KEYRING: &str = "/usr/share/pacman/keyrings/archlinux.gpg";
pub const REVOKED: &str = "/usr/share/pacman/keyrings/archlinux-revoked";

/// The ISO carries a good signature by a key of Arch's that isn't revoked.
pub fn verify_iso(iso: &Path, sig: &Path) -> Result<()> {
    verify_with(Path::new(KEYRING), Path::new(REVOKED), iso, sig)
}

pub(crate) fn verify_with(keyring: &Path, revoked: &Path, iso: &Path, sig: &Path) -> Result<()> {
    let work = Work::new()?;
    let binary = binary_keyring(keyring, &work.0)?;
    let out = Command::new("gpgv")
        .env("GNUPGHOME", &work.0)
        .args(["--status-fd", "1", "--keyring"])
        .arg(&binary)
        .arg(sig)
        .arg(iso)
        .output()
        .context("start gpgv")?;
    let status = String::from_utf8_lossy(&out.stdout);
    let fpr = status
        .lines()
        .find_map(|l| l.strip_prefix("[GNUPG:] VALIDSIG "))
        .and_then(|rest| rest.split_whitespace().next())
        .ok_or_else(|| anyhow!("the ISO's signature isn't a good one by a key of Arch's{}", why(&status)))?;
    let revoked = fs::read_to_string(revoked).unwrap_or_default();
    if revoked.lines().any(|l| l.split(':').next().unwrap_or("").trim().eq_ignore_ascii_case(fpr)) {
        bail!("the ISO is signed with a key Arch has revoked ({fpr})");
    }
    Ok(())
}

/// What gpgv said, in words, for the error.
fn why(status: &str) -> String {
    let has = |k: &str| status.lines().any(|l| l.starts_with(&format!("[GNUPG:] {k}")));
    let reason = if has("BADSIG") {
        "the download is damaged or doesn't match its signature; try again"
    } else if has("NO_PUBKEY") {
        "the signing key isn't in pacman's Arch keyring; update archlinux-keyring and try again"
    } else if has("EXPKEYSIG") || has("REVKEYSIG") {
        "the signing key has expired or been revoked"
    } else {
        return String::new();
    };
    format!(" ({reason})")
}

/// The keyring as gpgv can read it: as it is when binary, else de-armored
/// into `dir`.
fn binary_keyring(keyring: &Path, dir: &Path) -> Result<PathBuf> {
    let bytes = fs::read(keyring).with_context(|| format!("read {}", keyring.display()))?;
    if !bytes.trim_ascii_start().starts_with(b"-----BEGIN PGP") {
        return Ok(keyring.to_path_buf());
    }
    // Files, not pipes: the keyring is over a megabyte, more than a pipe holds.
    let path = dir.join("archlinux.gpg");
    let out = Command::new("gpg")
        .env("GNUPGHOME", dir)
        .args(["--batch", "--yes", "--dearmor", "--output"])
        .arg(&path)
        .arg(keyring)
        .output()
        .context("start gpg to read pacman's Arch keyring")?;
    if !out.status.success() || fs::metadata(&path).map_or(0, |m| m.len()) == 0 {
        bail!("couldn't read pacman's Arch keyring: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(path)
}

/// A private folder for gpg, removed when dropped.
struct Work(PathBuf);

impl Work {
    fn new() -> Result<Self> {
        use std::os::unix::fs::DirBuilderExt;
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("bindle-isosig-{}-{nanos}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).with_context(|| format!("create {}", dir.display()))?;
        Ok(Self(dir))
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
#[path = "iso_sig_tests.rs"]
mod tests;
