//! bindleUP's one question: what to update. Asked once at the start of a
//! terminal run; after it (and the password) the run is unattended.

use std::collections::BTreeSet;
use std::io::{BufRead, Write};

use bindle_upgrade::{Stage, StagePlan, Todo};

/// A line of the list: a stage that would run, or an extra switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Stage(Stage),
    /// `fwupdmgr update`, not only listed.
    Firmware,
    /// Remove orphaned packages once the upgrade is done.
    Orphans,
}

#[derive(Debug, Clone)]
pub struct Choice {
    pub item: Item,
    pub label: String,
    pub on: bool,
}

/// What the user chose.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Picked {
    /// Stages left out.
    pub skip: BTreeSet<Stage>,
    pub firmware: bool,
    pub remove_orphans: bool,
}

/// The things this run can do, each on by default.
pub fn choices(plans: &[StagePlan], firmware_updates: bool) -> Vec<Choice> {
    let mut out: Vec<Choice> = plans
        .iter()
        .filter(|p| matches!(p.todo, Todo::Run(_)) && p.stage != Stage::Snapshot)
        .map(|p| Choice { item: Item::Stage(p.stage), label: format!("{}: {}", p.stage.title(), p.summary), on: true })
        .collect();
    if firmware_updates {
        out.push(Choice { item: Item::Firmware, label: "Firmware: install the updates fwupd lists".into(), on: true });
    }
    // Which packages are orphans is only known once the upgrade ran.
    out.push(Choice { item: Item::Orphans, label: "Clean up: remove orphaned packages afterwards".into(), on: true });
    out
}

/// Numbers (`1 3`, `1,3`) to flip; anything else is an error naming it.
pub fn parse_toggles(input: &str, n: usize) -> Result<Vec<usize>, String> {
    input
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .map(|w| match w.parse::<usize>() {
            Ok(i) if (1..=n).contains(&i) => Ok(i - 1),
            _ => Err(format!("`{w}` isn't one of 1-{n}")),
        })
        .collect()
}

pub fn picked(choices: &[Choice]) -> Picked {
    let mut p = Picked::default();
    for c in choices {
        match (&c.item, c.on) {
            (Item::Stage(s), false) => {
                p.skip.insert(*s);
            }
            (Item::Firmware, on) => p.firmware = on,
            (Item::Orphans, on) => p.remove_orphans = on,
            _ => {}
        }
    }
    p
}

fn show(choices: &[Choice], out: &mut dyn Write) {
    let _ = writeln!(out, "\nWhat should bindleup update?");
    for (i, c) in choices.iter().enumerate() {
        let _ = writeln!(out, "  {:>2}. [{}] {}", i + 1, if c.on { "x" } else { " " }, c.label);
    }
}

/// Ask until the user starts (`Some`) or quits (`None`). Nothing is asked
/// again after this: no y/n, no build review.
pub fn ask(mut choices: Vec<Choice>, input: &mut dyn BufRead, out: &mut dyn Write) -> Option<Picked> {
    loop {
        show(&choices, out);
        let _ = write!(out, "Enter starts; numbers switch items on or off (e.g. 2 4); q quits: ");
        let _ = out.flush();
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if line.eq_ignore_ascii_case("q") {
            return None;
        }
        if line.is_empty() {
            if choices.iter().any(|c| c.on) {
                return Some(picked(&choices));
            }
            let _ = writeln!(out, "Nothing is switched on.");
            continue;
        }
        match parse_toggles(line, choices.len()) {
            Ok(ix) => ix.into_iter().for_each(|i| choices[i].on = !choices[i].on),
            Err(e) => {
                let _ = writeln!(out, "{e}");
            }
        }
    }
}

