//! Carry out a plan, stage by stage. Root commands go through one session
//! of Bindle's root helper (started only when the first one is due, so one
//! password prompt); AUR helpers, Flatpak and fwupd run as the user with
//! the terminal, as they expect. A failed stage doesn't stop the run, but
//! stages that depend on it are skipped: no AUR builds on top of a failed
//! system upgrade.

use std::collections::BTreeMap;
use std::path::PathBuf;

use bindle_core::uki::Uki;
use bindle_run::client::Launch;
use bindle_run::session::Session;
use bindle_run::sys;

use crate::plan::{Action, StagePlan, Todo};
use crate::stage::Stage;

/// What a frontend shows and asks.
pub trait Ui {
    /// Stage `index` (from 0) of `total` begins.
    fn stage(&mut self, index: usize, total: usize, plan: &StagePlan);
    /// A line from a command or about one.
    fn line(&mut self, line: &str);
    fn ask(&mut self, question: &str, default: bool) -> bool;
}

#[derive(Default)]
pub struct RunOpts {
    /// Questions take their "yes" answer.
    pub yes: bool,
    /// Print every command, run none, start no root helper.
    pub dry_run: bool,
    /// Root commands go to a helper that only records them, against this
    /// directory; user commands are printed.
    pub sandbox: Option<PathBuf>,
    pub launch: Launch,
    /// The user's terminal, for commands that ask questions.
    pub tty: Option<String>,
    /// The running Bindle is the AUR package: when the AUR stage updates it
    /// (it couldn't go first), the new one applies What's new at the end
    /// ([`NEW_BINDLE_SETUP`]), not this one with its older catalog.
    pub packaged: bool,
}

/// Why the Setup stage was left to the Bindle this run installed.
pub const NEW_BINDLE_SETUP: &str = "the new Bindle this run installed applies What's new next";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done,
    UpToDate,
    Reported,
    Skipped(String),
    Held(String),
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct StageResult {
    pub stage: Stage,
    pub outcome: Outcome,
    pub summary: String,
}

/// Plans the closing stages from the packages upgraded and /boot's files.
pub type Closing<'a> = dyn FnMut(&[String], BootView) -> Vec<StagePlan> + 'a;

/// What the root helper could read of the boot partition, which is often
/// root-only: the files in /boot, and the kernel inside each unified image.
#[derive(Debug, Default)]
pub struct BootView {
    pub files: Option<Vec<String>>,
    pub ukis: Option<Vec<Uki>>,
}

impl BootView {
    /// Fill what a look at the system couldn't read.
    pub fn into_after(self, mut now: crate::probe::After) -> crate::probe::After {
        now.boot = self.files.or(now.boot);
        now.ukis = self.ukis.or(now.ukis);
        now
    }
}

/// Run the stages of `plans` before the upgrade ends, then ask `after` for
/// the closing stages and run those. `after` is given the packages upgraded,
/// and the files in /boot when the root helper could list them (/boot is
/// often root-only).
pub fn run(plans: Vec<StagePlan>, after: &mut Closing, opts: &RunOpts, ui: &mut dyn Ui) -> Vec<StageResult> {
    let (results, handed) = run_handing_over(plans, after, opts, ui, false);
    debug_assert!(handed.is_none());
    results
}

