//! An AUR helper (paru, yay) run as the user while its `sudo pacman …` calls
//! go to a root helper that is already running (see [`crate::bridge`]): it
//! builds and installs without asking for a password of its own, whatever
//! the user's paru.conf names as `Sudo` (sudo, run0, doas). Used by bindleUP's
//! AUR stages and by every apply's AUR steps.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use bindle_core::Step;

use crate::bridge::Bridge;
use crate::client::HelperClient;
use crate::protocol::Request;
use crate::sys;

/// A command this can run: an AUR helper that takes `--sudo`.
pub fn known(argv: &[String]) -> bool {
    argv.first().is_some_and(|p| matches!(p.as_str(), "paru" | "yay"))
}

/// Run `argv` (paru or yay) as the user: on the terminal `tty` when there is
/// one, otherwise line by line through `line`. `exe` is the `bindle` program
/// its `sudo` shim runs.
pub fn run(
    helper: &mut HelperClient,
    exe: &Path,
    argv: &[String],
    tty: Option<&str>,
    line: &mut dyn FnMut(&str),
) -> Result<()> {
    let bridge = Bridge::start(exe)?;
    let shown = sys::shell_words(argv);
    let _ = helper
        .request(&Request::Log { line: format!("(as the user, its pacman calls as root) $ {shown}") }, &mut |_| {});
    let mut child = Command::new(&argv[0]);
    // Nothing pages or waits for a key: the run is unattended.
    child.args(["--sudo", &bridge.shim()]).args(&argv[1..]).envs(bridge.env()).env("PARU_PAGER", "cat");
    child.envs(build_env());
    // Without a terminal (the window, uQ Settings) the helper's output comes line by line,
    // and its pacman calls run through the root helper without one (they carry --noconfirm).
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    if tty.is_none() {
        child.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    }
    let mut child = child.spawn().with_context(|| format!("start `{}`", argv[0]))?;
    let readers: Vec<_> = [
        child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>),
        child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    .map(|stream| {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stream);
            let mut buf = Vec::new();
            while matches!(reader.read_until(b'\n', &mut buf), Ok(n) if n > 0) {
                let _ = tx.send(String::from_utf8_lossy(&buf).trim_end_matches(['\n', '\r']).to_string());
                buf.clear();
            }
        })
    })
    .collect();
    drop(tx);
    let mut cause = Cause::default();
    let status = loop {
        bridge.poll(&mut |pacman| {
            // pacman (as root) ignores Ctrl-C mid-transaction; so does this side.
            sys::ignore_interrupts(true);
            let req = match tty {
                Some(tty) => Request::Interactive { argv: pacman, tty: tty.to_string() },
                None => Request::Run { step: Step::RunAsRoot { module: "bindleup".into(), argv: pacman } },
            };
            let done = helper.request(&req, &mut |l| line(l));
            sys::ignore_interrupts(false);
            done.map(drop)
        });
        while let Ok(l) = rx.try_recv() {
            cause.see(&l);
            line(&l);
        }
        if let Some(s) = child.try_wait()? {
            break s;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    };
    for r in readers {
        let _ = r.join();
    }
    while let Ok(l) = rx.try_recv() {
        cause.see(&l);
        line(&l);
    }
    if !status.success() {
        match cause.get() {
            Some(why) => bail!("`{shown}` failed ({status}): {why}"),
            None => bail!("`{shown}` failed ({status})"),
        }
    }
    Ok(())
}

/// `-jN` for the AUR builds when neither the environment nor makepkg.conf
/// chose: makepkg builds on one core by default.
/// What AUR builds get in their environment: `MAKEFLAGS` ([`parallel_make`])
/// and, with sccache installed, `RUSTC_WRAPPER=sccache`, so a Rust app's
/// crates compiled for one update (or for another of uQ's apps) aren't
/// compiled again for the next. Either is left alone when the user set it.
pub fn build_env() -> Vec<(&'static str, String)> {
    let mut env: Vec<(&'static str, String)> = parallel_make().map(|f| ("MAKEFLAGS", f)).into_iter().collect();
    let set = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
    if !set("RUSTC_WRAPPER") && bindle_core::uq_fs::on_path("sccache") {
        env.push(("RUSTC_WRAPPER", "sccache".into()));
    }
    env
}

pub(crate) fn parallel_make() -> Option<String> {
    if std::env::var_os("MAKEFLAGS").is_some() {
        return None;
    }
    let conf = std::fs::read_to_string("/etc/makepkg.conf").unwrap_or_default();
    if conf.lines().any(|l| l.trim_start().starts_with("MAKEFLAGS=")) {
        return None;
    }
    let n = std::thread::available_parallelism().map_or(1, |n| n.get());
    (n > 1).then(|| format!("-j{n}"))
}

/// Why an AUR helper failed, from its output (only seen without a terminal):
/// makepkg's first `==> ERROR:` (which step of which build), else the
/// helper's last `error:` line.
#[derive(Default)]
struct Cause {
    makepkg: Option<String>,
    helper: Option<String>,
}

impl Cause {
    fn see(&mut self, line: &str) {
        let plain = strip_ansi(line);
        let t = plain.trim();
        if let Some(rest) = t.strip_prefix("==> ERROR:") {
            self.makepkg.get_or_insert_with(|| rest.trim().to_string());
        } else if let Some(rest) = t.strip_prefix("error:") {
            self.helper = Some(rest.trim().to_string());
        }
    }

    fn get(&self) -> Option<String> {
        match (&self.makepkg, &self.helper) {
            (Some(m), Some(h)) => Some(format!("{h} ({m})")),
            (Some(one), None) | (None, Some(one)) => Some(one.clone()),
            (None, None) => None,
        }
    }
}

/// Terminal colour codes (`ESC [ … letter`) out of a line.
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.next() == Some('[') {
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod cause_tests {
    use super::Cause;

    #[test]
    fn names_the_failed_build_step_and_package() {
        let mut c = Cause::default();
        for l in [
            "==> Starting check()...",
            "\u{1b}[1;31m==> ERROR:\u{1b}[0m A failure occurred in check().",
            "    Aborting...",
            "==> ERROR: Makepkg was unable to build kyko.",
            "\u{1b}[1;31merror:\u{1b}[0m packages failed to build: kyko-1.3.2-1",
        ] {
            c.see(l);
        }
        assert_eq!(c.get().as_deref(), Some("packages failed to build: kyko-1.3.2-1 (A failure occurred in check().)"));
    }

    #[test]
    fn nothing_recognised_says_nothing() {
        let mut c = Cause::default();
        c.see("building kyko...");
        assert_eq!(c.get(), None);
    }
}
