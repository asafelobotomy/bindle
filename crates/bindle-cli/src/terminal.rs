//! Open a command in a terminal emulator (for autostart, where none exists).

use std::env;
use std::process::Command;

use anyhow::{Result, bail};

#[derive(Clone, Copy)]
enum Style {
    /// `term cmd args…`
    Direct,
    /// `term -- cmd args…`
    Dash,
    /// `term -e cmd args…`
    E,
    /// `term -x cmd args…`
    X,
    /// `wezterm start -- cmd args…`
    Wez,
}

const TERMINALS: &[(&str, Style)] = &[
    ("xdg-terminal-exec", Style::Direct),
    ("kgx", Style::Dash),
    ("ptyxis", Style::Dash),
    ("gnome-terminal", Style::Dash),
    ("konsole", Style::E),
    ("cosmic-term", Style::E),
    ("xfce4-terminal", Style::X),
    ("mate-terminal", Style::X),
    ("qterminal", Style::E),
    ("deepin-terminal", Style::E),
    ("terminology", Style::E),
    ("kyko", Style::E),
    ("alacritty", Style::E),
    ("kitty", Style::Direct),
    ("foot", Style::Direct),
    ("wezterm", Style::Wez),
    ("urxvt", Style::E),
    ("xterm", Style::E),
];

/// Desktop-native terminal first, so autostart opens what the user expects.
/// `desktop` is `XDG_CURRENT_DESKTOP`.
fn preferred(desktop: &str) -> &'static [&'static str] {
    let desktop = desktop.to_lowercase();
    // uQ says "uQ:Hyprland"; kyko is its own terminal.
    if desktop.split(':').any(|d| d == "uq") {
        &["kyko"]
    } else if desktop.contains("gnome") {
        &["kgx", "ptyxis", "gnome-terminal"]
    } else if desktop.contains("kde") {
        &["konsole"]
    } else if desktop.contains("cosmic") {
        &["cosmic-term"]
    } else if desktop.contains("xfce") {
        &["xfce4-terminal"]
    } else if desktop.contains("mate") {
        &["mate-terminal"]
    } else if desktop.contains("lxqt") {
        &["qterminal"]
    } else {
        &[]
    }
}

fn on_path(prog: &str) -> bool {
    bindle_core::uq_fs::on_path(prog)
}

pub fn spawn(argv: &[String]) -> Result<()> {
    let from_env = env::var("TERMINAL").ok();
    let mut order: Vec<&str> = from_env.iter().map(String::as_str).collect();
    order.extend(preferred(&env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()));
    order.extend(TERMINALS.iter().map(|(t, _)| *t));
    for term in order {
        if !on_path(term) {
            continue;
        }
        let style = TERMINALS.iter().find(|(t, _)| *t == term).map_or(Style::E, |(_, s)| *s);
        let mut cmd = Command::new(term);
        // xterm/urxvt default to bitmap fonts without ✓ • ↑↓; ask for a scalable
        // monospace one (Bindle's preset installs DejaVu and Noto).
        match term {
            "xterm" => {
                cmd.args(["-fa", "Monospace", "-fs", "11"]);
            }
            "urxvt" => {
                cmd.args(["-fn", "xft:Monospace:size=11"]);
            }
            _ => {}
        }
        match style {
            Style::Direct => {}
            Style::Dash => {
                cmd.arg("--");
            }
            Style::E => {
                cmd.arg("-e");
            }
            Style::X => {
                cmd.arg("-x");
            }
            Style::Wez => {
                cmd.args(["start", "--"]);
            }
        }
        if cmd.args(argv).spawn().is_ok() {
            return Ok(());
        }
    }
    bail!("no terminal emulator found; run `bindle` from a terminal")
}

/// `bindle in-terminal …`: Bindle with `args` in a new terminal. On failure:
/// try again, or a shell to fix the cause (a fresh desktop may have no other
/// terminal), or close. Arguments travel as "$@", never through the script.
pub fn retrying(args: Vec<String>) -> anyhow::Result<()> {
    let exe = bindle_run::own_exe::own_exe()?.to_string_lossy().into_owned();
    let script = r#"until "$0" "$@"; do
  printf '\nEnter: try again   s: open a shell (exit comes back)   q: close  > '
  read -r a || exit 1
  case "$a" in q|Q) exit 1 ;; s|S) "${SHELL:-/bin/bash}" ;; esac
done
echo; printf 'Press Enter to close. '; read -r _"#;
    let mut argv = vec!["sh".to_string(), "-c".into(), script.into(), exe];
    argv.extend(args);
    spawn(&argv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uq_opens_kyko_first() {
        assert_eq!(preferred("uQ:Hyprland"), ["kyko"]);
        assert_eq!(preferred("KDE"), ["konsole"]);
        assert!(preferred("Hyprland").is_empty());
    }

    #[test]
    fn every_preferred_terminal_has_a_style() {
        for desktop in ["uQ", "GNOME", "KDE", "COSMIC", "XFCE", "MATE", "LXQt"] {
            for term in preferred(desktop) {
                assert!(TERMINALS.iter().any(|(t, _)| t == term), "{term} is not in TERMINALS");
            }
        }
    }
}
