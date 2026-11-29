//! The last checks of a run: services that failed since it started, Bindle's
//! own setup, and whether to restart, and whether that is safe yet.

use super::{Action, StagePlan, Todo, plural};
use crate::probe::After;
use crate::setup::Setup;
use crate::stage::Stage;
use bindle_core::uki;

use crate::system::{Kernel, dkms_missing, images_missing};
use bindle_core::whatsnew::Kind;

/// Units failed now that weren't before the run (`--check`: those failed now).
pub(super) fn services(before: &After, now: &After, pending: bool) -> StagePlan {
    let s = Stage::Services;
    let new: Vec<&String> = now.failed.iter().filter(|u| pending || !before.failed.contains(u)).collect();
    let old: Vec<&String> = now.failed.iter().filter(|u| !new.contains(u)).collect();
    if new.is_empty() {
        let summary = if old.is_empty() {
            "none failed".to_string()
        } else {
            format!("{} failed before the update too", plural(old.len(), "service", "services"))
        };
        return StagePlan::new(s, Todo::Nothing, summary);
    }
    let what = if pending { "failed now" } else { "failed since the update" };
    let mut details: Vec<String> = new.iter().map(|u| format!("{u}: systemctl status {u}")).collect();
    details.extend(old.iter().map(|u| format!("{u} (failed before the update too)")));
    StagePlan::new(s, Todo::Report, format!("{} {what}", plural(new.len(), "service", "services"))).details(details)
}

/// What's new (this Bindle compared with what earlier versions set up),
/// and what changed since Bindle set it up. The items ticked by default are
/// applied by the run itself, with no question; the optional ones and the
/// drift are reported.
pub(super) fn setup(st: &Setup, pending: bool) -> StagePlan {
    let s = Stage::Setup;
    let optional = st.whats_new.len().saturating_sub(st.ticked.len());
    let mut parts = vec![];
    if !st.ticked.is_empty() {
        let n = plural(st.ticked.len(), "item", "items");
        let verb = if pending { "applies" } else { "applying" };
        parts.push(format!("{verb} {n} from What's new"));
    }
    if optional > 0 {
        let n = plural(optional, "optional item", "optional items");
        parts.push(format!("{n} in What's new: pick them with `bindle whats-new`"));
    }
    if !st.drift.is_empty() {
        parts.push(format!("{} since Bindle set it up", plural(st.drift.len(), "change", "changes")));
    }
    if parts.is_empty() {
        let summary = if st.known { "as Bindle set it up" } else { "nothing from Bindle to compare" };
        return StagePlan::new(s, Todo::Nothing, summary);
    }
    let word = |k: Kind| match k {
        Kind::New => "new",
        Kind::Optional => "optional",
        Kind::Updated => "changed",
        Kind::Retired => "retired",
        Kind::Removed => "removed by you",
    };
    let mut details: Vec<String> = st.whats_new.iter().map(|(k, name)| format!("{}: {name}", word(*k))).collect();
    details.extend(st.drift.iter().cloned());
    let todo = if st.ticked.is_empty() { Todo::Report } else { Todo::Run(vec![Action::WhatsNew]) };
    StagePlan::new(s, todo, parts.join("; ")).details(details)
}

pub use bindle_core::restart::needs_restart;

