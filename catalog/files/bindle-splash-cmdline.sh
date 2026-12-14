#!/bin/sh
# Managed by Bindle
# The boot-splash module's kernel command line: put the words that show a boot
# splash instead of the boot's text on the kernel command line, wherever this
# system keeps it: /etc/kernel/cmdline (unified kernel images; made from the
# running command line when UKIs are in use without one), GRUB's default line,
# and systemd-boot's own entries. Words already there are left alone, so it
# can run again. `remove` takes out "splash" only (the rest may have been
# there before, and is harmless).
set -eu
WORDS="quiet splash loglevel=3 rd.udev.log_level=3 systemd.show_status=auto"
mode=${1:-add}
ROOT=${BINDLE_SPLASH_ROOT:-}

# $1 = a command line; prints it with WORDS added (add) or taken out (remove).
edit() {
    line=$1
    words=$WORDS
    [ "$mode" = remove ] && words=splash
    for w in $words; do
        case "$mode" in
            add)
                case " $line " in *" $w "*) ;; *) line="${line:+$line }$w" ;; esac ;;
            remove)
                line=$(printf ' %s ' "$line" | sed "s/ $w / /g; s/^ *//; s/ *\$//") ;;
        esac
    done
    printf '%s' "$line"
}

cmdline=$ROOT/etc/kernel/cmdline
ukis=$(ls "$ROOT"/boot/EFI/Linux/*.efi "$ROOT"/efi/EFI/Linux/*.efi "$ROOT"/boot/efi/EFI/Linux/*.efi 2>/dev/null || true)
if [ ! -f "$cmdline" ] && [ -n "$ukis" ] && [ "$mode" = add ]; then
    # mkinitcpio builds UKIs from the running command line when this file is
    # missing; keep that line, without what the boot menu adds for one start.
    running=$(tr ' ' '\n' < "${BINDLE_SPLASH_PROC:-/proc/cmdline}" |
        grep -v -e '^BOOT_IMAGE=' -e '^initrd=' -e '^bindle\.snapshot=' -e '^$' | tr '\n' ' ')
    mkdir -p "$(dirname "$cmdline")"
    printf '%s\n' "$(edit "${running% }")" > "$cmdline"
elif [ -f "$cmdline" ]; then
    new=$(edit "$(tr '\n' ' ' < "$cmdline" | sed 's/ *$//')")
    printf '%s\n' "$new" > "$cmdline"
fi

grub=$ROOT/etc/default/grub
if [ -f "$grub" ] && grep -q '^GRUB_CMDLINE_LINUX_DEFAULT=' "$grub"; then
    old=$(sed -n 's/^GRUB_CMDLINE_LINUX_DEFAULT=["'"'"']\{0,1\}\([^"'"'"']*\)["'"'"']\{0,1\}$/\1/p' "$grub" | tail -n1)
    new=$(edit "$old")
    if [ "$new" != "$old" ]; then
        tmp=$(mktemp)
        awk -v v="$new" '/^GRUB_CMDLINE_LINUX_DEFAULT=/ { print "GRUB_CMDLINE_LINUX_DEFAULT=\"" v "\""; next } { print }' "$grub" > "$tmp"
        cat "$tmp" > "$grub"
        rm -f "$tmp"
    fi
fi

for e in "$ROOT"/boot/loader/entries/*.conf "$ROOT"/efi/loader/entries/*.conf; do
    [ -f "$e" ] || continue
    case "${e##*/}" in bindle-snapshot-*) continue ;; esac
    grep -q '^options' "$e" || continue
    old=$(sed -n 's/^options[[:space:]]*//p' "$e" | head -n1)
    new=$(edit "$old")
    [ "$new" = "$old" ] && continue
    tmp=$(mktemp)
    awk -v v="$new" 'done != 1 && /^options/ { print "options " v; done = 1; next } { print }' "$e" > "$tmp"
    cat "$tmp" > "$e"
    rm -f "$tmp"
done
