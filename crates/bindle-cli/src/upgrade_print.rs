//! How `bindleup` looks in a terminal. Each stage with work gets a heading
//! and the lines worth reading; the step in progress (upgrading glibc,
//! building kyko) shows on one line that is rewritten. Stages with nothing to
//! do only appear in the closing summary. The whole output, every line of
//! pacman and paru included, goes to `~/.cache/bindle/upgrade-<time>.log`;
//! `--verbose` prints it all as it comes.

use std::fs::File;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;

use bindle_upgrade::run::Ui;
use bindle_upgrade::tidy::{Line, Tidy};
use bindle_upgrade::{StagePlan, Todo, report};

pub struct Printer {
    tidy: Tidy,
    verbose: bool,
    /// The step in progress may be drawn on a line of its own and redrawn.
    live: bool,
    /// That line is on screen now.
    status: bool,
    log: Option<(PathBuf, File)>,
}

impl Printer {
    /// `live`: nothing else writes to this terminal while the run goes on
    /// (no command of the run is given the terminal), so a status line can be redrawn.
    pub fn new(verbose: bool, live: bool) -> Self {
        let live = live && !verbose && std::io::stdout().is_terminal();
        Printer { tidy: Tidy::new(), verbose, live, status: false, log: None }
    }

    /// Start the log file: the run begins.
    pub fn open_log(&mut self) {
        self.log = report::log_file().and_then(|p| File::create(&p).ok().map(|f| (p, f)));
    }

    fn log(&mut self, text: &str) {
        if let Some((_, f)) = &mut self.log {
            let _ = writeln!(f, "{text}");
        }
    }

    /// Take the status line away before anything else is printed.
    fn clear(&mut self) {
        if self.status {
            print!("\r\x1b[2K");
            let _ = std::io::stdout().flush();
            self.status = false;
        }
    }

    /// The step in progress, cut to the terminal's width.
    pub fn now(&mut self, text: &str) {
        if !self.live {
            return;
        }
        let room = width().saturating_sub(7).max(20);
        let mut text: String = text.chars().take(room).collect();
        if text.chars().count() == room {
            text.pop();
            text.push('…');
        }
        print!("\r\x1b[2K    … {text}");
        let _ = std::io::stdout().flush();
        self.status = true;
    }

    /// Lines for the screen and the log.
    pub fn print(&mut self, lines: &[String]) {
        self.clear();
        for l in lines {
            println!("{l}");
            self.log(l);
        }
    }

    /// The log file, as the user would type it.
    pub fn log_path(&self) -> Option<String> {
        let path = self.log.as_ref()?.0.display().to_string();
        let home = std::env::var("HOME").unwrap_or_default();
        Some(match path.strip_prefix(&home) {
            Some(rest) if !home.is_empty() => format!("~{rest}"),
            _ => path,
        })
    }
}

impl Ui for Printer {
    fn stage(&mut self, index: usize, total: usize, plan: &StagePlan) {
        self.clear();
        self.log(&format!("==> [{}/{total}] {}: {}", index + 1, plan.stage.title(), plan.summary));
        // Up to date or left out: the summary at the end says so.
        if !self.verbose && matches!(plan.todo, Todo::Skip(_) | Todo::Nothing) {
            return;
        }
        if self.verbose {
            println!("\n==> [{}/{total}] {}: {}", index + 1, plan.stage.title(), plan.summary);
        } else {
            println!("\n==> {}: {}", plan.stage.title(), plan.summary);
        }
        if !matches!(plan.todo, Todo::Skip(_) | Todo::Nothing) {
            report::details(plan).iter().for_each(|l| println!("{l}"));
        }
        if let Todo::Hold(why) = &plan.todo {
            println!("    held: {why}");
        }
    }

    fn line(&mut self, line: &str) {
        self.log(&format!("    {line}"));
        if self.verbose {
            println!("    │ {line}");
            return;
        }
        match self.tidy.sort(line) {
            Line::Show(text) => {
                self.clear();
                println!("    {text}");
            }
            Line::Status(text) => self.now(&text),
            Line::Hide => {}
        }
    }

    fn ask(&mut self, question: &str, default: bool) -> bool {
        self.clear();
        crate::apply::confirm(question, default)
    }
}

impl Drop for Printer {
    fn drop(&mut self) {
        self.clear();
    }
}

fn width() -> usize {
    // SAFETY: TIOCGWINSZ only fills the winsize it is given.
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    let ok = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) } == 0;
    if ok && ws.ws_col > 0 { usize::from(ws.ws_col) } else { 80 }
}
