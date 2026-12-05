//! Bindle's own setup, looked at again: "What's new" (modules this Bindle
//! would add, change or retire compared with what earlier versions set up,
//! from `bindle_run::whatsnew`), files Bindle wrote that changed since by
//! hand, and drives in Bindle's fstab block that aren't there. bindleUP
//! applies the What's new items ticked by default ([`apply`]); the optional
//! ones wait for `bindle whats-new`.

use std::collections::BTreeSet;
use std::path::Path;

use bindle_core::whatsnew::Kind;
use bindle_core::{Catalog, Facts, Step, fstab};
use serde::Serialize;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Setup {
    /// A saved selection exists: there is something to compare.
    pub known: bool,
    /// What's new: (kind, name) of each item.
    pub whats_new: Vec<(Kind, String)>,
    /// The names of the items ticked by default: a run applies these.
    #[serde(default)]
    pub ticked: Vec<String>,
    /// What changed since Bindle set it up, one line each.
    pub drift: Vec<String>,
}

/// Files the plan would write again for modules whose catalog content is
/// unchanged (What's new covers the others): changed on disk since.
pub fn changed_files(steps: &[Step], unchanged: &BTreeSet<String>) -> Vec<String> {
    steps
        .iter()
        .filter_map(|s| match s {
            Step::WriteFile { module, file } if unchanged.contains(module) => {
                Some(format!("{} changed since Bindle wrote it", file.path))
            }
            _ => None,
        })
        .collect()
}

/// Drives in Bindle's fstab block (mounted at startup) whose UUID is gone.
pub fn missing_drives(fstab_text: &str, uuid_present: &dyn Fn(&str) -> bool) -> Vec<String> {
    fstab::lines(fstab_text)
        .into_iter()
        .filter(|l| l.managed && !l.text.contains("noauto"))
        .filter_map(|l| {
            let uuid = l.spec.strip_prefix("UUID=")?;
            (!uuid_present(uuid)).then(|| format!("the drive for {} (UUID {uuid}) isn't connected", l.dir))
        })
        .collect()
}

/// Look: What's new, and drift.
pub fn look() -> Setup {
    let mut drift = missing_drives(&std::fs::read_to_string(fstab::PATH).unwrap_or_default(), &|u| {
        Path::new("/dev/disk/by-uuid").join(u).exists()
    });
    let Ok(catalog) = Catalog::arch() else { return Setup { drift, ..Default::default() } };
    let facts = Facts::detect();
    let root = Path::new("/");
    let Ok(Some((wn, full))) = bindle_run::whatsnew::look(&catalog, &facts, root, false) else {
        return Setup { drift, ..Default::default() };
    };
    let record = bindle_run::whatsnew::record(root);
    let unchanged: BTreeSet<String> =
        record.modules.iter().filter(|(id, c)| full.contents.get(*id) == Some(c)).map(|(id, _)| id.clone()).collect();
    let current = |p: &str| std::fs::read_to_string(p).ok();
    let sel = bindle_run::whatsnew::saved().map(|(s, _)| s).unwrap_or_default();
    let sel = bindle_core::Selection { replace_conflicts: true, ..sel };
    if let Ok(p) = bindle_core::plan::resolve(&catalog, &facts, &sel, &current) {
        drift.extend(changed_files(&p.steps, &unchanged));
    }
    Setup {
        known: true,
        whats_new: wn.items.iter().map(|i| (i.kind, i.name.clone())).collect(),
        ticked: wn.items.iter().filter(|i| i.ticked).map(|i| i.name.clone()).collect(),
        drift,
    }
}

/// What applying What's new did.
pub struct Applied {
    /// Items applied.
    pub items: usize,
    /// What the user still has to do (from the steps), one line each.
    pub manual: Vec<String>,
    /// Items left for the next run: their AUR package didn't build.
    pub waiting: Vec<String>,
}

