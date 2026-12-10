//! A written system file takes effect now, not only at the next start.
//!
//! Bindle's drop-ins (sysctl, udev rules, systemd units, `w` lines of tmpfiles) used to wait for a
//! restart, so bindleUP's "Changed since it was set up" and a module added later did nothing
//! until then. After each write the helper runs the one command that loads that kind of file.
//! A failure is only reported: the file is written and the next start applies it anyway.

use super::Helper;

/// The command that loads `path` (written with `content`), or `None` for files read when used.
pub(super) fn activation(path: &str, content: &str) -> Option<Vec<String>> {
    let argv: &[&str] = if under(path, "/etc/sysctl.d/") && path.ends_with(".conf") {
        &["sysctl", "-q", "-p", path]
    } else if under(path, "/etc/udev/rules.d/") && path.ends_with(".rules") {
        &["udevadm", "control", "--reload"]
    } else if under(path, "/etc/systemd/system/") || under(path, "/etc/systemd/system.conf.d/") {
        &["systemctl", "daemon-reload"]
    } else if under(path, "/etc/tmpfiles.d/") && path.ends_with(".conf") && only_writes(content) {
        // Only kernel knobs (`w`): links and directories (private DNS's resolv.conf link) wait for
        // their module's own command, which runs once the service they point at is up.
        &["systemd-tmpfiles", "--create", path]
    } else {
        return None;
    };
    Some(argv.iter().map(|s| s.to_string()).collect())
}

fn under(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir).is_some_and(|rest| !rest.is_empty())
}

/// Every line that isn't a comment is a tmpfiles `w` (write to an existing file) line.
fn only_writes(content: &str) -> bool {
    let mut lines = content.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).peekable();
    lines.peek().is_some() && lines.all(|l| l.starts_with("w ") || l.starts_with("w-") || l.starts_with("w+"))
}

impl Helper {
    /// Load a file just written; never fails the step.
    pub(super) fn activate(&mut self, path: &str, content: &str) {
        let Some(argv) = activation(path, content) else { return };
        // A new system from the ISO has no running kernel settings or systemd of its own yet.
        if crate::sys::in_chroot() {
            return;
        }
        if let Err(e) = self.cmd_owned(&argv) {
            self.output(&format!("{path} takes effect at the next start ({e:#})"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::activation;

    fn first(path: &str, content: &str) -> Option<String> {
        activation(path, content).map(|a| a[0].clone())
    }

    #[test]
    fn each_kind_of_file_has_its_loader() {
        assert_eq!(
            activation("/etc/sysctl.d/60-bindle-hardening.conf", "x = 1").unwrap(),
            ["sysctl", "-q", "-p", "/etc/sysctl.d/60-bindle-hardening.conf"]
        );
        assert_eq!(first("/etc/udev/rules.d/60-bindle-ioschedulers.rules", "").as_deref(), Some("udevadm"));
        assert_eq!(first("/etc/systemd/system/earlyoom.service.d/50-bindle.conf", "").as_deref(), Some("systemctl"));
        assert_eq!(first("/etc/systemd/system.conf.d/10-bindle-timeout.conf", "").as_deref(), Some("systemctl"));
        let knob = "# Managed by Bindle\nw- /sys/kernel/mm/lru_gen/min_ttl_ms - - - - 1000\n";
        assert_eq!(first("/etc/tmpfiles.d/bindle-mglru.conf", knob).as_deref(), Some("systemd-tmpfiles"));
    }

    #[test]
    fn links_user_units_and_other_files_wait() {
        let link = "# Managed by Bindle\nL+ /etc/resolv.conf - - - - ../run/systemd/resolve/stub-resolv.conf\n";
        assert_eq!(activation("/etc/tmpfiles.d/50-bindle-resolv.conf", link), None);
        assert_eq!(activation("/etc/tmpfiles.d/empty.conf", "# Managed by Bindle\n"), None);
        assert_eq!(activation("/etc/systemd/user/bindle-idle.service", ""), None);
        assert_eq!(activation("/etc/sysctl.d/", ""), None);
        assert_eq!(activation("/etc/NetworkManager/conf.d/40-bindle-network.conf", ""), None);
        assert_eq!(activation("/etc/sysctl.d.evil/x.conf", ""), None);
    }
}
