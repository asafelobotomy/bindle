//! Collecting what the ordered modules ask for, before it becomes steps.

use std::collections::{BTreeMap, BTreeSet};

use super::{Plan, Selection, content};
use crate::builtins::{self, Ctx};
use crate::catalog::{Catalog, Command, FileSpec, ReleaseAsset};
use crate::detect::Facts;
use crate::fstab::Entry;

use super::checks::already_done;

/// Everything the modules want, in module order. Packages carry the module
/// that asked for them.
#[derive(Debug, Default)]
pub(super) struct Parts {
    pub options: BTreeMap<String, String>,
    pub repos: Vec<String>,
    pub packages: Vec<(String, String)>,
    pub files: Vec<(String, FileSpec)>,
    pub removed_files: Vec<String>,
    pub units: Vec<String>,
    pub groups: Vec<String>,
    pub root_cmds: Vec<(String, Vec<String>)>,
    pub user_cmds: Vec<(String, Command)>,
    /// Root steps of modules that install from the AUR or a release: they
    /// run after that install, so they can use what it installed.
    pub late_root_cmds: Vec<(String, Vec<String>)>,
    pub late_units: Vec<String>,
    pub late_removed: Vec<String>,
    /// (module, installed package) an AUR module replaces with a package that
    /// clashes with it: removed only once that module's packages have built.
    pub swapped: Vec<(String, String)>,
    pub aur: Vec<(String, String)>,
    pub releases: Vec<ReleaseAsset>,
    pub mounts: Vec<Entry>,
    pub bootstrap: bool,
    pub initramfs: bool,
}

/// Collect `ordered`'s parts; also fills `plan`'s replaced, notes and contents.
pub(super) fn collect(
    catalog: &Catalog,
    facts: &Facts,
    selection: &Selection,
    ordered: &[String],
    ctx: &Ctx,
    current_file: &dyn Fn(&str) -> Option<String>,
    plan: &mut Plan,
) -> Parts {
    let mut p = Parts::default();
    for id in ordered {
        let m = catalog.module(id).expect("validated");
        let late = m.waits_for_aur(catalog);
        if selection.replace_conflicts {
            let installed: Vec<String> =
                m.package_conflicts.iter().filter(|p| facts.installed.contains(*p)).cloned().collect();
            if late && m.replace_after_install {
                p.late_removed.extend(installed.iter().cloned());
            } else if m.aur.iter().any(|a| !facts.has_package(a) && m.stand_in(a, facts).is_none()) {
                p.swapped.extend(installed.iter().map(|x| (id.clone(), x.clone())));
            }
            plan.replaced.extend(installed.into_iter().map(|p| (id.clone(), p)));
        }
        p.options.extend(m.pacman.clone());
        p.repos.extend(m.repos.iter().filter(|r| !(r.as_str() == "multilib" && facts.multilib_enabled)).cloned());
        // A package another build of the same program stands in for stays out.
        let wanted = |x: &&String| m.stand_in(x, facts).is_none();
        p.packages.extend(m.packages.iter().filter(wanted).map(|x| (id.clone(), x.clone())));
        p.files.extend(m.files.iter().map(|f| (id.clone(), f.clone())));
        if late { &mut p.late_units } else { &mut p.units }.extend(m.enable.iter().cloned());
        p.groups.extend(m.groups.iter().cloned());
        let pending = |c: &&Command| facts.matches(&c.when).is_ok() && !already_done(c, facts, current_file);
        // A late module's root commands wait for its AUR packages, unless they
        // clear the way for them (`before_aur`).
        for c in m.root_commands.iter().filter(pending) {
            let early = !late || c.before_aur;
            if early { &mut p.root_cmds } else { &mut p.late_root_cmds }.push((id.clone(), c.argv.clone()));
        }
        p.user_cmds.extend(m.user_commands.iter().filter(pending).map(|c| (id.clone(), c.clone())));
        p.aur.extend(m.aur.iter().filter(wanted).map(|x| (id.clone(), x.clone())));
        plan.aur_fallback.extend(m.aur_fallback.iter().map(|(k, v)| (k.clone(), v.clone())));
        p.releases.extend(m.releases.iter().map(|r| ReleaseAsset { title: m.name.clone(), ..r.clone() }));
        plan.notes.extend(m.notes.iter().map(|n| (id.clone(), n.clone())));
        let expansion = m.builtin.as_ref().map(|b| builtins::expand(b, ctx));
        plan.contents.insert(id.clone(), content::of(m, expansion.as_ref(), ctx.facts));
        if let Some(e) = expansion {
            p.packages.extend(e.packages.into_iter().map(|x| (id.clone(), x)));
            p.aur.extend(e.aur.into_iter().map(|x| (id.clone(), x)));
            p.files.extend(e.files.into_iter().map(|f| (id.clone(), f)));
            p.removed_files.extend(e.remove_files);
            // Units a late module's AUR packages bring come after them.
            if late { &mut p.late_units } else { &mut p.units }.extend(e.enable);
            p.mounts.extend(e.mounts);
            p.bootstrap |= e.aur_bootstrap;
            p.initramfs |= e.rebuild_initramfs;
            plan.notes.extend(e.notes.into_iter().map(|n| (id.clone(), n)));
        }
    }
    p
}

/// A chosen module's `package_conflicts` are not installed by any other
/// module of the plan: noti-fi replaces mako, which the desktop essentials
/// would otherwise bring. Each package that would have been installed gets
/// a note on the module that keeps it out.
pub(super) fn drop_package_conflicts(
    catalog: &Catalog,
    facts: &Facts,
    ordered: &[String],
    parts: &mut Parts,
    plan: &mut Plan,
) {
    let mut barred: BTreeMap<&str, &str> = BTreeMap::new();
    for id in ordered {
        for p in &catalog.module(id).expect("validated").package_conflicts {
            barred.entry(p.as_str()).or_insert(id.as_str());
        }
    }
    if barred.is_empty() {
        return;
    }
    let mut noted = BTreeSet::new();
    for list in [&mut parts.packages, &mut parts.aur] {
        list.retain(|(from, pkg)| {
            let Some(by) = barred.get(pkg.as_str()) else { return true };
            if !facts.has_package(pkg) && noted.insert(pkg.clone()) {
                plan.notes.push((by.to_string(), format!("not installing `{pkg}` for `{from}`: `{by}` replaces it")));
            }
            false
        });
    }
}