/// Apply the What's new items ticked by default, as `bindle whats-new --yes`
/// does, through the run's own root helper (`helper`, logging to `log`): no
/// second password and no question. The saved selection and the "seen this
/// version" mark follow, so What's new doesn't open by itself for it again.
pub fn apply(
    helper: &mut bindle_run::client::HelperClient,
    launch: &bindle_run::client::Launch,
    log: &str,
    line: &mut dyn FnMut(&str),
) -> anyhow::Result<Applied> {
    use bindle_run::{selection, whatsnew, whatsnew_state};
    let catalog = Catalog::arch()?;
    let facts = Facts::detect();
    let root = Path::new("/");
    let Some((wn, full)) = whatsnew::look(&catalog, &facts, root, false)? else {
        return Ok(Applied { items: 0, manual: vec![], waiting: vec![] });
    };
    let mut picks = whatsnew::default_picks(&wn);
    let opts = bindle_run::apply::Options { yes: true, launch: launch.clone(), ..Default::default() };
    let mut waiting: Vec<String> = vec![];
    let report = loop {
        if picks.items.is_empty() {
            return Ok(Applied { items: 0, manual: vec![], waiting });
        }
        let plan = whatsnew::plan_choice(&catalog, &facts, root, &wn, &full, &picks)?;
        bindle_run::present::plan_lines(&plan).iter().for_each(|l| line(l));
        let mut progress = Lines { line: &mut *line, total: 0 };
        let report = bindle_run::apply::run_in(&plan, &facts, &opts, &mut progress, helper, log)?;
        let Some((i, e)) = &report.failed else { break report };
        // An AUR package that didn't build left what it replaces in place:
        // the rest goes on without its items, once (steps are idempotent).
        let out = (waiting.is_empty()).then(|| left_out(&catalog, &picks, &plan, e)).flatten();
        let Some(out) = out else {
            let undo = if report.snapshot.is_some() { "; `bindle undo` reverts what it changed" } else { "" };
            anyhow::bail!("What's new stopped at step {}/{}: {e:#}{undo}", i + 1, report.total);
        };
        line(&format!("✗ {e:#}; carrying on without {}", out.join(", ")));
        picks.items.retain(|id| !out.contains(id));
        waiting = out;
    };
    if let (Some((sel, _)), Some(path)) = (whatsnew::saved(), selection::default_path()) {
        selection::save(&whatsnew::selection_after(&sel, &wn, &picks), &path)?;
    }
    whatsnew_state::skip_this_version()?;
    let mut manual: Vec<String> = report.manual.iter().map(|(m, todo)| format!("{m}: {todo}")).collect();
    if report.relogin {
        manual.push("log out and back in for the new group memberships".into());
    }
    Ok(Applied { items: picks.items.len(), manual, waiting })
}

/// The picked items to leave out after `e`: the modules whose AUR packages
/// didn't build (nothing they replace was removed), and the ones that need
/// them. None when the failure was anything else.
fn left_out(
    catalog: &Catalog,
    picks: &bindle_run::whatsnew::Picks,
    plan: &bindle_core::Plan,
    e: &anyhow::Error,
) -> Option<Vec<String>> {
    let failed = &e.downcast_ref::<bindle_run::AurLeftOut>()?.packages;
    let sel = bindle_core::Selection { include: picks.items.iter().cloned().collect(), ..Default::default() };
    let (_, out) = bindle_core::plan::without_packages(catalog, &sel, &plan.modules, failed)?;
    Some(out)
}

/// An apply's progress as the run's lines.
struct Lines<'a> {
    line: &'a mut dyn FnMut(&str),
    total: usize,
}

impl bindle_run::apply::Progress for Lines<'_> {
    fn snapshot(&mut self, id: &str) {
        (self.line)(&format!("snapshot {id} saved: `bindle undo` reverts What's new"));
    }
    fn step(&mut self, index: usize, total: usize, step: &Step) {
        self.total = total;
        (self.line)(&format!("[{}/{total}] {}", index + 1, bindle_run::present::describe(step)));
    }
    fn output(&mut self, line: &str) {
        (self.line)(line);
    }
    fn note(&mut self, line: &str) {
        (self.line)(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bindle_core::catalog::FileSpec;

    fn set(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn rewritten_files_of_applied_modules_are_drift() {
        let file = |path: &str| FileSpec { path: path.into(), content: String::new(), mode: 0o644 };
        let steps = [
            Step::WriteFile { module: "zram".into(), file: file("/etc/systemd/zram-generator.conf") },
            Step::WriteFile { module: "new-thing".into(), file: file("/etc/new.conf") },
            Step::RebuildInitramfs,
        ];
        assert_eq!(
            changed_files(&steps, &set(&["zram"])),
            ["/etc/systemd/zram-generator.conf changed since Bindle wrote it"]
        );
    }

    #[test]
    fn drives_that_are_gone() {
        let text = format!(
            "UUID=root / btrfs defaults 0 0\n{}\nUUID=aaaa /mnt/data ext4 nofail 0 2\nUUID=bbbb /mnt/usb exfat noauto,nofail 0 0\n{}\n",
            fstab::BEGIN,
            fstab::END
        );
        assert_eq!(missing_drives(&text, &|u| u == "root"), ["the drive for /mnt/data (UUID aaaa) isn't connected"]);
        assert!(missing_drives(&text, &|_| true).is_empty());
    }

    #[test]
    fn a_prebuilt_that_didnt_build_leaves_out_only_its_item() {
        let catalog = Catalog::arch().unwrap();
        let picks =
            bindle_run::whatsnew::Picks { items: set(&["kyko", "uqtasks", "build-tools"]), ..Default::default() };
        let plan = bindle_core::Plan {
            modules: ["build-tools", "aur-helper", "kyko", "uqtasks"].map(String::from).to_vec(),
            ..Default::default()
        };
        let built = anyhow::Error::from(bindle_run::AurLeftOut {
            packages: vec!["kyko-bin".into()],
            kept: vec!["kyko".into()],
        });
        assert_eq!(left_out(&catalog, &picks, &plan, &built), Some(vec!["kyko".to_string()]));
        let other = anyhow::anyhow!("pacman failed");
        assert_eq!(left_out(&catalog, &picks, &plan, &other), None, "anything else still stops What's new");
    }
}
