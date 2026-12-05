//! The executor's actions: root commands through the helper, user
//! commands, release downloads, Bindle's own update and uQ's setup.

use std::process::Command;

use anyhow::{Context, Result, bail};
use bindle_core::Step;
use bindle_core::uki::Uki;
use bindle_run::protocol::{BindleFile, Request};
use bindle_run::{release, sys};

use super::Exec;
use crate::plan::Action;
use crate::selfupdate::{self, Location};

impl Exec<'_> {
    pub(super) fn action(&mut self, action: &Action) -> Result<()> {
        match action {
            Action::Root(argv) => {
                self.root(Request::Run { step: Step::RunAsRoot { module: "bindleup".into(), argv: argv.clone() } })
            }
            Action::RootTerminal(argv) => {
                let tty = self.opts.tty.clone().context("no terminal to run it on")?;
                // pacman (as root) ignores Ctrl-C mid-transaction; so does this side.
                sys::ignore_interrupts(true);
                let done = self.root(Request::Interactive { argv: argv.clone(), tty });
                sys::ignore_interrupts(false);
                done
            }
            Action::User(argv) => self.user(argv),
            Action::RunSnapshot => {
                self.root(Request::RunSnapshotPre)?;
                self.run_snapshot = true;
                Ok(())
            }
            Action::UserElevated(argv) => {
                let ui = &mut *self.ui;
                self.session.user_elevated(argv, self.opts.tty.as_deref(), &mut |l| ui.line(l))
            }
            Action::AurBuild(names) => {
                let ui = &mut *self.ui;
                bindle_run::aur_native::update(&mut self.session, names, self.opts.tty.is_some(), &mut |l| ui.line(l))
            }
            Action::Prebuilt(swaps) => {
                let pairs: Vec<(String, String)> = swaps.iter().map(|w| (w.to.clone(), w.base.clone())).collect();
                let ui = &mut *self.ui;
                bindle_run::aur_prebuilt::swap(&mut self.session, &pairs, self.opts.tty.is_some(), &mut |l| ui.line(l))
            }
            Action::Each(actions) => actions.iter().try_for_each(|a| self.action(a)),
            Action::Releases(assets) => {
                let fake = self.rehearsal();
                let ui = &mut *self.ui;
                let files = release::install(assets, fake, &mut |l| ui.line(l))?;
                if files.is_empty() { Ok(()) } else { self.root(Request::InstallFiles { paths: files }) }
            }
            Action::Optional { question, default, action } => {
                if self.opts.yes || self.ui.ask(question, *default) {
                    self.action(action)
                } else {
                    Ok(())
                }
            }
            Action::SelfUpdate { tag, location } => self.self_update(tag, location),
            Action::UqSetup => self.uq_setup(),
            Action::WhatsNew => self.whats_new(),
        }
    }

    /// /boot's file names through the root helper, when this run started it.
    pub(super) fn boot_files(&mut self) -> Option<Vec<String>> {
        let helper = self.session.helper()?;
        let mut names = vec![];
        helper.request(&Request::BootFiles, &mut |l| names.push(l.to_string())).ok()?;
        Some(names)
    }

    /// The unified kernel images through the root helper; None when it
    /// couldn't read them.
    pub(super) fn boot_images(&mut self) -> Option<Vec<Uki>> {
        let helper = self.session.helper()?;
        let mut lines = vec![];
        helper.request(&Request::BootImages, &mut |l| lines.push(l.to_string())).ok()?;
        Some(
            lines
                .iter()
                .filter_map(|l| l.split_once('\t'))
                .map(|(path, kernel)| Uki { path: path.into(), kernel: kernel.into() })
                .collect(),
        )
    }

    fn rehearsal(&self) -> bool {
        self.session.rehearsal()
    }

    /// Download and verify the release, then replace this Bindle: the
    /// AppImage in place, the installed one through the helper (which checks
    /// each file's sha256 again on its own copy).
    fn self_update(&mut self, tag: &str, location: &Location) -> Result<()> {
        if self.rehearsal() {
            self.ui.line(&format!(
                "would download Bindle {tag}, check SHA256SUMS's signature (key {}) and each file's sha256",
                selfupdate::SIGNING_FPR
            ));
            return Ok(());
        }
        // The tag came from GitHub's redirect: checked before it names a
        // cache directory (which download clears).
        if !selfupdate::valid_tag(tag) {
            bail!("{tag:?} isn't a release tag; not updating");
        }
        let cache = std::env::var_os("XDG_CACHE_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
            .context("no cache directory")?;
        self.ui.line(&format!("Downloading Bindle {tag} and checking its signature"));
        let running = env!("CARGO_PKG_VERSION");
        let files = selfupdate::download(tag, running, location, &cache.join("bindle/self").join(tag))?;
        match location {
            Location::AppImage(path) => {
                let (file, _, _) = files.first().context("no AppImage in the release")?;
                selfupdate::replace_appimage(file, std::path::Path::new(path))?;
            }
            Location::Installed { .. } => {
                let files = files
                    .into_iter()
                    .map(|(src, dest, sha256)| BindleFile { src: src.display().to_string(), dest, sha256 })
                    .collect();
                self.root(Request::InstallBindle { files })?;
            }
            Location::Elsewhere(path) => bail!("{path} isn't a Bindle this can replace"),
        }
        self.ui.line(&format!("Bindle {tag} is installed; it goes on from here."));
        Ok(())
    }

    /// What's new, applied through this run's root helper: the same
    /// password, no question.
    fn whats_new(&mut self) -> Result<()> {
        if self.rehearsal() {
            self.ui.line("would apply the ticked What's new items (`bindle whats-new --list` shows them)");
            return Ok(());
        }
        let ui = &mut *self.ui;
        self.session.start(&mut |l| ui.line(l))?;
        let log = self.session.log().to_string();
        let helper = self.session.helper().context("the root helper isn't running")?;
        let done = crate::setup::apply(helper, &self.opts.launch, &log, &mut |l| ui.line(l))?;
        for todo in &done.manual {
            self.ui.line(&format!("needs a manual step: {todo}"));
        }
        let applied = match done.items {
            0 => "nothing left to apply".to_string(),
            n => format!("applied {n} What's new item(s)"),
        };
        if !done.waiting.is_empty() {
            // Their AUR package didn't build; what they replace is still there.
            bail!("{applied}; {} wait for the next run (an AUR package didn't build)", done.waiting.join(", "));
        }
        self.ui.line(&applied);
        Ok(())
    }

    /// `uqctl setup --apps --json`: 0 uQ's config is in place, 3 the user's
    /// own hyprland.lua was kept (not a failure; they add uQ's stub).
    fn uq_setup(&mut self) -> Result<()> {
        let argv = ["uqctl", "setup", "--apps", "--json"];
        if self.rehearsal() {
            self.ui.line(&format!("would run: {}", argv.join(" ")));
            return Ok(());
        }
        let out = Command::new(argv[0]).args(&argv[1..]).output().context("start uqctl")?;
        let code = out.status.code().unwrap_or(-1);
        match crate::system::uq_setup(&String::from_utf8_lossy(&out.stdout)) {
            Ok(lines) if code == 0 || code == 3 => {
                lines.iter().for_each(|l| self.ui.line(l));
                if code == 3 {
                    self.ui.line("Your own hyprland.lua was kept: add uQ's lines to it (uqctl setup prints them).");
                }
                Ok(())
            }
            Ok(_) => bail!("uqctl setup failed (exit {code})"),
            Err(e) => bail!("uqctl setup: {e}"),
        }
    }

    pub(super) fn root(&mut self, req: Request) -> Result<()> {
        let ui = &mut *self.ui;
        self.session.root(&req, &mut |l| ui.line(l))
    }

    pub(super) fn user(&mut self, argv: &[String]) -> Result<()> {
        let ui = &mut *self.ui;
        self.session.user(argv, self.opts.tty.is_some(), &mut |l| ui.line(l))
    }
}