/// `--check --notify`: a notification when there is work; its Update
/// button opens the update window (or bindleup in a terminal).
pub fn notify(plans: &[StagePlan]) -> anyhow::Result<()> {
    refresh_check_unit();
    let work: Vec<String> =
        plans.iter().filter(|p| p.runs()).map(|p| format!("{}: {}", p.stage.title(), p.summary)).collect();
    if work.is_empty() {
        return Ok(());
    }
    let summary =
        if work.len() == 1 { "An update is ready".to_string() } else { format!("{} updates are ready", work.len()) };
    let body = work.iter().take(4).cloned().collect::<Vec<_>>().join("\n");
    if crate::notify::show(&summary, &body, &[("update", "Update"), ("later", "Later")])?.as_deref() == Some("update") {
        let exe = bindle_run::own_exe::own_exe()?;
        let args: &[&str] =
            if crate::gui::available().is_some() { &["upgrade", "--gui"] } else { &["in-terminal", "upgrade"] };
        update_window(&exe, args).spawn()?;
    }
    Ok(())
}

/// The update window started from the update-check timer. That runs as a
/// systemd oneshot in `background.slice` at idle priority: a plain child
/// would carry its Nice=19 and idle IO, and be killed with the unit's
/// cgroup as soon as `--check` returns. Under systemd (`INVOCATION_ID`) it
/// starts as an app unit of its own instead, with default priorities.
fn update_window(exe: &std::path::Path, args: &[&str]) -> std::process::Command {
    let own_unit = std::env::var_os("INVOCATION_ID").is_some() && bindle_core::uq_fs::on_path("systemd-run");
    window_command(exe, args, own_unit)
}

fn window_command(exe: &std::path::Path, args: &[&str], own_unit: bool) -> std::process::Command {
    if !own_unit {
        let mut cmd = std::process::Command::new(exe);
        cmd.args(args);
        return cmd;
    }
    let mut cmd = std::process::Command::new("systemd-run");
    cmd.args(["--user", "--collect", "--quiet", "--slice=app.slice"]);
    cmd.arg(format!("--unit=app-bindleup-{}", std::process::id()));
    for key in SESSION_ENV {
        if let Some(v) = std::env::var_os(key) {
            let mut kv = std::ffi::OsString::from(format!("--setenv={key}="));
            kv.push(v);
            cmd.arg(kv);
        }
    }
    cmd.arg("--").arg(exe).args(args);
    cmd
}

/// What `bindo update-notify on` now adds to the check's service unit.
const BACKGROUND_JOB: &str = "# uQ's convention for background jobs: CPU and disk time only when nothing
# else wants it. The Update button starts the update window as its own app.
Slice=background.slice
Nice=19
CPUWeight=idle
IOSchedulingClass=idle
MemoryHigh=1G
";

/// Brings a check unit an older Bindle wrote up to date (it ran in
/// app.slice at normal priority). Best effort; systemd uses it next time.
fn refresh_check_unit() {
    let Some(dir) = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".config")))
    else {
        return;
    };
    let path = dir.join("systemd/user/bindle-update-check.service");
    let Some(new) = std::fs::read_to_string(&path).ok().and_then(|old| with_background_job(&old)) else {
        return;
    };
    if std::fs::write(&path, new).is_ok() {
        let _ = std::process::Command::new("systemctl").args(["--user", "daemon-reload"]).status();
    }
}

/// `unit` with [`BACKGROUND_JOB`] added, when it is Bindle's and lacks it.
fn with_background_job(unit: &str) -> Option<String> {
    if !unit.starts_with("# Managed by Bindle (bindo update-notify)") || unit.contains("Slice=") {
        return None;
    }
    let mut out = unit.trim_end().to_string();
    out.push('\n');
    out.push_str(BACKGROUND_JOB);
    Some(out)
}

