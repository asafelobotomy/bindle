//! apt's and dnf's output inside uQ's container boxes (`bindaru box upgrade`, the Container
//! apps stage): the same Show / Status / Hide as pacman's.

use super::Line;

/// apt's and dnf's steps that say nothing a reader needs.
const STEPS: &[&str] = &[
    "Hit:",
    "Get:",
    "Ign:",
    "Reading package lists",
    "Building dependency tree",
    "Reading state information",
    "Calculating upgrade",
    "Need to get ",
    "After this operation",
    "Fetched ",
    "(Reading database",
    "Preparing to unpack ",
    "Processing triggers for ",
    "debconf: ",
    "distrobox: Installing basic packages",
    "Updating and loading repositories",
    "Repositories loaded",
    "Transaction Summary",
    "Total size of inbound packages",
    "After this operation,",
    "Running transaction",
    "Complete!",
    "Nothing to do.",
];

/// What a box says while it works: (its words, ours).
const NOW: &[(&str, &str)] = &[("Unpacking ", "unpacking "), ("Setting up ", "setting up ")];

/// The start of apt's list of package names (one or more indented lines of names).
pub(super) fn list_head(t: &str) -> bool {
    t.starts_with("The following ") && t.ends_with(':')
}

/// apt's count line ends its list.
pub(super) fn list_end(t: &str) -> bool {
    t.contains(" upgraded, ") && t.contains(" newly installed")
}

/// How to show a box's line, when it is one of apt's or dnf's.
pub(super) fn sort(t: &str) -> Option<Line> {
    if t.starts_with(" Upgrading ") || t.starts_with("Upgrading uq-") {
        // distrobox upgrade's own header: the stage's title says it.
        return Some(Line::Hide);
    }
    if STEPS.iter().any(|s| t.starts_with(s)) || list_end(t) {
        return Some(Line::Hide);
    }
    NOW.iter().find_map(|(head, say)| {
        let rest = t.strip_prefix(head)?;
        // "tar (1.35+dfsg-3ubuntu0.5) over (…) ..." → "tar"
        let name = rest.split_whitespace().next()?;
        Some(Line::Status(format!("{say}{name}")))
    })
}
