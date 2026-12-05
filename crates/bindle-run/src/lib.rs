//! Bindle's apply engine, shared by the terminal and desktop frontends: the
//! orchestrator ([`apply`]), the root helper and its JSON protocol, snapshots,
//! release downloads, AUR builds, selection files, and the text every frontend
//! shows ([`present`]).

pub mod apply;
mod aur;
pub mod aur_native;
pub mod aur_prebuilt;
pub mod bridge;
pub mod client;
pub mod elevated;
pub mod helper;
pub mod net;
pub mod own_exe;
pub mod pacman_check;
pub mod present;
pub mod protocol;
pub mod record;
pub mod release;
pub mod relnotes;
pub mod selection;
pub mod self_install;
pub mod session;
pub mod snapshot;
pub mod sys;
pub mod tty;
mod user;
pub use user::AurLeftOut;
pub mod whatsnew;
pub mod whatsnew_state;
