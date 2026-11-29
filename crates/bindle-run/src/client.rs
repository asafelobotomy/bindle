//! Starts the root helper and talks to it.

use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::protocol::{Event, Request, VERSION};

pub struct HelperClient {
    proc: Proc,
    stdin: fs::File,
    stdout: BufReader<fs::File>,
    private_copy: Option<PathBuf>,
    /// Taken over from the Bindle this one replaced mid-run: it may be an
    /// older version that doesn't know every request.
    adopted: bool,
}

/// The helper's process: started here, or by the Bindle this one replaced
/// (the same process id, so still this process's child).
enum Proc {
    Child(Child),
    Adopted(libc::pid_t),
}

impl Proc {
    fn wait(&mut self) {
        match self {
            Proc::Child(c) => {
                let _ = c.wait();
            }
            // SAFETY: waitpid on a pid with a null status pointer has no memory preconditions.
            Proc::Adopted(pid) => unsafe {
                libc::waitpid(*pid, std::ptr::null_mut(), 0);
            },
        }
    }

    fn pid(&self) -> libc::pid_t {
        match self {
            Proc::Child(c) => c.id() as libc::pid_t,
            Proc::Adopted(pid) => *pid,
        }
    }
}

/// A running helper handed to the Bindle that replaces this one mid-run
/// (`pid:stdin fd:stdout fd`), so the run asks for the password once.
pub const HANDOVER_ENV: &str = "BINDLE_HELPER_HANDOVER";

fn set_cloexec(fd: i32, on: bool) -> bool {
    // SAFETY: fcntl on a file descriptor number; a bad one only returns an error.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFD);
        flags >= 0
            && libc::fcntl(fd, libc::F_SETFD, if on { flags | libc::FD_CLOEXEC } else { flags & !libc::FD_CLOEXEC })
                == 0
    }
}

fn is_pipe(fd: i32) -> bool {
    // SAFETY: fstat fills a zeroed stat for a descriptor number; a bad one returns an error.
    unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        libc::fstat(fd, &mut st) == 0 && (st.st_mode & libc::S_IFMT) == libc::S_IFIFO
    }
}

fn on_path(prog: &str) -> bool {
    env::var_os("PATH").is_some_and(|p| env::split_paths(&p).any(|d| d.join(prog).is_file()))
}

