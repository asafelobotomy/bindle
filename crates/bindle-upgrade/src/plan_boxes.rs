//! The Container apps stage: .deb and .rpm apps bindaru installed in uQ's Distrobox boxes,
//! updated as the user (rootless boxes), with the vendors' own update sources inside.

use super::*;

pub(super) fn boxes(p: &Probe) -> StagePlan {
    let s = Stage::Boxes;
    match &p.boxes {
        None => StagePlan::new(s, Todo::Skip("no container apps".into()), "no container apps"),
        Some(Err(e)) => StagePlan::new(s, Todo::Report, format!("couldn't check ({e})")),
        Some(Ok(l)) if l.is_empty() => StagePlan::new(s, Todo::Nothing, "up to date"),
        Some(Ok(l)) => {
            let run = Todo::Run(vec![Action::User(["bindaru", "box", "upgrade"].map(String::from).to_vec())]);
            let n = l.len();
            StagePlan::new(s, run, format!("{n} {} to update", if n == 1 { "package" } else { "packages" }))
                .details(l.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_update_as_the_user_only_when_something_is_new() {
        let p = Probe { boxes: Some(Ok(vec!["tar → 1.35 (uq-ubuntu)".into()])), ..Default::default() };
        let pl = boxes(&p);
        assert_eq!(pl.todo, Todo::Run(vec![Action::User(vec!["bindaru".into(), "box".into(), "upgrade".into()])]));
        assert_eq!(pl.summary, "1 package to update");
        assert_eq!(boxes(&Probe { boxes: Some(Ok(vec![])), ..Default::default() }).todo, Todo::Nothing);
        assert!(matches!(boxes(&Probe::default()).todo, Todo::Skip(_)));
        assert_eq!(boxes(&Probe { boxes: Some(Err("x".into())), ..Default::default() }).todo, Todo::Report);
    }

    #[test]
    fn bindaru_says_which_boxes_exist() {
        let none = r#"{"boxes":[],"updates":[]}"#;
        assert_eq!(crate::parse::box_updates(none).unwrap(), None);
        let one = r#"{"boxes":["uq-ubuntu"],"updates":[{"box":"uq-ubuntu","package":"tar","version":"1.35"}]}"#;
        assert_eq!(crate::parse::box_updates(one).unwrap(), Some(vec!["tar → 1.35 (uq-ubuntu)".to_string()]));
        assert!(crate::parse::box_updates("oops").is_err());
        assert!(crate::parse::old_bindaru(
            "error: unrecognized subcommand 'box'\n\nUsage: bindaru [OPTIONS] <COMMAND>"
        ));
        assert!(!crate::parse::old_bindaru("Error: podman: permission denied"));
    }
}
