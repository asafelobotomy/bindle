//! Prebuilt swaps: an installed source build of an app whose release's own
//! build is on the AUR as `<app>-bin` is swapped for it, so this update and
//! every later one downloads it instead of compiling for minutes. Which
//! packages pair up comes from the catalog (`Catalog::prebuilt`); it holds
//! however the source build got here, in the selection or not.
//!
//! The swap is one pacman transaction: the `-bin` conflicts with and
//! provides its source package, so pacman takes one out as the other goes
//! in, or refuses and changes nothing.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::compat::{Facts, Pkg};
use crate::parse::Update;
use crate::vercmp::vercmp;

/// One installed source build and the prebuilt package that takes its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Swap {
    pub from: String,
    pub to: String,
    /// The AUR recipe `to` is built from (xzram-bin for xzram-gui-bin).
    pub base: String,
    pub old: String,
    pub new: String,
}

/// The swaps this system can make: the source build is installed, the AUR
/// has its prebuilt package, that one stands for it (`provides`) and is not
/// older than what is installed.
pub fn find(
    prebuilt: &BTreeMap<String, String>,
    installed: &BTreeMap<String, Pkg>,
    candidates: &BTreeMap<String, Pkg>,
) -> Vec<Swap> {
    prebuilt
        .iter()
        .filter_map(|(from, to)| {
            let (old, new) = (installed.get(from)?, candidates.get(to)?);
            let stands_in = new.provides.iter().any(|p| &p.name == from);
            (stands_in && !installed.contains_key(to) && vercmp(&new.version, &old.version) != Ordering::Less).then(
                || Swap {
                    from: from.clone(),
                    to: to.clone(),
                    base: new.base.clone().unwrap_or_else(|| to.clone()),
                    old: old.version.clone(),
                    new: new.version.clone(),
                },
            )
        })
        .collect()
}

/// The system as the swaps leave it, for the partner check of the other
/// updates: each prebuilt package installed in its source build's place, and
/// the source builds' own updates gone from the list.
pub fn settled(facts: &Facts, updates: &[Update]) -> (Facts, Vec<Update>) {
    let mut after = facts.clone();
    for s in &facts.swaps {
        after.installed.remove(&s.from);
        if let Some(bin) = facts.candidates.get(&s.to) {
            after.installed.insert(s.to.clone(), bin.clone());
        }
    }
    let rest = updates.iter().filter(|u| !facts.swaps.iter().any(|s| s.from == u.name)).cloned().collect();
    (after, rest)
}

