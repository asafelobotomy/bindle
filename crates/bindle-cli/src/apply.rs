//! `bindle apply` / `bindle undo` in the terminal: show the plan, ask, then
//! run it through `bindle_run::apply`, printing its progress.

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Result, bail};
use bindle_core::{Catalog, Facts, Plan, Selection, Step, plan};
use bindle_run::apply::{Progress, root_request};
use bindle_run::client::HelperClient;
use bindle_run::protocol::Request;

pub use bindle_run::apply::Options;
pub use bindle_run::{helper, snapshot, sys};

use crate::{print, selection, tui};

#[derive(Debug, PartialEq)]
pub enum Outcome {
    NothingToDo,
    Cancelled,
    Applied,
    /// A step failed after changes began; the cause has been printed.
    Failed,
}

pub fn confirm(question: &str, default_yes: bool) -> bool {
    print!("{question} {} ", if default_yes { "[Y/n]" } else { "[y/N]" });
    let _ = io::stdout().flush();
    let mut answer = String::new();
    if io::stdin().lock().read_line(&mut answer).is_err() {
        return false;
    }
    match answer.trim().to_lowercase().as_str() {
        "" => default_yes,
        a => a == "y" || a == "yes",
    }
}

/// Prints an apply's progress the way the terminal always has.
struct Printer;

impl Progress for Printer {
    fn snapshot(&mut self, id: &str) {
        println!("Snapshot {id} saved: `bindle undo` reverts this run.\n");
    }
    fn step(&mut self, index: usize, total: usize, step: &Step) {
        println!("[{}/{total}] {}", index + 1, print::describe(step));
    }
    fn output(&mut self, line: &str) {
        println!("    │ {line}");
    }
    fn note(&mut self, line: &str) {
        println!("    {line}");
    }
}

pub fn apply(plan: &Plan, facts: &Facts, opts: &Options) -> Result<Outcome> {
    let (outcome, stop) = apply_once(plan, facts, opts, true)?;
    if let Some(stop) = stop {
        stop.print();
    }
    Ok(outcome)
}

/// Where a failed apply stopped; `left_out` names the AUR packages when the step that
/// failed installed some of its packages and not these.
struct Stopped {
    step: usize,
    total: usize,
    log: PathBuf,
    snapshot: bool,
    left_out: Vec<String>,
}

impl Stopped {
    fn print(&self) {
        println!("\nStopped at step {}/{}. Nothing after it ran.", self.step, self.total);
        println!("Log: {}", self.log.display());
        if self.snapshot {
            println!("Undo the changes so far: bindle undo");
        }
        println!("Steps are idempotent: fix the cause and run Bindle again to continue.");
    }
}

/// Show the plan, ask (unless `--yes` or `ask` is off) and run it. A failure's cause is
/// printed; what to say about where it stopped is the caller's.
fn apply_once(plan: &Plan, facts: &Facts, opts: &Options, ask: bool) -> Result<(Outcome, Option<Stopped>)> {
    if opts.sandbox.is_none() && sys::is_root() {
        bail!("run Bindle as your normal user; it asks for your password when it needs it");
    }
    print::plan_lines(plan).iter().for_each(|l| println!("{l}"));
    if plan.is_empty() {
        return Ok((Outcome::NothingToDo, None));
    }
    println!();
    if ask && !opts.yes {
        if !io::stdin().is_terminal() {
            bail!("refusing to apply without a terminal; pass --yes to confirm non-interactively");
        }
        if !confirm("Apply these changes?", false) {
            return Ok((Outcome::Cancelled, None));
        }
    }
    let report = bindle_run::apply::run(plan, facts, opts, &mut Printer)?;
    let total = report.total;
    if let Some((i, e)) = report.failed {
        println!("  ✗ {e:#}");
        let left_out = e.downcast_ref::<bindle_run::AurLeftOut>().map(|l| l.packages.clone()).unwrap_or_default();
        let stop = Stopped { step: i + 1, total, log: report.log, snapshot: report.snapshot.is_some(), left_out };
        return Ok((Outcome::Failed, Some(stop)));
    }
    println!("\nAll {total} steps applied. Log: {}", report.log.display());
    if report.snapshot.is_some() {
        println!("Undo with `bindle undo`.");
    }
    if report.needs_reboot {
        println!("Reboot to load the new kernel, microcode or drivers.");
    } else if report.relogin {
        println!("Log out and back in for the new group memberships.");
    }
    for (module, todo) in &report.manual {
        println!("Needs a manual step ({module}): {todo}");
    }
    Ok((Outcome::Applied, None))
}

