#!/usr/bin/env bash
# Bindle: install Arch Linux from the live ISO in one wizard (`bindle install`):
# network, desktop, disk and user, then everything is installed before the
# first reboot.
#
#   curl -fsSLO https://github.com/asafelobotomy/bindle/releases/latest/download/install.sh
#   bash install.sh                 # this copy is in the release's signed SHA256SUMS
#   curl -fsSL https://raw.githubusercontent.com/asafelobotomy/bindle/main/install.sh | bash
#
# No arguments: `bindle install`. `iso …` (or any options, e.g. --desktop plasma
# --profile gaming --yes) runs `bindle iso`, which opens archinstall's own menu
# with Bindle's presets instead; `install …` passes options to `bindle install`.
# Environment:
#   BINDLE_VERSION   release tag to fetch, e.g. v0.2.0 (default: latest)
#   BINDLE_REPO      GitHub owner/repo (default: asafelobotomy/bindle)
#   BINDLE_BASE_URL  override the download location entirely (testing/mirrors);
#                    downloads are still verified against the signing key below
#   BINDLE_INSECURE=1  allow a non-https BINDLE_BASE_URL (http://, file://;
#                    local testing only; the signature is still checked)
#   BINDLE_FORCE=1   skip the live-ISO check; only together with --dry-run
#
# The binary is checked against SHA256SUMS, and SHA256SUMS against a detached
# signature by the release key embedded here, so a tampered release fails.
# The release's VERSION file (in SHA256SUMS, so signed too) must name the tag
# asked for, so an older signed release can't be passed off as the latest.
set -euo pipefail

# Release signing keys: packaging/bindle-release.asc (see SECURITY.md). A
# release signed by any of SIGNING_FPRS is accepted (two during a key
# rotation). RETIRED_FPR signed releases up to RETIRED_UNTIL and is accepted
# only for those, so `BINDLE_VERSION=v0.1.8` still installs.
SIGNING_FPRS="CCFF34EE4CC0AE7CC6865E927C230DE2DE41DF9C"
RETIRED_FPR=75C40FA127FBF8D4FBF9E710FAC40EFFE02D69FC
RETIRED_UNTIL=v0.1.9
SIGNING_KEY='-----BEGIN PGP PUBLIC KEY BLOCK-----

mDMEavmesxYJKwYBBAHaRw8BAQdANqKQkVEzAI5BkMLuT0q0s0JCRFiJtmf58GzA
a56Jmb60FkJpbmRsZSByZWxlYXNlIHNpZ25pbmeIlgQTFgoAPhYhBMz/NO5MwK58
xoZeknwjDeLeQd+cBQJq+Z6zAhsDBQkFo5qABQsJCAcCBhUKCQgLAgQWAgMBAh4B
AheAAAoJEHwjDeLeQd+cMwoBAMn4Oo1t4ZCBkr7pXjpIMimCsZjgexh2B2AB8OYh
iyJ2AQCnQjYLd0Ip0nm/TZxikuWwRzbRNROMDNfnRY4HVCpiDZgzBGrwf/MWCSsG
AQQB2kcPAQEHQIYYuUyeHG5bl3utPJ/J6MKi+MXdMCkfE3zC2tjAOx9otBZCaW5k
bGUgcmVsZWFzZSBzaWduaW5niJYEExYKAD4WIQR1xA+hJ/v41Pv55xD6xA7/4C1p
/AUCavB/8wIbAwUJA8JnAAULCQgHAgYVCgkICwIEFgIDAQIeAQIXgAAKCRD6xA7/
4C1p/FeQAP40zWnPJUea6ocfMERFQe2PawMAR5ElKHU9lZv3P+avjwD+LHmI1zg/
JOVE8jA6z3myZ5NH/div1OWKKbiCRt1clgw=
=1H+K
-----END PGP PUBLIC KEY BLOCK-----'

