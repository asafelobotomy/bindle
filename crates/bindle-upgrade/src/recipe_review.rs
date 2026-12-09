//! The AUR update review (owner's choice, 2026-12-09: "hold only risky
//! updates"). Before the AUR stage, bindleUP fetches each update's recipe
//! history from the AUR, diffs the recipe of the installed version against
//! the new one and runs the risky-line rules (`recipe_scan`) over the lines
//! the update *adds*. An update whose new lines hit a `Danger` rule is held
//! back (like a partner that isn't ready) and its review saved; everything
//! else updates as before, asking nothing. `bindle review` shows a held
//! update's diff and lets it through.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::compat::Facts;
use crate::parse::Update;
use crate::recipe_scan::{self, Finding, Severity};

/// One recipe's review: what changed between the installed version and the
/// AUR's newest, and what the rules found in the added lines.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Review {
    pub base: String,
    pub names: Vec<String>,
    pub old: String,
    pub new: String,
    /// The AUR commit reviewed; an allowance is for this commit only.
    pub commit: String,
    /// The installed version's commit; None when the AUR's history doesn't
    /// have it, and the whole new recipe was scanned instead.
    pub from: Option<String>,
    pub findings: Vec<Hit>,
    pub diff: String,
}

/// A finding in one file of the recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hit {
    pub file: String,
    pub line: usize,
    pub id: String,
    pub severity: Severity,
    pub text: String,
    pub snippet: String,
}

impl Review {
    pub fn worst(&self) -> Option<Severity> {
        self.findings.iter().map(|h| h.severity).max()
    }
    pub fn risky(&self) -> bool {
        self.worst() == Some(Severity::Danger)
    }
}

/// What the review decided for the plan.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Held: name → why.
    pub flagged: BTreeMap<String, String>,
    /// Said, nothing held (a warning, a review that couldn't run).
    pub notes: Vec<String>,
}

fn state_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .map(|d| d.join("bindle/review"))
}

fn cache_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .map(|d| d.join("bindle/review"))
}

/// Saved reviews, one file per recipe (`~/.local/state/bindle/review/<base>.json`).
pub fn saved() -> Vec<Review> {
    let Some(dir) = state_dir() else { return vec![] };
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<Review> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok())
        .collect();
    out.sort_by(|a, b| a.base.cmp(&b.base));
    out
}

/// The saved review of `name` (a package or its recipe's base).
pub fn find(name: &str) -> Option<Review> {
    saved().into_iter().find(|r| r.base == name || r.names.iter().any(|n| n == name))
}

fn save(r: &Review) {
    let Some(dir) = state_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(json) = serde_json::to_vec_pretty(r) {
        let _ = std::fs::write(dir.join(format!("{}.json", r.base)), json);
    }
}

/// Forget the reviews of recipes with no update waiting any more (updated,
/// or removed), so `bindle review` lists only what is held now.
fn prune(keep: &[String]) {
    let Some(dir) = state_dir() else { return };
    for r in saved().into_iter().filter(|r| !keep.contains(&r.base)) {
        let _ = std::fs::remove_file(dir.join(format!("{}.json", r.base)));
    }
}

fn allowed_path() -> Option<PathBuf> {
    state_dir().map(|d| d.join("allowed.toml"))
}

/// base → the commit you let through.
pub fn allowed() -> BTreeMap<String, String> {
    allowed_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| toml::from_str(&t).ok())
        .unwrap_or_default()
}

/// Let `r`'s update through: this commit of its recipe, not a later one.
pub fn allow(r: &Review) -> std::io::Result<()> {
    let Some(p) = allowed_path() else { return Err(std::io::Error::other("no home folder")) };
    let mut all = allowed();
    all.insert(r.base.clone(), r.commit.clone());
    std::fs::create_dir_all(p.parent().unwrap_or(Path::new(".")))?;
    std::fs::write(p, toml::to_string(&all).map_err(std::io::Error::other)?)
}

/// Review every AUR update (one per recipe), side by side.
pub fn gather(updates: &[Update], facts: &Facts) -> Outcome {
    let mut bases: BTreeMap<String, Vec<&Update>> = BTreeMap::new();
    for u in updates {
        let base = facts.candidates.get(&u.name).and_then(|p| p.base.clone()).unwrap_or_else(|| u.name.clone());
        bases.entry(base).or_default().push(u);
    }
    prune(&bases.keys().cloned().collect::<Vec<_>>());
    let Some(cache) = cache_dir() else { return Outcome::default() };
    let done: Vec<(String, Vec<&Update>, Result<Review, String>)> = std::thread::scope(|s| {
        let jobs: Vec<_> = bases
            .into_iter()
            .map(|(base, us)| {
                let cache = &cache;
                s.spawn(move || {
                    let r = review(cache, &base, &us);
                    (base, us, r)
                })
            })
            .collect();
        jobs.into_iter().filter_map(|j| j.join().ok()).collect()
    });
    decide(done, &allowed(), save)
}