pub fn undo(id: Option<String>, list: bool, force: bool, opts: &Options) -> Result<()> {
    let root = opts.root();
    let snaps = snapshot::list(&root);
    if list || (snaps.is_empty() && id.is_none()) {
        if snaps.is_empty() {
            println!("No snapshots in {}.", sys::host(&root, snapshot::DIR).display());
        }
        for m in &snaps {
            let mods: Vec<&str> = m.label.split(", ").collect();
            let label = match mods.len() {
                0..=4 => m.label.clone(),
                n => format!("{}, +{} more", mods[..3].join(", "), n - 3),
            };
            println!(
                "{}  {}  {} files, {} units, {} packages  [{label}]{}",
                m.id,
                m.created,
                m.files.len(),
                m.units.len(),
                m.packages.len() + m.aur.len(),
                if m.undone { "  (undone)" } else { "" },
            );
        }
        return Ok(());
    }
    // Newest first: each restore puts files back as they were before that run.
    let session = match id {
        Some(id) => vec![snapshot::load(&root, &id)?],
        None => snapshot::latest_session(&snaps),
    };
    if session.is_empty() {
        println!("Nothing left to undo: every snapshot has been undone (`bindle undo <id>` reverts one again).");
        return Ok(());
    }
    for m in &session {
        println!(
            "Undo snapshot {} ({}){}:",
            m.id,
            m.created,
            if m.complete { "" } else { ", an apply that stopped early" }
        );
        for f in &m.files {
            println!("  {} {}", if f.existed { "restore" } else { "remove " }, f.path);
        }
        if !m.units.is_empty() {
            println!("  systemctl disable --now {}", m.units.join(" "));
        }
        if !m.packages.is_empty() || !m.aur.is_empty() {
            println!(
                "  packages stay installed ({}); the command to remove them is printed at the end",
                m.packages.len() + m.aur.len()
            );
        }
        if !m.manual.is_empty() {
            println!("Not reverted (undo by hand if needed):");
            m.manual.iter().for_each(|c| println!("  {c}"));
        }
    }
    if !opts.yes && !confirm("Proceed?", false) {
        return Ok(());
    }
    let log = format!("/var/log/bindle/undo-{}.log", sys::now_id());
    let mut helper = HelperClient::start(opts.sandbox.as_deref(), &log)?;
    let mut failed = Vec::new();
    for m in &session {
        if let Err(e) =
            root_request(&mut helper, &Request::Restore { id: m.id.clone(), force }, &mut |l| println!("    │ {l}"))
        {
            println!("  ✗ {e:#}");
            failed.push(m.id.clone());
        }
    }
    helper.quit();
    let pkgs: Vec<&String> =
        session.iter().flat_map(|m| m.packages.iter().chain(&m.aur)).filter(|p| still_installed(p, &root)).collect();
    if !pkgs.is_empty() {
        println!("\nPackages are left installed. To remove them:");
        println!("  pkexec pacman -Rns {}", pkgs.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" "));
    }
    if !failed.is_empty() {
        bail!("undo incomplete for snapshot(s) {}; see the log", failed.join(", "));
    }
    println!("\nUndo complete.");
    Ok(())
}

fn still_installed(pkg: &str, root: &Path) -> bool {
    root == Path::new("/") && Command::new("pacman").args(["-Q", pkg]).output().is_ok_and(|o| o.status.success())
}

/// Written into the new system by the archinstall plugin.
pub const SYSTEM_SELECTION: &str = "/etc/bindle/selection.toml";