/// What the update window needs from the session to open on it.
const SESSION_ENV: [&str; 8] = [
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "XAUTHORITY",
    "XDG_RUNTIME_DIR",
    "XDG_CURRENT_DESKTOP",
    "XDG_SESSION_TYPE",
    "HYPRLAND_INSTANCE_SIGNATURE",
    "DBUS_SESSION_BUS_ADDRESS",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Choice> {
        vec![
            Choice { item: Item::Stage(Stage::Pacman), label: "p".into(), on: true },
            Choice { item: Item::Stage(Stage::Aur), label: "a".into(), on: true },
            Choice { item: Item::Firmware, label: "f".into(), on: true },
            Choice { item: Item::Orphans, label: "o".into(), on: true },
        ]
    }

    #[test]
    fn update_window_runs_as_its_own_app_under_systemd() {
        let exe = std::path::Path::new("/usr/bin/bindle");
        let plain = window_command(exe, &["upgrade", "--gui"], false);
        assert_eq!(plain.get_program(), exe);
        let unit = window_command(exe, &["upgrade", "--gui"], true);
        assert_eq!(unit.get_program(), "systemd-run");
        let argv: Vec<_> = unit.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(argv[..4], ["--user", "--collect", "--quiet", "--slice=app.slice"]);
        assert!(argv[4].starts_with("--unit=app-bindleup-"), "{argv:?}");
        let dash = argv.iter().position(|a| a == "--").unwrap();
        assert_eq!(argv[dash + 1..], ["/usr/bin/bindle", "upgrade", "--gui"]);
    }

    #[test]
    fn old_check_unit_gets_background_job_settings() {
        let old = "# Managed by Bindle (bindo update-notify)\n[Service]\nType=oneshot\nTimeoutStartSec=45min\n";
        let new = with_background_job(old).unwrap();
        assert!(new.ends_with(BACKGROUND_JOB) && new.contains("TimeoutStartSec=45min\n# uQ"), "{new}");
        assert_eq!(with_background_job(&new), None, "already done");
        assert_eq!(with_background_job("[Service]\nType=oneshot\n"), None, "not Bindle's");
    }

    #[test]
    fn toggles_parse() {
        assert_eq!(parse_toggles("1 3,4", 4).unwrap(), [0, 2, 3]);
        assert!(parse_toggles("5", 4).is_err());
        assert!(parse_toggles("x", 4).is_err());
        assert!(parse_toggles("0", 4).is_err());
        assert!(parse_toggles("", 4).unwrap().is_empty());
    }

    #[test]
    fn enter_takes_everything() {
        let p = ask(sample(), &mut "\n".as_bytes(), &mut Vec::new()).unwrap();
        assert_eq!(p, Picked { skip: BTreeSet::new(), firmware: true, remove_orphans: true });
    }

    #[test]
    fn toggled_items_are_left_out() {
        let p = ask(sample(), &mut "2 3\n\n".as_bytes(), &mut Vec::new()).unwrap();
        assert_eq!(p.skip, [Stage::Aur].into());
        assert!(!p.firmware && p.remove_orphans);
    }

    #[test]
    fn quitting_and_a_closed_input_start_nothing() {
        assert!(ask(sample(), &mut "q\n".as_bytes(), &mut Vec::new()).is_none());
        assert!(ask(sample(), &mut "".as_bytes(), &mut Vec::new()).is_none());
    }

    #[test]
    fn all_off_does_not_start() {
        let mut out = Vec::new();
        assert!(ask(sample(), &mut "1 2 3 4\n\nq\n".as_bytes(), &mut out).is_none());
        assert!(String::from_utf8(out).unwrap().contains("Nothing is switched on."));
    }

    #[test]
    fn choices_list_what_runs() {
        let plans = vec![
            StagePlan {
                stage: Stage::Pacman,
                todo: Todo::Run(vec![]),
                summary: "2 packages".into(),
                details: vec![],
                ask: None,
                stops: vec![],
                packages: vec![],
                upgrades: vec![],
            },
            StagePlan {
                stage: Stage::News,
                todo: Todo::Report,
                summary: "n".into(),
                details: vec![],
                ask: None,
                stops: vec![],
                packages: vec![],
                upgrades: vec![],
            },
        ];
        let c = choices(&plans, true);
        assert_eq!(
            c.iter().map(|c| c.item.clone()).collect::<Vec<_>>(),
            [Item::Stage(Stage::Pacman), Item::Firmware, Item::Orphans]
        );
    }
}
