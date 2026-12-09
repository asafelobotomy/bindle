use super::*;

fn snap(n: u32, desc: &str, kind: &str) -> Snapshot {
    Snapshot {
        number: n,
        kind: kind.into(),
        date: "2026-12-09 21:05:11".into(),
        description: desc.into(),
        ..Default::default()
    }
}

fn uki(version: &str, pkgbase: &str, path: &str, kept: bool) -> Image {
    Image {
        version: version.into(),
        pkgbase: pkgbase.into(),
        files: Files::Uki(path.into()),
        cmdline: "root=UUID=r rw rootflags=compress=zstd:3,subvol=/@ quiet".into(),
        kept,
    }
}

const NOW: &str = "7.3.7-zen1-1-zen";
const BEFORE: &str = "7.3.6-zen1-1-zen";

fn images() -> Vec<Image> {
    vec![
        uki(NOW, "linux-zen", "/EFI/Linux/arch-linux-zen.efi", false),
        uki("7.1.2-1-lts", "linux-lts", "/EFI/Linux/arch-linux-lts.efi", false),
        uki(BEFORE, "linux-zen", "/bindle/recovery/7.3.6-zen1-1-zen/arch-linux-zen.efi", true),
    ]
}

#[test]
fn options_start_the_snapshot_read_only_with_the_marker() {
    let o = options(
        "BOOT_IMAGE=/vmlinuz root=UUID=r rw rootflags=compress=zstd:3,subvolid=256,subvol=/@ quiet",
        "@.snapshots",
        12,
    );
    assert_eq!(
        o,
        "root=UUID=r quiet rootflags=compress=zstd:3,subvol=/@.snapshots/12/snapshot ro \
         systemd.mask=systemd-remount-fs.service bindle.snapshot=12"
    );
    let nested = options("root=/dev/vda2 rw", "@/.snapshots", 3);
    assert!(nested.contains("rootflags=subvol=/@/.snapshots/3/snapshot"), "{nested}");
    // Made from an entry's own options, nothing doubles up.
    assert_eq!(options(&o, "@.snapshots", 12), o);
}

#[test]
fn a_snapshot_starts_with_its_own_kernel() {
    let imgs = images();
    // Taken since today's kernel: the boot partition's image.
    let (i, lent) = choose(&[NOW.into()], &imgs, NOW).unwrap();
    assert_eq!((i.version.as_str(), i.kept, lent), (NOW, false, false));
    // Taken before the kernel update: the kept copy.
    let (i, lent) = choose(&[BEFORE.into(), "7.1.2-1-lts".into()], &imgs, NOW).unwrap();
    assert_eq!((i.version.as_str(), i.kept, lent), (BEFORE, true, false), "the running kernel's package first");
    // Only the LTS fits.
    let (i, _) = choose(&["7.1.2-1-lts".into()], &imgs, NOW).unwrap();
    assert_eq!(i.pkgbase, "linux-lts");
    // Nothing fits: today's kernel, with today's modules lent.
    let (i, lent) = choose(&["7.2.0-zen1-1-zen".into()], &imgs, NOW).unwrap();
    assert_eq!((i.version.as_str(), lent), (NOW, true));
    assert!(choose(&[], &[], NOW).is_none());
}

#[test]
fn entries_newest_first_and_limited() {
    let cands: Vec<Candidate> = (0..15)
        .map(|n| Candidate {
            snapshot: snap(n, "pacman -Syu", "pre"),
            kernels: vec![if n < 10 { BEFORE.into() } else { NOW.into() }],
        })
        .collect();
    let e = entries(&cands, &images(), NOW, "@.snapshots", GRUB_LIMIT);
    assert_eq!(e.len(), 10);
    assert_eq!(e[0].number, 14);
    assert!(e.iter().all(|e| e.number != 0), "0 is the running system");
    assert_eq!(e[0].title, "Snapshot 14  2026-12-09 21:05  pacman -Syu (before)");
    let old = e.iter().find(|e| e.number == 9).unwrap();
    assert!(old.title.ends_with(" (kernel 7.3.6-zen1-1-zen)"), "{}", old.title);
    assert_eq!(old.files, Files::Uki("/bindle/recovery/7.3.6-zen1-1-zen/arch-linux-zen.efi".into()));
    assert!(old.options.ends_with("bindle.snapshot=9"));
}