pub fn read_current(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Resolve, apply, and remember the selection once changes were made: also
/// when a step failed, so that running Bindle again (from any frontend)
/// continues with the same choices instead of an older selection.
pub fn apply_selection(catalog: &Catalog, facts: &Facts, sel: &Selection, opts: Options) -> Result<bool> {
    let current = |p: &str| match &opts.sandbox {
        Some(root) => std::fs::read_to_string(sys::host(root, p)).ok(),
        None => read_current(p),
    };
    let p = plan::resolve(catalog, facts, sel, &current)?;
    let (outcome, stop) = apply_once(&p, facts, &opts, true)?;
    let mut without = None;
    if let Some(stop) = stop {
        without = carry_on(catalog, sel, &p, &stop, &opts)?;
        if without.is_none() {
            stop.print();
        }
    }
    if matches!(outcome, Outcome::Applied | Outcome::Failed)
        && opts.sandbox.is_none()
        && let Some(path) = selection::default_path()
    {
        save_after(sel, &path)?;
    }
    if let Some(names) = without {
        bail!("the setup is done except for {names}: run Bindle again to retry");
    }
    if outcome == Outcome::Failed {
        bail!("apply failed");
    }
    Ok(outcome != Outcome::Cancelled)
}

/// Remember what was applied. An exact (`--only`) run adds its modules to the saved selection
/// rather than replacing it, and saves nothing where no selection was saved yet.
fn save_after(sel: &Selection, path: &Path) -> Result<()> {
    let keep = if sel.exact {
        let Ok(saved) = selection::load(path) else { return Ok(()) };
        only_into(saved, sel)
    } else {
        sel.clone()
    };
    selection::save(&keep, path)?;
    println!("Selection saved to {} (replay with `bindle apply --from`).", path.display());
    Ok(())
}

/// `saved` with the exact run's modules added (once) and no longer excluded.
fn only_into(saved: Selection, exact: &Selection) -> Selection {
    let mut s = saved;
    s.exclude.retain(|m| !exact.include.contains(m));
    for m in &exact.include {
        if !s.include.contains(m) {
            s.include.push(m.clone());
        }
    }
    s
}

/// Part of the AUR step failed: apply the rest of the selection without the modules
/// whose packages didn't install, so one package that can't build doesn't leave the
/// desktop half set up. Returns the modules left out once the rest is applied; None
/// when there is nothing to carry on with or the second run stopped too (it has then
/// said where).
fn carry_on(catalog: &Catalog, sel: &Selection, p: &Plan, stop: &Stopped, opts: &Options) -> Result<Option<String>> {
    if stop.left_out.is_empty() || opts.sandbox.is_some() {
        return Ok(None);
    }
    let Some((rest, modules)) = plan::without_packages(catalog, sel, &p.modules, &stop.left_out) else {
        return Ok(None);
    };
    let names: Vec<String> =
        modules.iter().map(|id| catalog.module(id).map_or(id.clone(), |m| m.name.clone())).collect();
    let names = names.join(", ");
    println!("\nCarrying on without {names}. Log of the part that failed: {}\n", stop.log.display());
    // What the first run installed is there now: plan the rest against the system as it is.
    let facts = Facts::detect();
    let rest_plan = plan::resolve(catalog, &facts, &rest, &read_current)?;
    let yes = Options { yes: true, sandbox: None, launch: opts.launch.clone(), defer_user: opts.defer_user.clone() };
    let (outcome, stopped) = apply_once(&rest_plan, &facts, &yes, false)?;
    if let Some(stopped) = stopped {
        stopped.print();
    }
    Ok(matches!(outcome, Outcome::Applied | Outcome::NothingToDo).then_some(names))
}

/// What the wizard starts from: the selection this user last applied (or
/// tried to), else the profile chosen before install (`bindle iso`).
pub fn seed_selection() -> Option<Selection> {
    let own = selection::default_path().and_then(|p| selection::load(&p).ok());
    own.or_else(|| selection::load(Path::new(SYSTEM_SELECTION)).ok())
}

/// Run the wizard; if the user chose to apply, apply. Returns whether the
/// user went through with it (applied, or nothing was left to do).
pub fn wizard(catalog: &Catalog, facts: &Facts, sandbox: Option<PathBuf>) -> Result<bool> {
    let seed = seed_selection();
    match tui::run(catalog, facts, seed)? {
        Some(sel) => apply_selection(catalog, facts, &sel, Options { yes: false, sandbox, ..Default::default() }),
        None => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_only_run_adds_to_the_saved_selection() {
        let saved = Selection {
            profile: Some("desktop".into()),
            include: vec!["uq".into()],
            exclude: vec!["icons-tango".into(), "gimp".into()],
            ..Default::default()
        };
        let only = Selection { include: vec!["icons-tango".into(), "uq".into()], exact: true, ..Default::default() };
        let s = only_into(saved, &only);
        assert_eq!(s.profile.as_deref(), Some("desktop"));
        assert_eq!(s.include, ["uq", "icons-tango"]);
        assert_eq!(s.exclude, ["gimp"]);
        assert!(!s.exact);
    }
}
