//! The root helper outlives the Bindle that started it when that Bindle
//! replaces itself mid-run: the new one takes it over, so a run asks for the
//! password once.

use std::path::PathBuf;

use bindle_run::client::{HANDOVER_ENV, HelperClient, Launch};
use bindle_run::protocol::Request;

#[test]
fn a_running_helper_is_handed_to_the_bindle_that_takes_over() {
    let root = std::env::temp_dir().join(format!("bindle-handover-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let launch = Launch { exe: Some(PathBuf::from(env!("CARGO_BIN_EXE_bindle"))), graphical: true };
    let log = "/var/log/bindle/handover.log";
    let mut first = HelperClient::launch(Some(&root), log, &launch).unwrap();
    assert!(!first.adopted());
    first.request(&Request::Log { line: "from the first Bindle".into() }, &mut |_| {}).unwrap();
    let value = first.hand_over().expect("the pipes stay open");

    // Nothing to take over: no variable, or one that names no live helper.
    assert!(HelperClient::adopt().is_none());
    for bad in ["", "1:0:1", "x:y:z", "999999:98:99", "1:2"] {
        // SAFETY: this test binary has one test; nothing else reads the environment meanwhile.
        unsafe { std::env::set_var(HANDOVER_ENV, bad) };
        assert!(HelperClient::adopt().is_none(), "{bad:?}");
        assert!(std::env::var_os(HANDOVER_ENV).is_none(), "taken out of the environment");
    }

    // What the new Bindle finds in its environment after the exec.
    unsafe { std::env::set_var(HANDOVER_ENV, &value) };
    let mut second = HelperClient::adopt().expect("the helper is taken over");
    assert!(second.adopted());
    assert!(std::env::var_os(HANDOVER_ENV).is_none(), "children never see it");
    let mut said = vec![];
    let step = bindle_core::Step::EnableUnits { units: vec!["fstrim.timer".into()] };
    second.request(&Request::Run { step }, &mut |l| said.push(l.to_string())).unwrap();
    assert_eq!(said, ["would run: systemctl enable --now -- fstrim.timer"]);
    second.quit();
    let text = std::fs::read_to_string(root.join("var/log/bindle/handover.log")).unwrap();
    assert!(text.contains("from the first Bindle") && text.contains("goes on with the Bindle that replaced"), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}
