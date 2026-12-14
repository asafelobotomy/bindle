//! Will the installer start, and will Bindle run in it? Factory Restore and
//! the boot menu's Rollback start the Arch ISO's own kernel, which isn't
//! signed for Secure Boot, and run a copy of this computer's Bindle in the
//! ISO's live system, whose C library (glibc) is as old as the ISO.

/// The firmware's Secure Boot variable (4 attribute bytes, then 1 when on).
pub const SECURE_BOOT_VAR: &str = "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c";

/// Why the installer can't start here with Secure Boot on.
pub const SECURE_BOOT_ON: &str = "Secure Boot is on, and the Arch Linux installer isn't signed for it, so it wouldn't start. \
     Turn Secure Boot off in the firmware settings first, or start the installer from a USB stick (see bindle iso).";

/// Secure Boot is on, from the variable's bytes.
pub fn secure_boot_on(var: &[u8]) -> bool {
    var.len() == 5 && var[4] == 1
}

/// The newest glibc symbol version a program needs (`GLIBC_2.41` → (2, 41)),
/// None for a program that needs none (a static build).
pub fn glibc_needed(program: &[u8]) -> Option<(u32, u32)> {
    const TAG: &[u8] = b"GLIBC_";
    let mut best = None;
    let mut at = 0;
    while let Some(i) = program[at..].windows(TAG.len()).position(|w| w == TAG) {
        let start = at + i + TAG.len();
        let rest = &program[start..program.len().min(start + 12)];
        let text: String = rest.iter().take_while(|b| b.is_ascii_digit() || **b == b'.').map(|b| *b as char).collect();
        if let Some(v) = version(&text) {
            best = best.max(Some(v));
        }
        at = start;
    }
    best
}

/// The ISO's glibc, from its package list (`arch/pkglist.x86_64.txt`:
/// `glibc 2.44+r78+gfcfb867c58ab-1`).
pub fn iso_glibc(pkglist: &str) -> Option<(u32, u32)> {
    pkglist.lines().find_map(|l| l.strip_prefix("glibc ")).and_then(|v| {
        let v = v.trim().split(['+', '-']).next()?;
        version(v)
    })
}

/// `2.44` or `2.44.1` → (2, 44).
fn version(v: &str) -> Option<(u32, u32)> {
    let mut parts = v.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some((major, minor))
}

/// Can `program` run on an ISO with `iso` glibc? A static program always;
/// an ISO whose glibc isn't known: no (the safe answer).
pub fn runs_on(program: &[u8], iso: Option<(u32, u32)>) -> bool {
    match glibc_needed(program) {
        None => !is_dynamic(program),
        Some(need) => iso.is_some_and(|have| have >= need),
    }
}

/// An ELF program with an interpreter (`PT_INTERP`): it needs the system's
/// C library. Only 64-bit little-endian ELF is read; anything else counts
/// as dynamic.
pub fn is_dynamic(program: &[u8]) -> bool {
    let u16_at = |o: usize| program.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_at = |o: usize| program.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let u64_at = |o: usize| program.get(o..o + 8).map(|b| u64::from_le_bytes(b.try_into().expect("8 bytes")) as usize);
    if program.get(..6) != Some(b"\x7fELF\x02\x01") {
        return true;
    }
    let (Some(phoff), Some(phentsize), Some(phnum)) = (u64_at(0x20), u16_at(0x36), u16_at(0x38)) else {
        return true;
    };
    (0..phnum).any(|i| u32_at(phoff + i * phentsize) == Some(3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secure_boot_from_the_variable() {
        assert!(secure_boot_on(&[6, 0, 0, 0, 1]));
        assert!(!secure_boot_on(&[6, 0, 0, 0, 0]));
        assert!(!secure_boot_on(&[]));
    }

    #[test]
    fn glibc_versions() {
        let prog = b"\x00GLIBC_2.2.5\x00GLIBC_2.39\x00GLIBC_PRIVATE\x00GLIBC_2.41\x00";
        assert_eq!(glibc_needed(prog), Some((2, 41)));
        assert_eq!(glibc_needed(b"static"), None);
        assert_eq!(iso_glibc("filesystem 2025\nglibc 2.44+r78+gfcfb867c58ab-1\ngnupg 2.4.9-4\n"), Some((2, 44)));
        assert_eq!(iso_glibc("glibc 2.45-1\n"), Some((2, 45)));
        assert_eq!(iso_glibc("nothing\n"), None);
        assert!(runs_on(prog, Some((2, 44))) && runs_on(prog, Some((2, 41))));
        assert!(!runs_on(prog, Some((2, 40))) && !runs_on(prog, None));
    }

    #[test]
    fn this_test_program_is_read() {
        // The test binary is a normal dynamic Rust program.
        let me = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        assert!(is_dynamic(&me) && glibc_needed(&me).is_some());
        assert!(is_dynamic(b"#!/bin/sh\n"));
    }
}
