//! Source package → prebuilt package: what bindleUP swaps so that an update
//! downloads the release's own build instead of compiling it here.

use std::collections::BTreeMap;

use super::Catalog;

impl Catalog {
    /// Every source package the catalog has a prebuilt package for: a
    /// module's `<name>-bin` whose `<name>` is in its `package_conflicts`,
    /// and the pairs a module names itself (`prebuilt`). It holds for a
    /// package however it got here: a module nobody selected still says
    /// which build of its app Bindle installs.
    pub fn prebuilt(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for m in &self.modules {
            for bin in &m.aur {
                let Some(stem) = bin.strip_suffix("-bin") else { continue };
                if m.package_conflicts.iter().any(|p| p == stem) {
                    out.insert(stem.to_string(), bin.clone());
                }
            }
            out.extend(m.prebuilt.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_pairs_source_packages_with_their_prebuilt_ones() {
        let map = Catalog::arch().unwrap().prebuilt();
        for (from, to) in [
            ("uq", "uq-bin"),
            ("bindle", "bindle-bin"),
            ("kyko", "kyko-bin"),
            ("xzram-gui", "xzram-gui-bin"),
            ("scdr", "scdr-bin"),
            ("scx-devbox", "scx-devbox-bin"),
            ("crum-bs", "crum-bs-bin"),
        ] {
            assert_eq!(map.get(from).map(String::as_str), Some(to), "{from}");
        }
        // A third-party -bin that replaces nothing is no swap.
        assert!(!map.contains_key("brave") && !map.contains_key("paru"));
        assert!(map.iter().all(|(from, to)| from != to && to.ends_with("-bin")));
    }
}
