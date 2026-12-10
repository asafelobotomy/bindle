//! What bindleup prints: the `--check` report and the closing table.

use crate::plan::{StagePlan, Todo};
use crate::run::{Outcome, StageResult};

/// Detail lines shown per stage before "… and N more".
pub const MAX_DETAILS: usize = 12;

fn width() -> usize {
    crate::Stage::ALL.iter().map(|s| s.title().len()).max().unwrap_or(0)
}

/// Details of a stage, indented, cut at [`MAX_DETAILS`].
pub fn details(plan: &StagePlan) -> Vec<String> {
    let mut out: Vec<String> = plan.details.iter().take(MAX_DETAILS).map(|d| format!("    {d}")).collect();
    if plan.details.len() > MAX_DETAILS {
        out.push(format!("    … and {} more", plan.details.len() - MAX_DETAILS));
    }
    out
}

/// `--check`: one line per stage with what it would do, then its details.
pub fn check(plans: &[StagePlan]) -> Vec<String> {
    let w = width();
    let mut out = vec![];
    for p in plans {
        let mark = match &p.todo {
            Todo::Run(_) => "→",
            Todo::Report => "!",
            Todo::Nothing => "✓",
            Todo::Skip(_) => "–",
            Todo::Hold(_) => "‖",
        };
        let mut line = format!("{mark} {:<w$}  {}", p.stage.title(), p.summary);
        if let Todo::Hold(why) = &p.todo {
            line.push_str(&format!(" (held: {why})"));
        }
        out.push(line);
        if !matches!(p.todo, Todo::Skip(_) | Todo::Nothing) {
            out.extend(details(p));
        }
    }
    let todo = plans.iter().filter(|p| p.runs()).count();
    out.push(String::new());
    out.push(match todo {
        0 => "Nothing to update.".into(),
        n => format!("{n} stage(s) have work to do. Run `bindleup` to do it."),
    });
    out
}

/// The closing table: one row per stage. A `rehearsal` (dry run, sandbox)
/// ran nothing, and says so.
pub fn table(results: &[StageResult], rehearsal: bool) -> Vec<String> {
    let w = width();
    let mut out = vec![format!("  {:<w$}  {:<11}  Details", "Stage", "Result")];
    for r in results {
        let (word, detail) = match &r.outcome {
            Outcome::Done if rehearsal => ("✓ rehearsed", r.summary.clone()),
            Outcome::Done => ("✓ done", r.summary.clone()),
            Outcome::UpToDate => ("✓ current", r.summary.clone()),
            Outcome::Reported => ("! note", r.summary.clone()),
            Outcome::Skipped(why) => ("– skipped", why.clone()),
            Outcome::Held(why) => ("‖ held", why.clone()),
            Outcome::Failed(why) => ("✗ failed", why.clone()),
        };
        out.push(format!("  {:<w$}  {word:<11}  {detail}", r.stage.title()));
    }
    out
}

/// The end of a run at a terminal: what changed or needs a look, one row
/// each (failures first); stages with nothing to do, and stages left out for
/// the same reason, share a line.
pub fn summary(results: &[StageResult], rehearsal: bool) -> Vec<String> {
    let w = width();
    let mut rows: Vec<(u8, String)> = vec![];
    let mut current: Vec<&str> = vec![];
    let mut skipped: Vec<(String, Vec<&str>)> = vec![];
    for r in results {
        let title = r.stage.title();
        let (rank, mark, text) = match &r.outcome {
            Outcome::Failed(why) => (0, "✗", why.clone()),
            Outcome::Held(why) => (1, "‖", why.clone()),
            Outcome::Done if rehearsal => (2, "✓", format!("{} (rehearsed)", r.summary)),
            Outcome::Done => (2, "✓", r.summary.replace(" to upgrade", " upgraded")),
            Outcome::Reported => (3, "!", r.summary.clone()),
            Outcome::UpToDate => {
                current.push(title);
                continue;
            }
            Outcome::Skipped(why) => {
                match skipped.iter_mut().find(|(w, _)| w == why) {
                    Some((_, list)) => list.push(title),
                    None => skipped.push((why.clone(), vec![title])),
                }
                continue;
            }
        };
        rows.push((rank, format!("  {mark} {title:<w$}  {text}")));
    }
    rows.sort_by_key(|(rank, _)| *rank);
    let mut out: Vec<String> = rows.into_iter().map(|(_, l)| l).collect();
    if !current.is_empty() {
        out.push(format!("  ✓ Up to date: {}", current.join(", ")));
    }
    for (why, list) in skipped {
        out.push(format!("  – Left out ({why}): {}", list.join(", ")));
    }
    out
}

/// Where a run's whole output is kept for the user: `~/.cache/bindle/upgrade-<time>.log`.
pub fn log_file() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))?
        .join("bindle");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join(format!("upgrade-{}.log", bindle_run::sys::now_id())))
}