main() {
    local repo="${BINDLE_REPO:-asafelobotomy/bindle}"
    local version="${BINDLE_VERSION:-latest}"
    say() { printf '\033[1;33m::\033[0m %s\n' "$*"; }
    die() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }

    [[ "$version" =~ ^(latest|v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?)$ ]] || die "BINDLE_VERSION must be like v0.2.0 (got: $version)"
    [[ "$repo" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || die "BINDLE_REPO must be owner/repo (got: $repo)"
    local dry_run=0 a
    for a in "$@"; do [[ "$a" == --dry-run ]] && dry_run=1; done
    if [[ "${BINDLE_FORCE:-0}" == 1 && $dry_run == 0 ]]; then
        die "BINDLE_FORCE=1 is only for --dry-run; a real install runs from the live ISO."
    fi

    [[ "$(uname -m)" == x86_64 ]] || die "Bindle supports x86_64 only."
    if [[ ! -d /run/archiso && "${BINDLE_FORCE:-0}" != 1 ]]; then
        die "This installs Arch Linux and wipes disks. Run it from the Arch Linux live ISO.
       On an installed system, install Bindle from the AUR (bindle) instead."
    fi
    [[ "${BINDLE_FORCE:-0}" == 1 || "$(id -u)" -eq 0 ]] || die "Run as root (the live ISO shell already is)."
    local tool
    for tool in curl sha256sum gpg gpgv; do
        command -v "$tool" >/dev/null || die "$tool is missing."
    done

    local curl=(curl -fL --retry 3 --proto '=https' --tlsv1.2)
    local base resolved=0
    if [[ -n "${BINDLE_BASE_URL:-}" ]]; then
        base="$BINDLE_BASE_URL"
        if [[ "$base" != https://* ]]; then
            [[ "${BINDLE_INSECURE:-0}" == 1 ]] || die "BINDLE_BASE_URL isn't https://; use https:// (or BINDLE_INSECURE=1 for local testing)."
            curl=(curl -fL --retry 3)
        fi
    else
        if ! curl -fsS --proto '=https' --tlsv1.2 --max-time 10 -o /dev/null https://archlinux.org; then
            die "No internet connection.
       Wi-Fi:  iwctl station wlan0 connect \"<network>\"   (see: iwctl device list)
       Then run this command again."
        fi
        if [[ "$version" == latest ]]; then
            # Pin one tag so every file comes from the same release.
            local url
            url="$("${curl[@]}" -sS -o /dev/null -w '%{url_effective}' "https://github.com/$repo/releases/latest")"
            version="${url##*/}"
            [[ "$version" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || die "could not find the latest release (got: $url)"
            resolved=1
        fi
        base="https://github.com/$repo/releases/download/$version"
    fi

    local dir
    dir="$(mktemp -d /tmp/bindle.XXXXXX)"
    # Expanded now: `dir` is local to main and gone when the trap runs.
    # shellcheck disable=SC2064
    trap "rm -rf '$dir'" EXIT
    say "Downloading Bindle ($version)…"
    "${curl[@]}" --progress-bar -o "$dir/bindle" "$base/bindle-x86_64"
    "${curl[@]}" -sS -o "$dir/SHA256SUMS" "$base/SHA256SUMS"
    "${curl[@]}" -sS -o "$dir/SHA256SUMS.sig" "$base/SHA256SUMS.sig" \
        || die "This release has no signature (SHA256SUMS.sig); use a signed release."
    verify "$dir" "$version" || die "Verification failed: this download is not the signed Bindle release. Nothing was run."
    check_version "$dir" "$base" "$version" "$resolved"
    chmod 755 "$dir/bindle"
    # The desktop window, when this release has one: opened at first login
    # instead of a terminal. Without it, Bindle opens in a terminal as before.
    if listed "$dir" bindle-gui-x86_64; then
        if "${curl[@]}" -sS -o "$dir/bindle-gui" "$base/bindle-gui-x86_64"; then
            matches "$dir" bindle-gui-x86_64 "$dir/bindle-gui" \
                || die "Verification failed: bindle-gui doesn't match the signed SHA256SUMS. Nothing was run."
            chmod 755 "$dir/bindle-gui"
        else
            say "Couldn't download the desktop window; Bindle will open in a terminal instead."
            rm -f "$dir/bindle-gui"
        fi
    fi

    local cmd=install
    if [[ $# -gt 0 ]]; then
        case "$1" in
            install | iso) cmd=$1; shift ;;
            *) cmd=iso ;;
        esac
    fi
    say "Starting Bindle…"
    trap - EXIT  # the binary runs from $dir
    # When piped (curl … | bash) stdin is this script; the wizard needs the terminal.
    if [[ ! -t 0 ]] && { : </dev/tty; } 2>/dev/null; then
        exec "$dir/bindle" "$cmd" "$@" </dev/tty
    fi
    exec "$dir/bindle" "$cmd" "$@"
}

# SHA256SUMS must carry a valid signature by one of SIGNING_FPRS (or, for a
# tag up to RETIRED_UNTIL, RETIRED_FPR), and list the downloaded binary with a
# matching checksum. check_version then makes sure the signed VERSION is that tag.
verify() {
    local dir="$1" version="$2" trusted="$SIGNING_FPRS"
    if [[ "$version" != latest && "$(printf '%s\n' "$RETIRED_UNTIL" "$version" | sort -V | tail -n1)" == "$RETIRED_UNTIL" ]]; then
        trusted+=" $RETIRED_FPR"
    fi
    mkdir -m 700 "$dir/gnupg"
    printf '%s\n' "$SIGNING_KEY" | GNUPGHOME="$dir/gnupg" gpg --batch --quiet --dearmor >"$dir/release.gpg" || return 1
    local status fpr ok=1
    status="$(GNUPGHOME="$dir/gnupg" gpgv --status-fd 1 --keyring "$dir/release.gpg" "$dir/SHA256SUMS.sig" "$dir/SHA256SUMS" 2>/dev/null)" || return 1
    for fpr in $trusted; do
        grep -q "^\[GNUPG:\] VALIDSIG $fpr " <<<"$status" && ok=0
    done
    [[ $ok == 0 ]] || return 1
    matches "$dir" bindle-x86_64 "$dir/bindle"
}

# The release's signed VERSION must hold exactly the tag asked for ("v0.1.9"
# and a newline). Required for the latest release; a release pinned with
# BINDLE_VERSION from before VERSION existed (up to v0.1.8) gets a warning.
check_version() {
    local dir="$1" base="$2" version="$3" resolved="$4"
    if ! listed "$dir" VERSION; then
        # Releases up to v0.1.8 were published before VERSION existed; any
        # later one must have it, or an old release could pose as a new one.
        local last_unversioned=v0.1.8
        if [[ "$resolved" == 1 && "$(printf '%s\n' "$last_unversioned" "$version" | sort -V | tail -n1)" != "$last_unversioned" ]]; then
            die "Verification failed: the latest release ($version) has no signed VERSION file. Nothing was run."
        fi
        say "warning: $version has no signed VERSION file (releases up to $last_unversioned); its signature can't confirm which release it is."
        return 0
    fi
    "${curl[@]}" -sS -o "$dir/VERSION" "$base/VERSION" || die "couldn't download VERSION from $version."
    matches "$dir" VERSION "$dir/VERSION" || die "Verification failed: VERSION doesn't match the signed SHA256SUMS. Nothing was run."
    if [[ "$version" == latest ]]; then
        return 0  # BINDLE_BASE_URL without BINDLE_VERSION: no tag to compare with
    fi
    [[ "$(cat "$dir/VERSION"; echo x)" == "$version"$'\n'x ]] \
        || die "Verification failed: this release's signed VERSION is $(head -c 40 "$dir/VERSION" | tr -cd 'A-Za-z0-9.-'), not $version (an older release served in its place?). Nothing was run."
}

# The checksum SHA256SUMS lists for a release file name (empty if none).
sum_of() {
    awk -v f="$2" '$2 == f || $2 == "*" f { print $1 }' "$1/SHA256SUMS"
}

listed() {
    [[ -n "$(sum_of "$1" "$2")" ]]
}

# File $3 is release file $2 as listed in (already verified) $1/SHA256SUMS.
matches() {
    local sum
    sum="$(sum_of "$1" "$2")"
    [[ "$sum" =~ ^[0-9a-f]{64}$ ]] || return 1
    [[ "$(sha256sum <"$3" | cut -d' ' -f1)" == "$sum" ]]
}

main "$@"
