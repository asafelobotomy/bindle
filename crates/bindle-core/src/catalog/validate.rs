//! Load-time checks: a broken catalog fails `cargo test`, never a user's apply.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, bail};

use super::{Catalog, Module};
use crate::{builtins, desktops, detect};

const TOOLKITS: &[&str] = &["qt", "gtk", "other"];
const DISPLAYS: &[&str] = &["wayland", "xorg"];

pub(super) fn validate(cat: &Catalog) -> Result<()> {
    unique("category", cat.categories.iter().map(|c| c.id.as_str()))?;
    unique("profile", cat.profiles.iter().map(|p| p.id.as_str()))?;
    unique("module", cat.modules.iter().map(|m| m.id.as_str()))?;
    // Module recipes: valid, and named apart from each other and from bindo's own.
    let shipped = bindo::Book::shipped().map_err(anyhow::Error::msg)?;
    let recipes: Vec<&str> = cat.modules.iter().flat_map(|m| m.recipes.iter().map(|r| r.name.as_str())).collect();
    unique("recipe", recipes.iter().copied())?;
    for (m, r) in cat.modules.iter().flat_map(|m| m.recipes.iter().map(move |r| (m, r))) {
        r.validate().map_err(|e| anyhow::anyhow!("module `{}` recipe `{}`: {e}", m.id, r.name))?;
        if shipped.get(&r.name).is_some() {
            bail!("module `{}` recipe `{}` has the name of a shipped bindo recipe", m.id, r.name);
        }
    }
    let ids: BTreeSet<&str> = cat.modules.iter().map(|m| m.id.as_str()).collect();
    let profile_ids: BTreeSet<_> = cat.profiles.iter().map(|p| p.id.as_str()).collect();
    let desktops = desktops::all()?;
    desktops::check(&desktops)?;
    for d in &desktops {
        if !TOOLKITS.contains(&d.toolkit.as_str()) || !DISPLAYS.contains(&d.display.as_str()) {
            bail!("desktop `{}` has toolkit `{}` / display `{}`", d.id, d.toolkit, d.display);
        }
    }
    let desktop_ids: BTreeSet<String> = desktops.into_iter().map(|d| d.id).collect();
    let mut writers: BTreeMap<&str, &str> = BTreeMap::new();
    for m in &cat.modules {
        if m.id.is_empty() {
            bail!("a module has an empty id");
        }
        for dep in m.requires.iter().chain(&m.conflicts) {
            if !ids.contains(dep.as_str()) {
                bail!("module `{}` references unknown module `{dep}`", m.id);
            }
        }
        if m.conflicts.contains(&m.id) {
            bail!("module `{}` conflicts with itself", m.id);
        }
        if let Some(p) = m.profiles.iter().find(|p| !profile_ids.contains(p.as_str())) {
            bail!("module `{}` references unknown profile `{p}`", m.id);
        }
        if let Some(b) = &m.builtin
            && !builtins::KNOWN.contains(&b.as_str())
        {
            bail!("module `{}` uses unknown builtin `{b}`", m.id);
        }
        check_names(m)?;
        check_releases(m)?;
        check_files(m, &mut writers)?;
        if let Some(p) = m.package_conflicts.iter().find(|p| p.is_empty() || m.packages.contains(p)) {
            bail!("module `{}` lists `{p}` in package_conflicts", m.id);
        }
        if !m.aur.is_empty() && !m.requires.iter().any(|r| r == "aur-helper") {
            bail!("module `{}` installs from the AUR but doesn't require `aur-helper`", m.id);
        }
        if let Some((k, v)) = m
            .pacman
            .iter()
            .find(|(k, v)| !k.chars().all(|c| c.is_ascii_alphanumeric()) || v.contains(['\n', '\r', '[', ']']))
        {
            bail!("module `{}` sets pacman option `{k}` = `{v}`", m.id);
        }
        if m.root_commands.iter().chain(&m.user_commands).any(|c| c.argv.is_empty()) {
            bail!("module `{}` has an empty command", m.id);
        }
        if m.root_commands.iter().any(|c| !c.manual.is_empty()) {
            bail!("module `{}`: `manual` exit codes are for user commands", m.id);
        }
        let manual = m.user_commands.iter().flat_map(|c| &c.manual);
        if let Some((code, _)) = manual.clone().find(|(k, v)| v.is_empty() || !matches!(k.parse::<u8>(), Ok(1..))) {
            bail!("module `{}` has a bad `manual` exit code `{code}` (1-255, with a message)", m.id);
        }
        check_stand_ins(m)?;
        if m.replace_after_install && (!m.installs_late() || m.package_conflicts.is_empty()) {
            bail!(
                "module `{}` sets replace_after_install without package_conflicts and an AUR or release install",
                m.id
            );
        }
        for c in &m.conflicts {
            let other = cat.module(c).expect("checked above");
            if !other.conflicts.contains(&m.id) {
                bail!("module `{}` conflicts with `{c}`, but not the other way round", m.id);
            }
            if m.default && other.default {
                bail!("default modules `{}` and `{c}` conflict", m.id);
            }
        }
        let commands = m.root_commands.iter().chain(&m.user_commands);
        for tag in m.when.iter().chain(commands.clone().flat_map(|c| &c.when)) {
            let bare = tag.strip_prefix('!').unwrap_or(tag);
            let desktop_ok = bare.strip_prefix("desktop:").is_none_or(|id| desktop_ids.contains(id));
            if !detect::known_tag(bare) || !desktop_ok {
                bail!("module `{}` uses unknown `when` tag `{tag}`", m.id);
            }
        }
        let root_paths = m.root_commands.iter().flat_map(|c| &c.unless).map(|u| (u, false));
        let user_paths = m.user_commands.iter().flat_map(|c| &c.unless).map(|u| (u, true));
        for (u, user) in root_paths.chain(user_paths) {
            if !(u.path.starts_with('/') || user && u.path.starts_with("~/")) {
                bail!("module `{}` checks non-absolute path `{}`", m.id, u.path);
            }
        }
    }
    Ok(())
}

