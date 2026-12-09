//! When a module's root commands and units run: before or after the AUR.

use super::{Catalog, Module};

impl Module {
    /// Its root commands and units wait for the AUR and release installs: it
    /// installs late itself, or needs a module that does (`webrtc-privacy`
    /// runs oysterAV's helper, which the `oysterav` module builds).
    pub fn waits_for_aur(&self, catalog: &Catalog) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        let mut todo = vec![self];
        while let Some(m) = todo.pop() {
            if m.installs_late() {
                return true;
            }
            todo.extend(m.requires.iter().filter(|r| seen.insert(r.as_str())).filter_map(|r| catalog.module(r)));
        }
        false
    }
}