/// [`run`]; when Bindle replaced itself and `hand_over` is set, the root
/// helper is left running for the new Bindle and the value to give it as
/// `bindle_run::client::HANDOVER_ENV` is returned: no second password.
pub fn run_handing_over(
    plans: Vec<StagePlan>,
    after: &mut Closing,
    opts: &RunOpts,
    ui: &mut dyn Ui,
    hand_over: bool,
) -> (Vec<StageResult>, Option<String>) {
    let log = format!("/var/log/bindle/upgrade-{}.log", sys::now_id());
    let session = Session::new(log, opts.dry_run, opts.sandbox.clone(), &opts.launch);
    let mut ex = Exec { opts, ui, session, blocked: BTreeMap::new(), updated: vec![], run_snapshot: false };
    let total = Stage::ALL.len();
    let mut results: Vec<StageResult> = vec![];
    let rehearsal = opts.dry_run || opts.sandbox.is_some();
    if !rehearsal {
        // The Bindle this one replaced mid-run left its root helper running.
        ex.session.adopt();
    }
    // Ask for the password once, now, when anything this run does needs it,
    // so the rest goes on unattended; the Bindle that replaces this one
    // mid-run takes the helper over.
    if !rehearsal && plans.iter().any(StagePlan::needs_root) {
        let ui = &mut *ex.ui;
        if let Err(e) = ex.session.start(&mut |l| ui.line(l)) {
            ex.ui.line(&format!("✗ {e:#}"));
        }
    }
    for plan in plans.into_iter().filter(|p| !p.stage.after_upgrade()) {
        if relaunch(&results, rehearsal) {
            // The new Bindle runs the rest, with its own pins and stages.
            let why = "the new Bindle goes on from here".to_string();
            results.push(StageResult { stage: plan.stage, outcome: Outcome::Skipped(why), summary: plan.summary });
            continue;
        }
        results.push(ex.timed(plan, results.len(), total));
    }
    if relaunch(&results, rehearsal) {
        let handed = if hand_over { ex.session.hand_over() } else { None };
        ex.session.quit();
        return (results, handed);
    }
    let updated = ex.updated.clone();
    let new_setup = !rehearsal && new_bindle(opts.packaged, &updated);
    let boot = BootView { files: ex.boot_files(), ukis: ex.boot_images() };
    let mut closing = after(&updated, boot).into_iter();
    while let Some(plan) = closing.next() {
        if new_setup && plan.stage == Stage::Setup {
            ex.ui.stage(results.len(), total, &plan);
            let outcome = Outcome::Skipped(NEW_BINDLE_SETUP.into());
            results.push(StageResult { stage: plan.stage, outcome, summary: NEW_BINDLE_SETUP.into() });
            continue;
        }
        let rebuilt = if plan.stage == Stage::Rebuild { rebuilt_names(&plan) } else { vec![] };
        let result = ex.timed(plan, results.len(), total);
        let done = result.outcome == Outcome::Done;
        results.push(result);
        if rebuilt.is_empty() || !done || rehearsal {
            continue;
        }
        // Remember what the rebuild didn't clear, so the next run doesn't rebuild it again.
        let stuck = crate::rebuild_state::settle(&rebuilt);
        if !stuck.is_empty() {
            ex.ui.line(&format!(
                "still flagged after the rebuild (prebuilt files?), so not rebuilt again: {}",
                stuck.join(", ")
            ));
        }
        // A rebuild can replace DKMS modules and boot images: plan the rest from a fresh look.
        let boot = BootView { files: ex.boot_files(), ukis: ex.boot_images() };
        let rest: Vec<StagePlan> = after(&updated, boot).into_iter().filter(|p| p.stage != Stage::Rebuild).collect();
        closing = rest.into_iter();
    }
    if ex.run_snapshot {
        // After everything, orphans and rebuilds included (the helper would also take it on quitting).
        if let Err(e) = ex.root(bindle_run::protocol::Request::RunSnapshotPost) {
            ex.ui.line(&format!("✗ the snapshot after the run: {e:#}"));
        }
    }
    if new_setup && hand_over {
        return (results, ex.session.hand_over());
    }
    ex.session.quit();
    (results, None)
}

/// "took 4m 12s", for a stage of 10 seconds or more.
fn took(secs: u64) -> Option<String> {
    match secs {
        0..10 => None,
        10..60 => Some(format!("took {secs}s")),
        _ => Some(format!("took {}m {:02}s", secs / 60, secs % 60)),
    }
}

/// Whether the packages upgraded so far replaced the packaged, running Bindle
/// (`bindle`, or `bindle-bin`, the prebuilt one).
fn new_bindle(packaged: bool, updated: &[String]) -> bool {
    packaged && updated.iter().any(|n| n == "bindle" || n == "bindle-bin")
}

/// The AUR stage updated the packaged Bindle: the caller starts the new one
/// for the Setup stage (`--only setup`), handing it the root helper.
pub fn setup_next(results: &[StageResult]) -> bool {
    results.iter().any(|r| r.stage == Stage::Setup && r.outcome == Outcome::Skipped(NEW_BINDLE_SETUP.into()))
}

/// The packages a Rebuilds plan rebuilds: what follows `--` in its command.
fn rebuilt_names(plan: &StagePlan) -> Vec<String> {
    let Todo::Run(actions) = &plan.todo else { return vec![] };
    actions
        .iter()
        .filter_map(|a| match a {
            crate::plan::Action::UserElevated(argv) => {
                argv.iter().position(|w| w == "--").map(|i| argv[i + 1..].to_vec())
            }
            _ => None,
        })
        .flatten()
        .collect()
}

/// Bindle replaced itself in this (real) run: the caller starts the new one
/// with `selfupdate::UPDATED_ENV` set, to do the rest.
pub fn relaunch(results: &[StageResult], rehearsal: bool) -> bool {
    !rehearsal && results.iter().any(|r| r.stage == Stage::Bindle && r.outcome == Outcome::Done)
}

struct Exec<'a> {
    opts: &'a RunOpts,
    ui: &'a mut dyn Ui,
    /// Root and user commands: one helper for the run.
    session: Session<'a>,
    /// Stages that won't run, and why.
    blocked: BTreeMap<Stage, String>,
    /// Packages upgraded so far.
    updated: Vec<String>,
    /// The run's "pre" snapshot was taken: take its "post" at the end.
    run_snapshot: bool,
}