/// `satisfied_by` and `aur_fallback` name the module's own packages, and a
/// fallback is a stand-in for its package, so the plan made after a fallback
/// install has nothing left to do.
fn check_stand_ins(m: &Module) -> Result<()> {
    let bad = |n: &String| n.is_empty() || n.starts_with('-') || n.contains(char::is_whitespace);
    for (package, others) in &m.satisfied_by {
        if !m.packages.contains(package) && !m.aur.contains(package) {
            bail!("module `{}`: satisfied_by names `{package}`, which it doesn't install", m.id);
        }
        if let Some(o) = others.iter().find(|o| bad(o) || *o == package || m.package_conflicts.contains(o)) {
            bail!("module `{}`: `{o}` can't stand in for `{package}`", m.id);
        }
    }
    for (package, fallback) in &m.aur_fallback {
        if !m.aur.contains(package) {
            bail!("module `{}`: aur_fallback names `{package}`, which it doesn't install from the AUR", m.id);
        }
        if !m.satisfied_by.get(package).is_some_and(|o| o.contains(fallback)) {
            bail!("module `{}`: aur_fallback `{fallback}` must be in satisfied_by for `{package}`", m.id);
        }
    }
    Ok(())
}

fn unique<'a>(what: &str, ids: impl Iterator<Item = &'a str>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for id in ids {
        if !seen.insert(id) {
            bail!("duplicate {what} id `{id}`");
        }
    }
    Ok(())
}

/// Package, unit and group names: non-empty, never an option (`-…`), and a
/// package is installed from the repos or the AUR, not both.
fn check_names(m: &Module) -> Result<()> {
    let names = m.packages.iter().chain(&m.aur).chain(&m.package_conflicts).chain(&m.enable).chain(&m.groups);
    if let Some(n) = names.into_iter().find(|n| n.is_empty() || n.starts_with('-') || n.contains(char::is_whitespace)) {
        bail!("module `{}` has an invalid name `{n}`", m.id);
    }
    if let Some((from, to)) = m.prebuilt.iter().find(|(from, to)| from == to || !m.aur.contains(to)) {
        bail!("module `{}`: prebuilt `{from}` = `{to}` must name one of its other AUR packages", m.id);
    }
    if let Some(p) = m.packages.iter().find(|p| m.aur.contains(p)) {
        bail!("module `{}` lists `{p}` in both packages and aur", m.id);
    }
    Ok(())
}

