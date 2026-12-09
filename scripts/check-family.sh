#!/usr/bin/env bash
# check-family.sh: Bindle (with bindleUP) and bindaru are separate repositories that meet at a few
# fixed points (docs/FAMILY.md in Bindle). This checks those points in both checkouts, so a change
# on one side that the other side relies on shows up in CI instead of on someone's system.
#
#   scripts/check-family.sh OTHER_DIR     OTHER_DIR: a checkout of the other repository
#
# The same file lives in both repositories. Exit 0 when everything matches, 1 on a mismatch,
# 2 on bad usage.
set -u
here=$(cd "$(dirname "$0")/.." && pwd)
other=${1:-}
[ -n "$other" ] && [ -d "$other" ] || { echo "usage: check-family.sh OTHER_DIR" >&2; exit 2; }
other=$(cd "$other" && pwd)
if [ -d "$here/crates/bindle-run" ]; then bindle=$here; bindaru=$other; else bindle=$other; bindaru=$here; fi
[ -d "$bindle/crates/bindle-run" ] && [ -d "$bindaru/crates/bindaru-core" ] ||
    { echo "check-family: need one Bindle and one bindaru checkout" >&2; exit 2; }

bad=0
fail() { echo "check-family: $*" >&2; bad=1; }

# "kit version" lines of a uq/native.toml.
kits() {
    awk '/^\[[a-z0-9-]+\]/ { kit = $0; gsub(/[][]/, "", kit) }
         /^version[[:space:]]*=/ { v = $0; sub(/^[^"]*"/, "", v); sub(/".*/, "", v); print kit, v }' "$1"
}

# 1. uQ's kits: a kit both vendor is the same release in both.
while read -r kit version; do
    theirs=$(kits "$bindaru/uq/native.toml" | awk -v k="$kit" '$1 == k { print $2 }')
    [ -z "$theirs" ] || [ "$theirs" = "$version" ] ||
        fail "$kit is $version in Bindle and $theirs in bindaru: update the older one (check-uq-native.sh --sync)"
done < <(kits "$bindle/uq/native.toml")

# 2. The lock bindaru's helper takes is the one Bindle's helper holds.
theirs=$(sed -n 's/^const FAMILY_LOCK: &str = "\(.*\)";/\1/p' "$bindaru/crates/bindaru-cli/src/helper.rs")
ours=$(sed -n 's/^const LOCK: &str = "\(.*\)";/\1/p' "$bindle/crates/bindle-run/src/helper.rs")
[ -n "$ours" ] && [ "$ours" = "$theirs" ] || fail "the helpers' lock differs: Bindle '$ours', bindaru '$theirs'"

# 3. Each asks for the password once per run and keeps nothing: auth_admin, never _keep.
for policy in "$bindle"/packaging/polkit/*.policy "$bindaru"/packaging/polkit/*.policy; do
    grep -q '<allow_active>auth_admin</allow_active>' "$policy" || fail "$policy: allow_active must be auth_admin"
    ! grep -q 'auth_[a-z_]*_keep' "$policy" || fail "$policy: no *_keep (a kept approval could be reused by the other tool)"
done

# 4. What each opens of the other exists there under that name.
grep -q 'bindleup\.desktop' "$bindle/packaging/aur/bindle/PKGBUILD" ||
    fail "Bindle's package no longer installs bindleup.desktop, which bindaru opens"
grep -rq 'bindleup\.desktop' "$bindaru/uq/pages" || fail "bindaru's uQ page no longer opens bindleup.desktop"
id=io.github.asafelobotomy.bindaru.desktop
[ -f "$bindaru/packaging/desktop/$id" ] || fail "bindaru no longer ships $id, which Settings › Bindle opens"
grep -rq "$id" "$bindle/uq/pages" || fail "Bindle's uQ page no longer opens $id"

# 5. Both download AUR recipes from the same places, in the same order.
for repo in "$bindle/crates/bindle-run/src/user.rs" "$bindaru/crates/bindaru-core/src/aur.rs"; do
    grep -q 'https://github.com/archlinux/aur.git' "$repo" || fail "$repo: the AUR's GitHub copy is no longer the fallback"
done

# 6. bindleUP's AUR update review uses bindaru's risky-line rules: the same rules, in the same
#    order (compared without whitespace, which each repository's rustfmt sets).
rules() { sed -n '/^fn has_all/,/^];/p' "$1" | tr -d ' \n\t' | sed 's/,)/)/g; s/,}/}/g; s/,]/]/g'; }
# A Bindle older than 0.1.91 has no review: nothing to compare.
if [ -f "$bindle/crates/bindle-upgrade/src/recipe_scan.rs" ]; then
    ours=$(rules "$bindle/crates/bindle-upgrade/src/recipe_scan.rs")
    theirs=$(rules "$bindaru/crates/bindaru-core/src/review.rs")
    [ -n "$ours" ] && [ "$ours" = "$theirs" ] ||
        fail "the AUR review rules differ: bindle-upgrade/src/recipe_scan.rs and bindaru-core/src/review.rs must match"
fi

[ $bad -eq 0 ] && echo "check-family: Bindle and bindaru agree"
exit $bad