/// "kyko 1.3.5-1 → kyko-bin 1.4.1-1 (prebuilt)".
pub fn shown(s: &Swap) -> String {
    format!("{} {} → {} {} (prebuilt, nothing compiles)", s.from, s.old, s.to, s.new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vercmp::Dep;

    fn pkg(version: &str, provides: &[&str], base: Option<&str>) -> Pkg {
        Pkg {
            version: version.into(),
            provides: provides.iter().filter_map(|p| Dep::parse(p)).collect(),
            base: base.map(String::from),
            ..Default::default()
        }
    }

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn an_installed_source_build_swaps_for_its_prebuilt_package() {
        let prebuilt =
            map(&[("kyko", "kyko-bin"), ("xzram-gui", "xzram-gui-bin"), ("uq", "uq-bin"), ("reelo", "reelo-bin")]);
        let installed: BTreeMap<String, Pkg> = [
            ("kyko", pkg("1.3.5-1", &[], None)),
            ("xzram-gui", pkg("0.7.8-1", &[], None)),
            // Newer here than the AUR's prebuilt one: stays.
            ("reelo", pkg("0.2.0-1", &[], None)),
            ("other", pkg("1-1", &[], None)),
        ]
        .into_iter()
        .map(|(n, p)| (n.to_string(), p))
        .collect();
        let candidates: BTreeMap<String, Pkg> = [
            ("kyko-bin", pkg("1.4.1-1", &["kyko=1.4.1"], Some("kyko-bin"))),
            ("xzram-gui-bin", pkg("0.7.11-1", &["xzram-gui=0.7.11"], Some("xzram-bin"))),
            ("reelo-bin", pkg("0.1.6-1", &["reelo=0.1.6"], Some("reelo-bin"))),
            ("uq-bin", pkg("0.3.64-1", &["uq=0.3.64"], Some("uq-bin"))),
        ]
        .into_iter()
        .map(|(n, p)| (n.to_string(), p))
        .collect();
        let swaps = find(&prebuilt, &installed, &candidates);
        let names: Vec<(&str, &str, &str)> =
            swaps.iter().map(|s| (s.from.as_str(), s.to.as_str(), s.base.as_str())).collect();
        assert_eq!(names, [("kyko", "kyko-bin", "kyko-bin"), ("xzram-gui", "xzram-gui-bin", "xzram-bin")]);
        assert_eq!(shown(&swaps[0]), "kyko 1.3.5-1 → kyko-bin 1.4.1-1 (prebuilt, nothing compiles)");
    }

    #[test]
    fn a_bin_that_does_not_provide_its_source_package_is_no_swap() {
        let prebuilt = map(&[("kyko", "kyko-bin")]);
        let installed = BTreeMap::from([("kyko".to_string(), pkg("1-1", &[], None))]);
        let candidates = BTreeMap::from([("kyko-bin".to_string(), pkg("2-1", &[], None))]);
        assert!(find(&prebuilt, &installed, &candidates).is_empty());
    }

    #[test]
    fn the_other_updates_are_judged_against_the_swapped_system() {
        let mut facts = Facts::default();
        facts.installed.insert("uq".into(), pkg("0.3.57-1", &[], None));
        facts.candidates.insert("uq-bin".into(), pkg("0.3.64-1", &["uq=0.3.64"], Some("uq-bin")));
        facts.swaps = find(&map(&[("uq", "uq-bin")]), &facts.installed, &facts.candidates);
        let up = |n: &str| Update { name: n.into(), old: "1".into(), new: "2".into() };
        let (after, rest) = settled(&facts, &[up("uq"), up("oysterav")]);
        assert!(!after.installed.contains_key("uq"));
        assert_eq!(after.installed["uq-bin"].version, "0.3.64-1");
        assert_eq!(rest, [up("oysterav")]);
    }

    mod in_the_plan {
        use super::*;
        use crate::plan::{Action, Options, Todo, plan};
        use crate::probe::Probe;
        use crate::selfupdate::{Location, SelfState};
        use crate::stage::Stage;

        fn up(n: &str, old: &str, new: &str) -> Update {
            Update { name: n.into(), old: old.into(), new: new.into() }
        }

        /// uq and kyko are source builds with prebuilt packages; oysterav
        /// (no prebuilt one) needs the new uQ.
        fn probe() -> Probe {
            let mut facts = Facts::default();
            facts.installed.insert("uq".into(), pkg("0.3.57-1", &[], None));
            facts.installed.insert("kyko".into(), pkg("1.4.1-1", &[], None));
            facts.installed.insert("oysterav".into(), pkg("0.7.1-1", &[], None));
            facts.candidates.insert("uq-bin".into(), pkg("0.3.64-1", &["uq=0.3.64"], Some("uq-bin")));
            facts.candidates.insert("kyko-bin".into(), pkg("1.4.1-1", &["kyko=1.4.1"], Some("kyko-bin")));
            let mut oyster = pkg("0.12.4-1", &[], Some("oysterav"));
            oyster.depends = vec![Dep::parse("uq>=0.3.60").unwrap()];
            facts.candidates.insert("oysterav".into(), oyster);
            facts.swaps = find(&map(&[("uq", "uq-bin"), ("kyko", "kyko-bin")]), &facts.installed, &facts.candidates);
            Probe {
                aur_helper: Some("paru".into()),
                aur: Ok(vec![up("uq", "0.3.57-1", "0.3.64-1"), up("oysterav", "0.7.1-1", "0.12.4-1")]),
                aur_compat: facts,
                ..Default::default()
            }
        }

        #[test]
        fn source_builds_swap_first_and_the_rest_updates_after() {
            let plans = plan(&probe(), &Options { yes: true, ..Default::default() });
            let pl = plans.iter().find(|pl| pl.stage == Stage::Aur).unwrap();
            let Todo::Run(actions) = &pl.todo else { panic!("{:?}", pl.todo) };
            // kyko has no update, and swaps all the same; uq's source update never compiles.
            let Action::Prebuilt(swaps) = &actions[0] else { panic!("{:?}", actions[0]) };
            assert_eq!(swaps.iter().map(|w| w.to.as_str()).collect::<Vec<_>>(), ["kyko-bin", "uq-bin"]);
            // oysterav isn't held: uq-bin 0.3.64 stands for the uq it needs.
            let run = "paru -Sua --noconfirm --skipreview --useask --mflags --nocheck";
            assert_eq!(actions[1..], [Action::UserElevated(run.split(' ').map(String::from).collect())]);
            assert_eq!(pl.packages, ["kyko-bin", "uq-bin", "oysterav"]);
            assert_eq!(
                pl.summary,
                "1 AUR package to upgrade with paru; 2 source builds switch to the prebuilt package (a download, nothing compiles)"
            );
            assert!(pl.details.contains(&"uq 0.3.57-1 → uq-bin 0.3.64-1 (prebuilt, nothing compiles)".to_string()));
        }

        #[test]
        fn only_swaps_still_run_and_nothing_to_swap_is_up_to_date() {
            let mut p = probe();
            p.aur = Ok(vec![]);
            let plans = plan(&p, &Options::default());
            let pl = plans.iter().find(|pl| pl.stage == Stage::Aur).unwrap();
            assert!(matches!(&pl.todo, Todo::Run(a) if a.len() == 1 && matches!(a[0], Action::Prebuilt(_))));
            p.aur_compat.swaps.clear();
            let plans = plan(&p, &Options::default());
            assert_eq!(plans.iter().find(|pl| pl.stage == Stage::Aur).unwrap().todo, Todo::Nothing);
        }

        #[test]
        fn a_source_build_of_bindle_takes_the_prebuilt_one_first() {
            let mut p = probe();
            p.bindle = SelfState {
                running: "0.1.75".into(),
                latest: None,
                location: Some(Location::Elsewhere("/usr/lib/bindle/bindle".into())),
                just_updated: false,
            };
            p.aur_compat.installed.insert("bindle".into(), pkg("0.1.75-1", &[], None));
            p.aur_compat.candidates.insert("bindle-bin".into(), pkg("0.1.76-1", &["bindle=0.1.76"], None));
            p.aur_compat.swaps =
                find(&map(&[("bindle", "bindle-bin")]), &p.aur_compat.installed, &p.aur_compat.candidates);
            p.aur.as_mut().unwrap().push(up("bindle", "0.1.75-1", "0.1.76-1"));
            let plans = plan(&p, &Options::default());
            let pl = plans.iter().find(|pl| pl.stage == Stage::Bindle).unwrap();
            let Todo::Run(actions) = &pl.todo else { panic!("{:?}", pl.todo) };
            assert!(matches!(&actions[..], [Action::Prebuilt(w)] if w.len() == 1 && w[0].to == "bindle-bin"));
            assert_eq!(pl.packages, ["bindle-bin"]);
        }
    }
}