#[test]
fn grub_and_systemd_boot_entries() {
    let cands = [Candidate { snapshot: snap(4, "it's a test", "single"), kernels: vec![NOW.into()] }];
    let mut imgs = images();
    imgs.push(Image {
        version: "x".into(),
        pkgbase: "linux".into(),
        files: Files::Linux {
            kernel: "/vmlinuz-linux".into(),
            initrds: vec!["/amd-ucode.img".into(), "/initramfs-linux.img".into()],
        },
        cmdline: "root=UUID=r rw".into(),
        kept: false,
    });
    let mut e = entries(&cands, &imgs, NOW, "@.snapshots", 5);
    let g = grub_cfg(&e, "AB12-CD34");
    assert!(g.contains("menuentry 'Snapshot 4  2026-12-09 21:05  it'\\''s a test' --id bindle-snapshot-4 {"), "{g}");
    assert!(g.contains("search --no-floppy --fs-uuid --set=root AB12-CD34"));
    assert!(g.contains("chainloader /EFI/Linux/arch-linux-zen.efi root=UUID=r"));
    let l = loader_entry(&e[0]);
    assert!(l.contains("efi      /EFI/Linux/arch-linux-zen.efi\n"));
    assert!(l.contains("sort-key zz-bindle-4294967291\n"));
    e[0].files = imgs[3].files.clone();
    let g = grub_cfg(&e, "u");
    assert!(g.contains("linux /vmlinuz-linux root=UUID=r") && g.contains("initrd /amd-ucode.img /initramfs-linux.img"));
    assert!(loader_entry(&e[0]).contains("initrd   /amd-ucode.img\ninitrd   /initramfs-linux.img\n"));
    assert_eq!(grub_cfg(&[], "u").lines().count(), 1, "no entries, no submenu");
}

#[test]
fn manifests_round_trip() {
    for img in [
        uki(BEFORE, "linux-zen", "/EFI/Linux/arch-linux-zen.efi", false),
        Image {
            version: BEFORE.into(),
            pkgbase: "linux-zen".into(),
            files: Files::Linux {
                kernel: "/vmlinuz-linux-zen".into(),
                initrds: vec!["/intel-ucode.img".into(), "/initramfs-linux-zen.img".into()],
            },
            cmdline: "root=UUID=r rw".into(),
            kept: false,
        },
    ] {
        let text = manifest(&img, "20261209-2105");
        let dir = format!("/{KEPT}/{BEFORE}");
        let (back, when) = from_manifest(&text, &dir).unwrap();
        assert_eq!(when, "20261209-2105");
        assert!(back.kept);
        assert_eq!(
            (back.version, back.pkgbase, back.cmdline),
            (img.version.clone(), img.pkgbase.clone(), img.cmdline.clone())
        );
        match back.files {
            Files::Uki(p) => assert_eq!(p, format!("{dir}/arch-linux-zen.efi")),
            Files::Linux { kernel, initrds } => {
                assert_eq!(kernel, format!("{dir}/vmlinuz-linux-zen"));
                assert_eq!(initrds.len(), 2);
            }
        }
    }
    assert!(from_manifest("version=1\n", "/x").is_none());
}

#[test]
fn prune_keeps_one_older_kernel_per_package() {
    let k = |v: &str, p: &str, t: &str| (v.to_string(), p.to_string(), t.to_string());
    let kept = [
        k("7.3.5", "linux-zen", "1"),
        k("7.3.6", "linux-zen", "2"),
        k("7.3.7", "linux-zen", "3"),
        k("7.1.1", "linux-lts", "1"),
    ];
    let mut gone = prune(&kept, &["7.3.7".into(), "7.1.2".into()]);
    gone.sort();
    assert_eq!(gone, ["7.3.5", "7.3.7"], "the live kernel needs no copy; one older copy each");
}