pub fn any_failed(results: &[StageResult]) -> bool {
    results.iter().any(|r| matches!(r.outcome, Outcome::Failed(_)))
}

/// Each failed stage as a line for uQ's Problems page (`BINDLE-004`, in `uq/diag/bindle.toml`).
pub fn problems(results: &[StageResult]) -> Vec<String> {
    results
        .iter()
        .filter_map(|r| match &r.outcome {
            Outcome::Failed(why) => Some(format!("bindle: [BINDLE-004] bindleUP: {} failed: {why}", r.stage.title())),
            _ => None,
        })
        .collect()
}

/// Write [`problems`] to the user journal under the identifier `bindle`, which uQ's Problems
/// page reads wherever the run was (a terminal, the window, uQ Settings). Best effort: without
/// `systemd-cat` nothing is written.
pub fn log_problems(results: &[StageResult]) {
    use std::io::Write;
    let lines = problems(results);
    if lines.is_empty() {
        return;
    }
    let child = std::process::Command::new("systemd-cat")
        .args(["-t", "bindle", "-p", "err"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    if let Ok(mut child) = child {
        if let Some(mut stdin) = child.stdin.take() {
            for l in &lines {
                let _ = writeln!(stdin, "{}", l.replace('\n', " "));
            }
        }
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Stage;
    use crate::plan::{Options, plan};
    use crate::probe::Probe;

    #[test]
    fn failed_stages_become_problem_lines() {
        let r = |stage, outcome| StageResult { stage, outcome, summary: String::new() };
        let results = [
            r(Stage::Pacman, Outcome::Failed("`pacman -Syu` failed (exit status: 1)".into())),
            r(Stage::Aur, Outcome::Held("the system upgrade failed; fix that first".into())),
            r(Stage::Flatpak, Outcome::Done),
        ];
        assert_eq!(
            problems(&results),
            ["bindle: [BINDLE-004] bindleUP: Packages failed: `pacman -Syu` failed (exit status: 1)"]
        );
    }

    #[test]
    fn check_lists_every_stage_and_cuts_long_details() {
        let ups = (0..20).map(|i| crate::parse::Update { name: format!("p{i}"), old: "1".into(), new: "2".into() });
        let p = Probe { pacman: Ok(ups.collect()), ..Default::default() };
        let lines = check(&plan(&p, &Options::default()));
        assert!(lines.iter().any(|l| l.starts_with("→ Packages") && l.ends_with("20 packages to upgrade")));
        assert!(lines.contains(&"    … and 8 more".to_string()));
        assert_eq!(lines.last().unwrap(), "1 stage(s) have work to do. Run `bindleup` to do it.");
        assert_eq!(lines.iter().filter(|l| !l.starts_with("    ") && !l.is_empty()).count(), Stage::ALL.len() + 1);
    }

    #[test]
    fn table_rows_line_up_and_show_failures() {
        let results = [
            StageResult { stage: Stage::Pacman, outcome: Outcome::Done, summary: "3 packages".into() },
            StageResult { stage: Stage::Aur, outcome: Outcome::Failed("paru failed".into()), summary: "x".into() },
            StageResult { stage: Stage::Firmware, outcome: Outcome::Skipped("--skip".into()), summary: "x".into() },
        ];
        let t = table(&results, false);
        assert!(table(&results, true)[1].contains("✓ rehearsed"));
        assert_eq!(t.len(), 4);
        assert!(t[2].contains("✗ failed") && t[2].ends_with("paru failed"));
        let col = |l: &str| l.find(['✓', '✗', '–']).unwrap();
        assert_eq!(col(&t[1]), col(&t[2]));
        assert!(any_failed(&results));
    }
    #[test]
    fn summary_puts_failures_first_and_groups_the_quiet_stages() {
        let r = |stage, outcome, summary: &str| StageResult { stage, outcome, summary: summary.into() };
        let left = || Outcome::Skipped("the new Bindle goes on from here".into());
        let results = [
            r(Stage::Bindle, Outcome::Done, "Bindle 0.1.89 → 0.1.94"),
            r(Stage::Mirrors, Outcome::UpToDate, "fresh"),
            r(Stage::Pacman, Outcome::Done, "17 packages to upgrade"),
            r(Stage::Aur, Outcome::Failed("paru failed".into()), "x"),
            r(Stage::Flatpak, left(), "x"),
            r(Stage::Firmware, left(), "x"),
            r(Stage::Orphans, Outcome::UpToDate, "none"),
        ];
        let s = summary(&results, false);
        assert!(s[0].starts_with("  ✗ AUR") && s[0].ends_with("paru failed"), "{s:?}");
        assert!(s[2].ends_with("17 packages upgraded"), "{s:?}");
        assert_eq!(s[3], "  ✓ Up to date: Mirrors, Orphans");
        assert_eq!(s[4], "  – Left out (the new Bindle goes on from here): Flatpak, Firmware");
        assert_eq!(s.len(), 5);
    }
}