/// The plan's side of it, apart from git and the disk (tested).
pub(crate) fn decide(
    done: Vec<(String, Vec<&Update>, Result<Review, String>)>,
    allowed: &BTreeMap<String, String>,
    save: impl Fn(&Review),
) -> Outcome {
    let mut out = Outcome::default();
    for (base, us, r) in done {
        let r = match r {
            Ok(r) => r,
            Err(why) => {
                out.notes.push(format!("couldn't review {base}'s recipe changes ({why})"));
                continue;
            }
        };
        save(&r);
        let ok = allowed.get(&base).is_some_and(|c| *c == r.commit);
        if r.risky() && !ok {
            let hit = r.findings.iter().find(|h| h.severity == Severity::Danger).expect("risky");
            let why = format!(
                "{base}'s new recipe needs a look: {} ({} line {}: {}); see `bindle review {base}`",
                hit.text.trim_end_matches('.'),
                hit.file,
                hit.line,
                hit.snippet
            );
            for u in us {
                out.flagged.insert(u.name.clone(), why.clone());
            }
        } else if r.risky() {
            out.notes.push(format!("{base}: you let this recipe change through (`bindle review {base}`)"));
        } else if let Some(h) = r.findings.iter().find(|h| h.severity == Severity::Warn && r.from.is_some()) {
            // Only a change is news: a whole-recipe scan's warnings were there before.
            out.notes.push(format!("{base}'s recipe change: {} ({} line {})", h.text, h.file, h.line));
        }
    }
    out
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let o = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("git failed").trim().to_string())
    }
}

/// The AUR's recipe of `base`, fetched into a bare copy under the cache.
fn fetch(cache: &Path, base: &str, url: &str) -> Result<PathBuf, String> {
    if base.is_empty() || base.contains('/') || base.starts_with('.') {
        return Err("odd package name".into());
    }
    let dir = cache.join(format!("{base}.git"));
    if !dir.join("HEAD").is_file() {
        std::fs::create_dir_all(cache).map_err(|e| e.to_string())?;
        let d = dir.to_string_lossy().into_owned();
        git(cache, &["clone", "--quiet", "--bare", url, &d])?;
    } else {
        git(&dir, &["fetch", "--quiet", url, "+master:master"])?;
    }
    Ok(dir)
}

/// `epoch:pkgver-pkgrel` of a .SRCINFO, as pacman prints it.
pub(crate) fn srcinfo_version(text: &str) -> Option<String> {
    let get = |k: &str| {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(k).and_then(|r| r.trim_start().strip_prefix('=')).map(|v| v.trim()))
    };
    let (ver, rel) = (get("pkgver")?, get("pkgrel")?);
    Some(match get("epoch").filter(|e| !e.is_empty() && *e != "0") {
        Some(e) => format!("{e}:{ver}-{rel}"),
        None => format!("{ver}-{rel}"),
    })
}

fn review(cache: &Path, base: &str, us: &[&Update]) -> Result<Review, String> {
    review_from(cache, base, us, &format!("https://aur.archlinux.org/{base}.git"))
}

/// `review`, with the recipe's git repository at `url` (tests use a local one).
pub(crate) fn review_from(cache: &Path, base: &str, us: &[&Update], url: &str) -> Result<Review, String> {
    let dir = fetch(cache, base, url)?;
    let commits = git(&dir, &["log", "--format=%H", "-n", "200", "master", "--", ".SRCINFO"])?;
    let commits: Vec<&str> = commits.lines().collect();
    let head = git(&dir, &["rev-parse", "master"])?.trim().to_string();
    let old = us.first().map(|u| u.old.clone()).unwrap_or_default();
    let new = us.first().map(|u| u.new.clone()).unwrap_or_default();
    let from = commits
        .iter()
        .find(|c| {
            git(&dir, &["show", &format!("{c}:.SRCINFO")]).ok().and_then(|t| srcinfo_version(&t)) == Some(old.clone())
        })
        .map(|c| c.to_string());
    let (diff, findings) = match &from {
        Some(f) => {
            let d = git(&dir, &["diff", "--no-color", "--no-ext-diff", "-U3", f, &head, "--", ".", ":!.SRCINFO"])?;
            let hits = added_hits(&d);
            (d, hits)
        }
        None => {
            // The installed version isn't in the AUR's history: scan all of it.
            let files = git(&dir, &["ls-tree", "--name-only", &head])?;
            let mut hits = vec![];
            for f in files.lines().filter(|f| *f == "PKGBUILD" || f.ends_with(".install")) {
                let t = git(&dir, &["show", &format!("{head}:{f}")])?;
                hits.extend(recipe_scan::scan(&t).into_iter().map(|x| hit(f, x)));
            }
            (String::new(), hits)
        }
    };
    let names = us.iter().map(|u| u.name.clone()).collect();
    Ok(Review { base: base.into(), names, old, new, commit: head, from, findings, diff })
}

fn hit(file: &str, f: Finding) -> Hit {
    Hit { file: file.into(), line: f.line, id: f.id.into(), severity: f.severity, text: f.text, snippet: f.snippet }
}

/// The rules' hits in the lines a unified diff adds, with each line's file
/// and number in the new version.
pub(crate) fn added_hits(diff: &str) -> Vec<Hit> {
    let (mut file, mut line, mut out) = (String::new(), 0usize, vec![]);
    for l in diff.lines() {
        if let Some(f) = l.strip_prefix("+++ ") {
            file = f.strip_prefix("b/").unwrap_or(f).to_string();
        } else if l.starts_with("--- ") || l.starts_with("diff ") || l.starts_with("index ") {
        } else if let Some(h) = l.strip_prefix("@@ ") {
            // @@ -a,b +c,d @@: the new side starts at line c.
            line = h
                .split_whitespace()
                .find_map(|p| p.strip_prefix('+'))
                .and_then(|p| p.split(',').next()?.parse().ok())
                .unwrap_or(1);
        } else if let Some(added) = l.strip_prefix('+') {
            out.extend(recipe_scan::scan_line(line, added).into_iter().map(|f| hit(&file, f)));
            line += 1;
        } else if !l.starts_with('-') && !l.starts_with('\\') {
            line += 1;
        }
    }
    out
}