/// Whether to restart, held ("don't restart yet") when a DKMS module isn't
/// built for an installed kernel or a boot image is missing, with the fix.
pub(super) fn reboot(a: &After, updated: &[String], pending: bool) -> StagePlan {
    let s = Stage::Reboot;
    let mut why = vec![];
    // With kernel-modules-hook the running kernel's modules stay as a copy no package owns: that is
    // the sign a kernel upgrade replaced it, as much as the folder being gone.
    let replaced = !a.kernel_modules_present || a.unowned_kernels.contains(&a.running_kernel);
    if replaced {
        why.push(format!("the running kernel ({}) was replaced", a.running_kernel));
    }
    let hits: Vec<&str> = updated.iter().map(String::as_str).filter(|n| needs_restart(n)).collect();
    if !hits.is_empty() {
        let verb = if pending { "will update" } else { "updated" };
        why.push(format!("{verb} {}", hits.join(", ")));
    }
    // A copy of the running kernel's modules (kernel-modules-hook keeps one until the restart) is
    // not an installed kernel: no package, headers or DKMS build for it, so nothing to fix there.
    let owned: Vec<Kernel> = a.kernels.iter().filter(|k| !a.unowned_kernels.contains(&k.version)).cloned().collect();
    let dkms = dkms_missing(&owned, &a.dkms);
    let uki = uki_findings(a);
    // A system that boots unified kernel images keeps no initramfs-*.img in /boot (mkinitcpio
    // writes the UKI instead): the UKI check above is the one that counts there.
    let boots_ukis = a.uki_presets || a.ukis.as_ref().is_some_and(|u| !u.is_empty());
    let images = match &a.boot {
        Some(b) if !boots_ukis => images_missing(&owned, b),
        _ => vec![],
    };
    let mut broken: Vec<String> =
        dkms.iter().map(|(m, k)| format!("{m} isn't built for {k}: pkexec dkms autoinstall -k {k}")).collect();
    broken.extend(images.iter().map(|f| format!("/boot/{f} is missing: pkexec mkinitcpio -P")));
    broken.extend(
        uki.missing.iter().map(|v| format!("no boot image holds the installed kernel {v}: pkexec mkinitcpio -P")),
    );
    if !broken.is_empty() {
        let mut details = broken.clone();
        details.extend(why.iter().map(|w| format!("restart afterwards: {w}")));
        let hold = format!("don't restart yet: {}", broken[0]);
        if pending {
            return StagePlan::new(s, Todo::Hold(hold.clone()), hold).details(details);
        }
        // After the upgrade: build what is missing (DKMS first: the images may include its modules).
        let mut kernels: Vec<&str> = dkms.iter().map(|(_, k)| k.as_str()).collect();
        kernels.dedup();
        let mut actions: Vec<Action> =
            kernels.iter().map(|k| Action::Root(["dkms", "autoinstall", "-k", k].map(String::from).to_vec())).collect();
        actions.push(Action::Root(vec!["mkinitcpio".into(), "-P".into()]));
        // Built without asking: restarting without them is what fails. Done, the row says so.
        let then = if why.is_empty() { "" } else { "; then restart" };
        let what = if kernels.is_empty() { "boot images" } else { "DKMS modules and boot images" };
        return StagePlan::new(s, Todo::Run(actions), format!("builds the missing {what} ({}){then}", broken[0]))
            .details(details);
    }
    let mut details = vec![];
    if a.boot.is_none() && a.ukis.is_none() && !a.kernels.is_empty() {
        details.push("boot images not checked: /boot can only be read as root".to_string());
    }
    let stale = uki_stale(a);
    if let Some((_, lines)) = &stale {
        details.extend(lines.iter().cloned());
    }
    let when = if pending && !replaced { "will be needed" } else { "recommended" };
    let summary = match (why.is_empty(), stale) {
        (true, None) => return StagePlan::new(s, Todo::Nothing, "not needed").details(details),
        (true, Some((note, _))) => note,
        (false, None) => format!("{when}: {}", why.join("; ")),
        (false, Some((note, _))) => format!("{when}: {}; {note}", why.join("; ")),
    };
    StagePlan::new(s, Todo::Report, summary).details(details)
}

/// Unified kernel images against the installed kernels.
fn uki_findings(a: &After) -> uki::Findings {
    let installed: Vec<String> =
        a.kernels.iter().map(|k| k.version.clone()).filter(|v| !a.unowned_kernels.contains(v)).collect();
    a.ukis.as_deref().map(|u| uki::check(&installed, u)).unwrap_or_default()
}

/// A stale image is its own reason to look at the boot menu, with or without
/// a restart: the boot loader can pick it, and it holds a kernel whose
/// modules are gone. (summary, details)
fn uki_stale(a: &After) -> Option<(String, Vec<String>)> {
    let stale = uki_findings(a).stale;
    if stale.is_empty() {
        return None;
    }
    let details = stale
        .iter()
        .map(|u| match u.kernel.as_str() {
            "" => format!("{} holds no kernel version I can read; check it before the next boot", u.path),
            k => format!(
                "{} holds kernel {k}, which is not installed; it can boot without its modules: remove it",
                u.path
            ),
        })
        .collect();
    Some((format!("{} boot image(s) hold a kernel that is not installed", stale.len()), details))
}