impl Exec<'_> {
    /// [`Self::stage`], saying how long it took when that was a while: the
    /// log shows where a long run spent its time.
    fn timed(&mut self, plan: StagePlan, index: usize, total: usize) -> StageResult {
        let start = std::time::Instant::now();
        let result = self.stage(plan, index, total);
        if let Some(t) = took(start.elapsed().as_secs()) {
            self.ui.line(&t);
        }
        result
    }

    fn stage(&mut self, plan: StagePlan, index: usize, total: usize) -> StageResult {
        self.ui.stage(index, total, &plan);
        let result = |outcome| StageResult { stage: plan.stage, outcome, summary: plan.summary.clone() };
        if plan.runs()
            && let Some(why) = self.blocked.get(&plan.stage)
        {
            return result(Outcome::Held(why.clone()));
        }
        let actions = match &plan.todo {
            Todo::Skip(_) => return result(Outcome::Skipped(plan.summary.clone())),
            Todo::Hold(why) => return result(Outcome::Held(why.clone())),
            Todo::Nothing => return result(Outcome::UpToDate),
            Todo::Report => {
                if !self.agreed(&plan) {
                    let why = match plan.stage {
                        Stage::Preflight => "you chose to wait for mains power",
                        _ => "you stopped to read the news first",
                    };
                    self.block(&plan.stops, why);
                }
                return result(Outcome::Reported);
            }
            Todo::Run(actions) => actions,
        };
        if !self.agreed(&plan) {
            self.block(&plan.stops, "you stopped the upgrade");
            return result(Outcome::Skipped("you said no".into()));
        }
        // A prebuilt swap that failed leaves its source builds as they were:
        // the stage's AUR upgrades still go, and the stage reports it after.
        let (mut late, mut kept) = (None::<String>, Vec::<String>::new());
        for (n, action) in actions.iter().enumerate() {
            let Err(e) = self.action(action) else { continue };
            if let Action::Prebuilt(swaps) = action
                && n + 1 < actions.len()
            {
                let msg = format!("{e:#}");
                self.ui.line(&format!("✗ {msg}; the other AUR upgrades go on"));
                kept = swap_left_out(&e, swaps);
                late = Some(msg);
                continue;
            }
            let mut msg = late.take().map(|m| format!("{m}; ")).unwrap_or_default();
            msg.push_str(&format!("{e:#}"));
            // An AUR helper builds one package after another: some may have
            // upgraded before one failed. Those count as upgraded (uQ's setup,
            // the reboot check); the rest are named, since the helper's own
            // error scrolled past on the terminal.
            if !plan.upgrades.is_empty() && !self.session.dry_run && self.session.sandbox.is_none() {
                let (done, left) = partial(&plan.upgrades, &crate::probe::installed_versions());
                if !left.is_empty() {
                    msg.push_str(&format!("; not upgraded: {}", left.join(", ")));
                }
                self.updated.extend(done);
            }
            self.ui.line(&format!("✗ {msg}"));
            self.failed(plan.stage);
            return result(Outcome::Failed(msg));
        }
        self.updated.extend(plan.packages.iter().filter(|p| !kept.contains(p)).cloned());
        match late {
            Some(msg) => result(Outcome::Failed(msg)),
            None => result(Outcome::Done),
        }
    }

    fn agreed(&mut self, plan: &StagePlan) -> bool {
        match &plan.ask {
            Some(_) if self.opts.yes => true,
            Some((q, default)) => self.ui.ask(q, *default),
            None => true,
        }
    }

    fn block(&mut self, stages: &[Stage], why: &str) {
        for s in stages {
            self.blocked.entry(*s).or_insert_with(|| why.to_string());
        }
    }

    /// What a failure means for the stages after it.
    fn failed(&mut self, stage: Stage) {
        match stage {
            Stage::Pacman => {
                if self.opts.yes {
                    self.ui.line("pacman may have needed an answer it can't default (a conflict?): run `sudo pacman -Syu` yourself.");
                }
                self.block(&[Stage::Aur, Stage::Releases], "the system upgrade failed; fix that first")
            }
            Stage::Snapshot => {
                // Unattended, nobody can say "anyway": the upgrade waits.
                let go_on = !self.opts.yes && self.ui.ask("No snapshot was taken. Upgrade anyway?", false);
                if !go_on {
                    self.block(&[Stage::Pacman, Stage::Aur, Stage::Releases], "no snapshot was taken");
                }
            }
            _ => {}
        }
    }
}

/// The prebuilt packages a failed swap didn't put in: the ones it names, or
/// all of them when it went wrong as a whole.
fn swap_left_out(e: &anyhow::Error, swaps: &[crate::prebuilt::Swap]) -> Vec<String> {
    match e.downcast_ref::<bindle_run::aur_prebuilt::PrebuiltLeftOut>() {
        Some(l) => l.packages.clone(),
        None => swaps.iter().map(|w| w.to.clone()).collect(),
    }
}

/// After a failed stage: which of its upgrades happened anyway (by name), and
/// the ones that didn't (`name old → new`). Nothing is known when `pacman -Q`
/// gave nothing.
fn partial(upgrades: &[crate::parse::Update], installed: &BTreeMap<String, String>) -> (Vec<String>, Vec<String>) {
    if installed.is_empty() {
        return (vec![], vec![]);
    }
    let (done, left): (Vec<_>, Vec<_>) =
        upgrades.iter().partition(|u| installed.get(&u.name).is_some_and(|v| *v != u.old));
    (
        done.into_iter().map(|u| u.name.clone()).collect(),
        left.into_iter().map(|u| format!("{} {} → {}", u.name, u.old, u.new)).collect(),
    )
}

#[path = "run_actions.rs"]
mod actions;

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
