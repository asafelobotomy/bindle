//! `bindle review [PACKAGE]`: the AUR updates bindleUP held because their
//! new recipe lines look risky (`bindle_upgrade::recipe_review`). Without a
//! name it lists them; with one it shows the findings and the recipe diff,
//! and can let that exact recipe through on the next bindleUP run.

use std::io::{BufRead, IsTerminal, Write};

use anyhow::{Result, bail};
use bindle_upgrade::recipe_review::{self, Review};
use bindle_upgrade::recipe_scan::Severity;
use clap::Args;

#[derive(Args, Debug)]
pub struct ReviewArgs {
    /// The package (or its AUR recipe) to show.
    package: Option<String>,
    /// Let this recipe through without asking: the next bindleUP run
    /// updates it. Only this version of the recipe: a later change is
    /// reviewed again.
    #[arg(long, requires = "package")]
    allow: bool,
    /// Print the review(s) as JSON.
    #[arg(long, conflicts_with = "allow")]
    json: bool,
}

pub fn main(a: ReviewArgs) -> Result<()> {
    let allowed = recipe_review::allowed();
    let is_allowed = |r: &Review| allowed.get(&r.base) == Some(&r.commit);
    let Some(name) = a.package else {
        let held: Vec<Review> = recipe_review::saved().into_iter().filter(|r| r.risky() && !is_allowed(r)).collect();
        if a.json {
            println!("{}", serde_json::to_string_pretty(&held)?);
        } else if held.is_empty() {
            println!("Nothing is held for a look at its recipe.");
        } else {
            println!("Held for a look at the recipe (bindle review PACKAGE shows one):");
            for r in &held {
                let why = r.findings.iter().find(|h| h.severity == Severity::Danger).map(|h| h.text.as_str());
                println!("  {} {} → {}: {}", r.base, r.old, r.new, why.unwrap_or(""));
            }
        }
        return Ok(());
    };
    let Some(r) = recipe_review::find(&name) else {
        bail!("bindleUP hasn't reviewed an update of {name} (it reviews AUR updates when it checks for updates)");
    };
    if a.json {
        let mut v = serde_json::to_value(&r)?;
        v["allowed"] = is_allowed(&r).into();
        println!("{}", serde_json::to_string_pretty(&v)?);
        return Ok(());
    }
    show(&r, std::io::stdout().is_terminal());
    if is_allowed(&r) {
        println!("\nYou let this recipe through: bindleUP updates {} on its next run.", r.base);
        return Ok(());
    }
    if !r.risky() {
        println!("\nNothing risky in the new lines: bindleUP doesn't hold this update.");
        return Ok(());
    }
    let yes = a.allow
        || (std::io::stdin().is_terminal() && ask("\nLet this update through on the next bindleUP run? [y/N] ")?);
    if yes {
        recipe_review::allow(&r)?;
        println!("Allowed: bindleUP updates {} on its next run.", r.base);
    } else {
        println!("Still held. To let it through later: bindle review {} --allow", r.base);
    }
    Ok(())
}

fn ask(q: &str) -> Result<bool> {
    print!("{q}");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(matches!(line.trim(), "y" | "Y" | "yes"))
}

fn show(r: &Review, colour: bool) {
    let paint = |code: &str, t: &str| if colour { format!("\x1b[{code}m{t}\x1b[0m") } else { t.to_string() };
    println!("{} {} → {} (AUR recipe {})", r.base, r.old, r.new, short(&r.commit));
    match &r.from {
        Some(f) => println!("Changes since the installed version's recipe ({}):", short(f)),
        None => println!("The installed version isn't in the AUR's history: the whole new recipe was checked."),
    }
    if r.findings.is_empty() {
        println!("  nothing found");
    }
    for h in &r.findings {
        let (code, word) = match h.severity {
            Severity::Danger => ("1;31", "risky"),
            Severity::Warn => ("33", "note"),
            Severity::Info => ("2", "info"),
        };
        println!("  {} {} line {}: {}", paint(code, word), h.file, h.line, h.text);
        println!("      {}", h.snippet);
    }
    if r.diff.is_empty() {
        return;
    }
    println!();
    for l in r.diff.lines() {
        let code = match l.as_bytes().first() {
            _ if l.starts_with("+++") || l.starts_with("---") || l.starts_with("diff ") => "1",
            Some(b'+') => "32",
            Some(b'-') => "31",
            Some(b'@') => "36",
            _ => "",
        };
        println!("{}", if code.is_empty() { l.to_string() } else { paint(code, l) });
    }
}

fn short(c: &str) -> &str {
    c.get(..10).unwrap_or(c)
}