/// Root can't read files inside a user's FUSE mount, so an AppImage's binary
/// is copied to a private, root-readable directory first.
fn helper_binary() -> Result<(PathBuf, Option<PathBuf>)> {
    let exe = env::current_exe().context("locate own executable")?;
    if env::var_os("APPIMAGE").is_none() {
        return Ok((exe, None));
    }
    // A directory only this user can create in: never a guessable path in /tmp.
    let base = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache/bindle")))
        .context("neither XDG_RUNTIME_DIR nor HOME is set")?;
    fs::create_dir_all(&base)?;
    let dir = base.join(format!("bindle-helper-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::DirBuilder::new().mode(0o700).create(&dir).with_context(|| format!("create {}", dir.display()))?;
    let copy = dir.join("bindle");
    fs::copy(&exe, &copy).context("copy helper out of the AppImage")?;
    fs::set_permissions(&copy, fs::Permissions::from_mode(0o700))?;
    Ok((copy, Some(dir)))
}

/// How to start the root helper.
#[derive(Debug, Clone, Default)]
pub struct Launch {
    /// The `bindle` binary to run as `bindle helper`; by default this program.
    pub exe: Option<PathBuf>,
    /// A desktop window, not a terminal: report pkexec's own errors (no
    /// agent, dismissed) instead of letting them reach a terminal.
    pub graphical: bool,
}

/// How the helper gets root.
#[derive(Debug, PartialEq, Eq)]
enum Elevation {
    /// Every approval: polkit's password dialog, or its text prompt on a console.
    Pkexec,
    /// Installing from the live ISO into the new system (arch-chroot): no
    /// polkit runs there and nobody is asked; the install granted
    /// passwordless sudo for that run only and says so in [`GRANTED_SUDO`].
    GrantedSudo,
}

/// Set (to `1`) only by `bindle install-target` for the apply it runs in the
/// new system. Never enough on its own: sudo must also already let this
/// user in without a password (`sudo -n true`), so it can't grant anything.
pub const GRANTED_SUDO: &str = "BINDLE_GRANTED_SUDO";

/// `marked`: [`GRANTED_SUDO`] is set; `granted_sudo` checks sudo (only asked then).
fn elevation(marked: bool, has_pkexec: bool, granted_sudo: &dyn Fn() -> bool) -> Result<Elevation> {
    if marked && granted_sudo() {
        Ok(Elevation::GrantedSudo)
    } else if has_pkexec {
        Ok(Elevation::Pkexec)
    } else {
        bail!("Bindle asks for administrator rights through polkit, but pkexec isn't installed (pacman -S polkit)")
    }
}

/// pkexec found no polkit agent to ask for the password (some window
/// managers before Bindle installs one).
pub const NO_AGENT: &str = "no polkit authentication agent is running";

impl HelperClient {
    pub fn start(sandbox: Option<&Path>, log: &str) -> Result<Self> {
        Self::launch(sandbox, log, &Launch::default())
    }

    pub fn launch(sandbox: Option<&Path>, log: &str, how: &Launch) -> Result<Self> {
        let (exe, private_copy) = match &how.exe {
            Some(exe) => (exe.clone(), None),
            None => helper_binary()?,
        };
        let mut cmd = match sandbox {
            Some(root) => {
                let mut c = Command::new(&exe);
                c.args(["helper", "--fake-commands", "--root"]).arg(root);
                c
            }
            None => {
                let marked = env::var_os(GRANTED_SUDO).is_some_and(|v| v == "1");
                let mut c = match elevation(marked, on_path("pkexec"), &|| {
                    on_path("sudo")
                        && Command::new("sudo")
                            .args(["-n", "true"])
                            .stdin(Stdio::null())
                            .stderr(Stdio::null())
                            .status()
                            .is_ok_and(|s| s.success())
                })? {
                    Elevation::Pkexec => {
                        if !how.graphical {
                            println!("Bindle needs administrator rights for system changes.");
                            if crate::tty::own_tty().is_some() {
                                println!("When the password dialog opens, type it there, not here.");
                            }
                        }
                        Command::new("pkexec")
                    }
                    Elevation::GrantedSudo => {
                        let mut c = Command::new("sudo");
                        c.arg("-n");
                        c
                    }
                };
                c.arg(&exe).arg("helper");
                c
            }
        };
        // Until the helper answers, what's typed into this terminal is neither shown nor kept:
        // a password typed here instead of in the dialog would otherwise reach the shell.
        let _hidden = (!how.graphical && sandbox.is_none()).then(crate::tty::HiddenInput::stdin);
        let stderr = if how.graphical { Stdio::piped() } else { Stdio::inherit() };
        cmd.args(["--log", log]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(stderr);
        let mut child = cmd.spawn().context("start the Bindle helper")?;
        // Keep what pkexec says (no agent, dismissed), drained so it can't block.
        let errors = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let mut reader = None;
        if let Some(err) = child.stderr.take() {
            let errors = errors.clone();
            reader = Some(std::thread::spawn(move || {
                for line in BufReader::new(err).lines().map_while(Result::ok) {
                    let mut e = errors.lock().unwrap_or_else(|p| p.into_inner());
                    if e.len() < 4096 {
                        e.push_str(&line);
                        e.push('\n');
                    }
                }
            }));
        }
        let stdin = fs::File::from(OwnedFd::from(child.stdin.take().context("helper stdin")?));
        let stdout = BufReader::new(fs::File::from(OwnedFd::from(child.stdout.take().context("helper stdout")?)));
        let mut client = Self { proc: Proc::Child(child), stdin, stdout, private_copy, adopted: false };
        let greeting = client.next_event().map_err(|e| {
            // The pipe closed: pkexec refused or found no agent. Its message
            // arrives on stderr just before it exits.
            client.proc.wait();
            if let Some(r) = reader.take() {
                let _ = r.join(); // stderr closed with the process: read it all
            }
            let said = errors.lock().map(|e| e.trim().to_string()).unwrap_or_default();
            if said.contains("authentication agent") {
                anyhow::anyhow!(NO_AGENT)
            } else if said.is_empty() {
                e
            } else {
                anyhow::anyhow!("{said}")
            }
        })?;
        match greeting {
            Event::Hello { version } if version == VERSION => Ok(client),
            Event::Hello { version } => bail!("helper version {version} does not match {VERSION}"),
            other => bail!("unexpected helper greeting: {other:?}"),
        }
    }

    fn next_event(&mut self) -> Result<Event> {
        let mut line = String::new();
        if self.stdout.read_line(&mut line)? == 0 {
            bail!("the helper exited unexpectedly (authentication cancelled?)");
        }
        serde_json::from_str(&line).with_context(|| format!("bad helper event: {line}"))
    }

    /// Send a request; stream output lines to `on_output` until it finishes.
    pub fn request(&mut self, req: &Request, on_output: &mut dyn FnMut(&str)) -> Result<Option<String>> {
        if matches!(req, Request::Interactive { .. }) {
            // Keys typed during the unattended part must not answer pacman's questions.
            crate::tty::discard_typeahead();
        }
        writeln!(self.stdin, "{}", serde_json::to_string(req)?)?;
        self.stdin.flush()?;
        loop {
            match self.next_event()? {
                Event::Output { line } => on_output(&line),
                Event::Done => return Ok(None),
                Event::Snapshot { id } => return Ok(Some(id)),
                Event::Failed { error } => bail!(error),
                Event::Hello { .. } => {}
            }
        }
    }

    pub fn quit(mut self) {
        let _ = writeln!(self.stdin, "{}", serde_json::to_string(&Request::Quit).unwrap_or_default());
        self.proc.wait();
    }

    /// Keep the helper running for the Bindle this process is about to
    /// become (`exec`): the value to give it as [`HANDOVER_ENV`]. None when
    /// the pipes can't be kept open; the helper is then told to quit.
    pub fn hand_over(self) -> Option<String> {
        let (i, o) = (self.stdin.as_raw_fd(), self.stdout.get_ref().as_raw_fd());
        if !self.stdout.buffer().is_empty() || !set_cloexec(i, false) || !set_cloexec(o, false) {
            self.quit();
            return None;
        }
        let value = format!("{}:{i}:{o}", self.proc.pid());
        // The pipes stay open across exec; nothing here may close them.
        std::mem::forget(self);
        Some(value)
    }

    /// The helper the Bindle before this one left running ([`HANDOVER_ENV`]),
    /// if it answers. The variable is taken out of the environment either way.
    pub fn adopt() -> Option<Self> {
        let value = env::var(HANDOVER_ENV).ok()?;
        // SAFETY: called at the start of a run, before this process starts threads that read the environment.
        unsafe { env::remove_var(HANDOVER_ENV) };
        let mut parts = value.split(':').map(str::parse::<i32>);
        let (Some(Ok(pid)), Some(Ok(i)), Some(Ok(o)), None) = (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return None;
        };
        // SAFETY: waitpid with WNOHANG and a null status only asks whether `pid` is a live child.
        let alive = pid > 1 && unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) } == 0;
        if !alive
            || i < 3
            || o < 3
            || i == o
            || !is_pipe(i)
            || !is_pipe(o)
            || !set_cloexec(i, true)
            || !set_cloexec(o, true)
        {
            return None;
        }
        // SAFETY: both are open pipe ends this process inherited for this purpose and owns from here on.
        let (stdin, stdout) = unsafe { (fs::File::from_raw_fd(i), fs::File::from_raw_fd(o)) };
        let mut client =
            Self { proc: Proc::Adopted(pid), stdin, stdout: BufReader::new(stdout), private_copy: None, adopted: true };
        let line = "the run goes on with the Bindle that replaced the one that started it".to_string();
        match client.request(&Request::Log { line }, &mut |_| {}) {
            Ok(_) => Some(client),
            Err(_) => {
                client.quit();
                None
            }
        }
    }

    /// Taken over from an earlier Bindle ([`HelperClient::adopt`]).
    pub fn adopted(&self) -> bool {
        self.adopted
    }
}

impl Drop for HelperClient {
    fn drop(&mut self) {
        if let Some(dir) = self.private_copy.take() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approvals_go_through_polkit() {
        assert_eq!(
            elevation(false, true, &|| true).unwrap(),
            Elevation::Pkexec,
            "sudo is never used without install-target's marker, even when it would work"
        );
        assert!(elevation(false, false, &|| true).unwrap_err().to_string().contains("pkexec"));
        assert_eq!(elevation(true, true, &|| true).unwrap(), Elevation::GrantedSudo);
        assert_eq!(elevation(true, false, &|| true).unwrap(), Elevation::GrantedSudo, "no polkit in the chroot");
        // The marker alone grants nothing: sudo must already let this user in.
        assert_eq!(elevation(true, true, &|| false).unwrap(), Elevation::Pkexec);
        let asked = std::cell::Cell::new(false);
        let _ = elevation(false, true, &|| {
            asked.set(true);
            true
        });
        assert!(!asked.get(), "sudo isn't even tried without the marker");
    }
}
