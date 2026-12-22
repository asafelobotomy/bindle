//! Bindle's desktop wizard: a Kirigami window over the same catalog, planner
//! and engine as the terminal wizard. On uQ it takes its colours from uQ's
//! theme tokens; elsewhere it follows the desktop's Qt theme.
//!
//! `bindle-gui --upgrade` is the system update window instead (what
//! `bindleup --gui` opens): the same look and parts over bindleup's
//! plan, from `UpgradeMain.qml` and `UpgradeBackend`. `bindle-gui
//! --recovery` is the Recovery window (Roll back, Rebase, Factory Restore:
//! `RecoveryMain.qml` over `RecoveryBackend`).
//!
//! `bindle-gui --screenshots <dir>` renders every screen offscreen into `dir`
//! (with `BINDLE_UQ_TOKENS=<tokens.json>` to pick a uQ theme) and exits.
//!
//! Exit codes, read by `bindle first-login run` (`bindle-cli/src/gui.rs`):
//! 0 a plan was applied, 3 closed without applying, 4 no window could be
//! created (the caller falls back to the terminal wizard).

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQuickStyle, QString, QUrl};

mod app;
mod apply;

const EXIT_APPLIED: i32 = 0;
const EXIT_CLOSED: i32 = 3;
const EXIT_NO_WINDOW: i32 = 4;
mod backend;
mod glyph;
mod model;
mod recovery;
mod recovery_backend;
mod relnotes;
mod theme;
#[allow(dead_code)] // vendored whole; this app uses part of it
#[rustfmt::skip]
mod uq_theme;
mod upgrade;
mod upgrade_backend;

/// The value after `flag` on the command line: `--screenshots <dir>`, and
/// the hidden `--sandbox <dir>` (apply records commands there, as the CLI's).
pub fn arg(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
}

/// A flag with no value (`--upgrade`, `--dry-run`).
pub fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}

const HELP: &str = "Usage: bindle-gui [OPTION]

Bindle's setup window. With no option it opens the first-install wizard.

  --upgrade          the system update window (what `bindleup --gui` opens)
  --recovery         the Recovery window: Roll back, Rebase, Factory Restore
  --dry-run          show what would be done without changing anything
  --screenshots DIR  render every screen into DIR without a display, then exit
  -V, --version      print the version
  -h, --help         print this help
";

/// `--version` and `--help` answer on the terminal, before anything needs a display.
fn answer_version_or_help() {
    for a in std::env::args_os().skip(1) {
        match a.to_str() {
            Some("--version" | "-V") => println!("bindle-gui {}", env!("CARGO_PKG_VERSION")),
            Some("--help" | "-h") => print!("{HELP}"),
            _ => continue,
        }
        std::process::exit(0);
    }
}

fn main() {
    // Bindle's `sudo` for paru, should it ever be pointed at this program:
    // forward the pacman command, never open a window.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "elev-shim") {
        std::process::exit(bindle_run::bridge::shim(&args[1..]));
    }
    answer_version_or_help();
    bindle_core::uq_diag::init("bindle-gui", "warn");
    if arg("--screenshots").is_some() && std::env::var_os("QT_QPA_PLATFORM").is_none() {
        // SAFETY: single-threaded here, before Qt or any other thread starts.
        unsafe { std::env::set_var("QT_QPA_PLATFORM", "offscreen") };
    }
    cxx_qt::init_qml_module!("org.bindle.wizard");

    let mut app = QGuiApplication::new();
    // Plasma provides the native Kirigami style; elsewhere Fusion, which takes
    // its colours from the window's palette (set from uQ's tokens on uQ). Set once the application
    // exists: KDE's platform theme (which uQ uses too) replaces a "Fusion" it finds at start with
    // its Breeze style, whose progress bars animate, and so redraw the window, even while hidden.
    if std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none() {
        let on_kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.split(':').any(|p| p == "KDE"));
        let uq = theme::tokens_path().is_some_and(|p| p.exists());
        let style = if on_kde && !uq { "org.kde.desktop" } else { "Fusion" };
        QQuickStyle::set_style(&QString::from(style));
    }
    app::ffi::bindle_describe_application(env!("CARGO_PKG_VERSION"));
    app::ffi::bindle_set_window_icon(include_bytes!("../../../branding/bindle.svg"));
    // One update window and one Recovery window per session: a second click on uQ's bar icon
    // (or a second `bindleup --gui`) brings the open one forward instead of opening another that
    // could start a second transaction.
    if arg("--screenshots").is_none() {
        let window = if flag("--upgrade") {
            Some("upgrade")
        } else if flag("--recovery") {
            Some("recovery")
        } else {
            None
        };
        if window.is_some_and(app::ffi::bindle_forward_to_running) {
            std::process::exit(EXIT_APPLIED);
        }
    }
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        let main = if flag("--upgrade") {
            "UpgradeMain"
        } else if flag("--recovery") {
            "RecoveryMain"
        } else {
            "Main"
        };
        engine.load(&QUrl::from(&format!("qrc:/qt/qml/org/bindle/wizard/qml/{main}.qml")));
    }
    if !app::ffi::bindle_has_window() {
        tracing::error!("[BINDLE-001] the window couldn't be created (is Kirigami installed?)");
        std::process::exit(EXIT_NO_WINDOW);
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
    let applied = apply::APPLIED.load(std::sync::atomic::Ordering::SeqCst);
    // A screenshot run finishing is success, applied or not.
    // The update window reports its results itself; closing it is no error.
    let shots = arg("--screenshots").is_some() || flag("--upgrade") || flag("--recovery");
    std::process::exit(if applied || shots { EXIT_APPLIED } else { EXIT_CLOSED });
}
