#!/bin/sh
# Managed by Bindle
# Runs in the initramfs (a late hook, or bindle-snapshot-root.service with
# systemd's) when the boot menu's "Start an earlier snapshot" entry passed
# bindle.snapshot=N. The snapshot is read-only: an overlay keeps what changes
# while it runs in memory, so the snapshot stays as it was and the next start
# is the normal system again. `bindle rollback` makes it the system for good.
# A snapshot older than the kernel that started borrows that kernel's modules
# from the system. Any failure leaves the snapshot read-only, as mounted: it
# still starts. Only shell built-ins, mount, umount, mkdir and findmnt: the
# systemd initramfs has no coreutils.
new=${1:-/sysroot}
num=
read -r cmdline </proc/cmdline
for w in $cmdline; do
    case $w in bindle.snapshot=*) num=${w#bindle.snapshot=} ;; esac
done
[ -n "$num" ] || exit 0
base=/run/bindle/snapshot
mkdir -p "$base/lower" "$base/ram" || exit 0
dev=$(findmnt -no SOURCE "$new")
dev=${dev%%\[*}
# A bind of it, and the overlay over the same mount point: a mount can't be
# moved from under systemd's shared root.
mount --bind "$new" "$base/lower" || exit 0
# Not a peer of $new: the overlay mounted there mustn't show up here too.
mount --make-private "$base/lower"
if ! { mount -t tmpfs -o mode=0755 bindle-snapshot "$base/ram" &&
    mkdir -p "$base/ram/upper" "$base/ram/work" &&
    mount -t overlay -o "lowerdir=$base/lower,upperdir=$base/ram/upper,workdir=$base/ram/work" bindle-snapshot "$new"; }; then
    echo "bindle: couldn't keep changes in memory; snapshot $num starts read-only" >&2
    umount "$base/ram" 2>/dev/null
    umount "$base/lower"
    exit 0
fi

read -r kernel </proc/sys/kernel/osrelease
# The system's own root (archinstall's @), named by the snapshot's fstab: it
# lends this kernel's modules to a snapshot older than the kernel, and its
# Bindle (first on PATH), so `bindle rollback` here knows how to
# keep a snapshot even when the snapshot's own Bindle is older.
main=
while read -r _ point fs opts _; do
    if [ "$point" != / ] || [ "$fs" != btrfs ]; then continue; fi
    IFS=,
    for o in $opts; do
        case $o in subvol=*) main=${o#subvol=} ;; esac
    done
    unset IFS
done <"$base/lower/etc/fstab"
modules=own
[ -e "$new/usr/lib/modules/$kernel/modules.dep" ] || modules=none
if [ -n "$main" ] && mkdir -p "$base/current" && mount -o "ro,subvol=$main" "$dev" "$base/current"; then
    if [ "$modules" = none ] && [ -d "$base/current/usr/lib/modules/$kernel" ] &&
        mkdir -p "$new/usr/lib/modules/$kernel" &&
        mount --bind "$base/current/usr/lib/modules/$kernel" "$new/usr/lib/modules/$kernel"; then
        modules=lent
    fi
    if [ -x "$base/current/usr/bin/bindle" ] && mkdir -p "$new/usr/local/bin" && : >"$new/usr/local/bin/bindle"; then
        mount --bind "$base/current/usr/bin/bindle" "$new/usr/local/bin/bindle"
    fi
    umount "$base/current"
fi

# Nothing installed here would last, and an update would change the real
# system's kernels on /boot: pacman refuses while this runs.
mkdir -p "$new/etc/pacman.d/hooks"
printf '%s\n' '# Managed by Bindle' '[Trigger]' 'Operation = Install' 'Operation = Upgrade' 'Operation = Remove' \
    'Type = Package' 'Target = *' '' '[Action]' \
    'Description = Refusing to change an earlier snapshot started from the boot menu...' 'When = PreTransaction' \
    "Exec = /bin/sh -c 'echo \"bindle: this is snapshot $num, started from the boot menu: nothing installed here would last. Keep it with: bindle rollback $num\" >&2; exit 1'" \
    'AbortOnFail' >"$new/etc/pacman.d/hooks/00-bindle-snapshot-start.hook"
printf 'number=%s\nkernel=%s\nmodules=%s\n' "$num" "$kernel" "$modules" >/run/bindle/snapshot-boot
echo "bindle: started snapshot $num; changes stay in memory until the next start" >&2
exit 0