/// The GitHub owner of uQ and its apps: those come from the AUR only, never a release pin.
const OWN_APPS: &str = "asafelobotomy";

/// Pinned, checksummed, and a kind Bindle knows how to install.
fn check_releases(m: &Module) -> Result<()> {
    let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    for r in &m.releases {
        let repo_ok = r.repo.split_once('/').is_some_and(|(o, n)| word(o) && word(n) && !n.contains('/'));
        let ok = repo_ok
            && word(&r.tag)
            && word(&r.asset)
            && !r.asset.starts_with('.')
            && r.sha256.len() == 64
            && r.sha256.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
            && word(&r.name)
            && !r.name.starts_with('-')
            && r.kind().is_some();
        if r.repo.split_once('/').is_some_and(|(o, _)| o.eq_ignore_ascii_case(OWN_APPS)) {
            bail!("module `{}` pins a release of {}: uQ's own apps install from the AUR only", m.id, r.repo);
        }
        if !ok {
            bail!("module `{}` has an invalid release asset `{}` from `{}`", m.id, r.asset, r.repo);
        }
    }
    Ok(())
}

/// Absolute, no `..`, no setuid/setgid/sticky, one writer per path.
fn check_files<'a>(m: &'a Module, writers: &mut BTreeMap<&'a str, &'a str>) -> Result<()> {
    for f in &m.files {
        if !f.path.starts_with('/') || f.path.split('/').any(|c| c == "..") {
            bail!("module `{}` writes bad path `{}`", m.id, f.path);
        }
        if f.mode > 0o777 {
            bail!("module `{}` writes {} with mode {:o}", m.id, f.path, f.mode);
        }
        // usbguard-daemon refuses to start while any rules file is readable by others.
        if f.path.starts_with("/etc/usbguard/") && f.mode & 0o077 != 0 {
            bail!("module `{}` writes {} with mode {:o}: usbguard needs 0600", m.id, f.path, f.mode);
        }
        if let Some(other) = writers.insert(&f.path, &m.id) {
            bail!("modules `{other}` and `{}` both write {}", m.id, f.path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::Catalog;

    const PROFILES: &str = "[[profile]]\nid = \"p\"\nname = \"P\"\ndescription = \"\"\n";

    fn err(modules: &str) -> String {
        let file = format!("[category]\nid = \"x\"\nname = \"X\"\ndescription = \"\"\n{modules}");
        Catalog::from_sources("t", &[("x", &file)], PROFILES).map(drop).unwrap_err().to_string()
    }

    /// `[[module.release]]` with repo, asset and sha256 filled in by `format!`.
    macro_rules! release_toml {
        () => {
            "[[module.release]]\nrepo = \"{}\"\ntag = \"v1\"\nasset = \"{}\"\nsha256 = \"{}\"\nname = \"x\""
        };
    }

    fn module(id: &str, extra: &str) -> String {
        format!("[[module]]\nid = \"{id}\"\nname = \"N\"\ndescription = \"\"\n{extra}\n")
    }

    #[test]
    fn rejects_unknown_requires() {
        let file = r#"
            [category]
            id = "x"
            name = "X"
            description = ""
            [[module]]
            id = "a"
            name = "A"
            description = ""
            requires = ["missing"]
        "#;
        let profiles = "[[profile]]\nid = \"p\"\nname = \"P\"\ndescription = \"\"\n";
        let err = Catalog::from_sources("t", &[("x", file)], profiles).unwrap_err();
        assert!(err.to_string().contains("unknown module `missing`"));
    }

    #[test]
    fn every_shipped_module_sits_in_a_group() {
        let c = Catalog::arch().unwrap();
        let ungrouped: Vec<&str> = c.modules.iter().filter(|m| m.group.is_empty()).map(|m| m.id.as_str()).collect();
        assert!(ungrouped.is_empty(), "modules without a `group`: {ungrouped:?}");
    }

    #[test]
    fn rejects_each_kind_of_broken_module() {
        let file =
            |path: &str, mode: &str| format!("[[module.files]]\npath = \"{path}\"\ncontent = \"\"\nmode = {mode}\n");
        let cases = [
            (module("a", "conflicts = [\"a\"]"), "conflicts with itself"),
            (module("a", "") + &module("a", ""), "duplicate module id"),
            (module("", ""), "empty id"),
            (module("a", "packages = [\"--root=/\"]"), "invalid name"),
            (module("a", "packages = [\"p\"]\nsatisfied_by = { q = [\"r\"] }"), "which it doesn't install"),
            (module("a", "packages = [\"p\"]\nsatisfied_by = { p = [\"p\"] }"), "can't stand in"),
            (module("a", "packages = [\"p\"]\naur_fallback = { p = \"r\" }"), "doesn't install from the AUR"),
            (module("a", "packages = [\"\"]"), "invalid name"),
            (module("a", "enable = [\"x y\"]"), "invalid name"),
            (module("a", "pacman = { Color = \"x\\n[evil]\" }"), "pacman option"),
            (module("a", &file("/etc/../root/x", "0o644")), "bad path"),
            (module("a", &file("/usr/bin/x", "0o4755")), "mode"),
            (module("a", &file("/etc/usbguard/rules.d/x.conf", "0o644")), "usbguard needs 0600"),
            (module("a", &file("/etc/x", "0o644")) + &module("b", &file("/etc/x", "0o644")), "both write"),
            (module("a", "aur = [\"x-bin\"]"), "aur-helper"),
            (module("a", "user_commands = [{ argv = [\"x\"], manual = { 0 = \"y\" } }]"), "manual"),
            (module("a", "user_commands = [{ argv = [\"x\"], manual = { 3 = \"\" } }]"), "manual"),
            (module("a", "root_commands = [{ argv = [\"x\"], manual = { 3 = \"y\" } }]"), "manual"),
            (
                module(
                    "a",
                    &format!(
                        release_toml!(),
                        "o/r", "x.exe", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                    ),
                ),
                "release asset",
            ),
            (
                module(
                    "a",
                    &format!(
                        release_toml!(),
                        "o/r/../x", "x.AppImage", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                    ),
                ),
                "release asset",
            ),
            (module("a", &format!(release_toml!(), "o/r", "x.AppImage", "abc")), "release asset"),
            (
                module(
                    "a",
                    &format!(
                        release_toml!(),
                        "asafelobotomy/r",
                        "x.AppImage",
                        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                    ),
                ),
                "from the AUR only",
            ),
            (
                module("a", "packages = [\"x\"]\naur = [\"x\"]\nrequires = [\"h\"]") + &module("h", ""),
                "both packages and aur",
            ),
            (
                module("a", "default = true\nconflicts = [\"b\"]")
                    + &module("b", "default = true\nconflicts = [\"a\"]"),
                "default modules",
            ),
        ];
        for (toml, want) in cases {
            let e = err(&toml);
            assert!(e.contains(want), "expected `{want}`, got `{e}` for:\n{toml}");
        }
    }

    #[test]
    fn rejects_duplicate_profiles_and_categories() {
        let profiles = format!("{PROFILES}{PROFILES}");
        let file = "[category]\nid = \"x\"\nname = \"X\"\ndescription = \"\"\n";
        let e = Catalog::from_sources("t", &[("x", file)], &profiles).map(drop).unwrap_err();
        assert!(e.to_string().contains("duplicate profile id"));
        let e = Catalog::from_sources("t", &[("x", file), ("y", file)], PROFILES).map(drop).unwrap_err();
        assert!(e.to_string().contains("duplicate category id"));
    }
}
