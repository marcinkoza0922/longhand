//! Print Harper's diagnostics for a Markdown file, as the app would show
//! them: handy for tuning `DEFAULT_DISABLED_RULES`.
//!
//! ```sh
//! cargo run -p longhand-core --example check -- path.md
//! cargo run -p longhand-core --example check -- path.md --name "Mara Voss" --disable SpellCheck
//! cargo run -p longhand-core --example check -- path.md --project path/to/novel
//! cargo run -p longhand-core --example check -- --rules
//! ```
//!
//! Options: `--name NAME` (an entity name, repeatable), `--word WORD` (a
//! dictionary word), `--disable RULE`, `--enable RULE`, `--dialect D`,
//! `--project DIR` (use the project's settings and names instead),
//! `--count` (diagnostics per rule only), `--only RULE` (one rule's
//! diagnostics, with context), `--rules` (list Harper's rules, marking
//! those off by default).

use std::time::Instant;

use longhand_core::Project;
use longhand_core::language::{Checker, DEFAULT_DISABLED_RULES};
use longhand_core::manifest::{LanguageSettings, NarrativeTense, StyleSettings};

fn main() {
    let mut args = std::env::args().skip(1);
    let mut path = None;
    let mut names = Vec::new();
    let mut settings = LanguageSettings::default();
    let mut style = StyleSettings::default();
    let mut project = None;
    let mut count = false;
    let mut only = None;
    while let Some(arg) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| fail(&format!("{arg} needs a value")));
        match arg.as_str() {
            "--name" => names.push(value()),
            "--word" => settings.dictionary.push(value()),
            "--disable" => settings.disabled_rules.push(value()),
            "--enable" => settings.enabled_rules.push(value()),
            "--dialect" => settings.dialect = Some(value()),
            "--tense" => {
                style.tense = match value().as_str() {
                    "past" => Some(NarrativeTense::Past),
                    "present" => Some(NarrativeTense::Present),
                    "mixed" => Some(NarrativeTense::Mixed),
                    other => fail(&format!("unknown tense {other} (use past, present or mixed)")),
                };
            }
            "--project" => project = Some(value()),
            "--count" => count = true,
            "--only" => only = Some(value()),
            "--rules" => return list_rules(),
            _ if arg.starts_with("--") => fail(&format!("unknown option {arg}")),
            _ => path = Some(arg),
        }
    }
    let path = path.unwrap_or_else(|| fail("usage: check FILE.md [options]"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| fail(&format!("{path}: {e}")));

    let start = Instant::now();
    let checker = match project {
        Some(dir) => Project::open(dir).unwrap_or_else(|e| fail(&e.to_string())).language_checker(),
        None => Checker::new_with_style(&settings, &style, names.iter().map(String::as_str)),
    };
    let built = start.elapsed();
    for unknown in checker.unknown_settings() {
        eprintln!("warning: unknown setting {unknown}");
    }

    let start = Instant::now();
    let diagnostics = checker.check(&text);
    let first = start.elapsed();
    let start = Instant::now();
    checker.check(&text);
    let second = start.elapsed();

    if count {
        let mut rules = std::collections::BTreeMap::<&str, usize>::new();
        for d in &diagnostics {
            *rules.entry(d.rule.as_str()).or_default() += 1;
        }
        let mut rules: Vec<_> = rules.into_iter().collect();
        rules.sort_by_key(|(rule, n)| (std::cmp::Reverse(*n), *rule));
        for (rule, n) in rules {
            println!("{n:5}  {rule}");
        }
    } else if let Some(rule) = only {
        for d in diagnostics.iter().filter(|d| d.rule == rule) {
            let (line, _) = line_col(&text, d.range.start);
            let before = text.get(..d.range.start).unwrap_or("").chars().rev().take(50).collect::<Vec<_>>();
            let before: String = before.into_iter().rev().collect();
            let after: String = text.get(d.range.end..).unwrap_or("").chars().take(50).collect();
            let quote = text.get(d.range.clone()).unwrap_or("");
            let context = format!("{before}⟦{quote}⟧{after}").replace('\n', " ");
            println!("{line:6}: {context}\n        {}", d.message);
        }
    } else {
        for d in &diagnostics {
            let (line, col) = line_col(&text, d.range.start);
            let fixes: Vec<_> = d.fixes.iter().map(|f| f.label.as_str()).collect();
            println!(
                "{path}:{line}:{col}: {:?} [{}] “{}”: {}{}",
                d.kind,
                d.rule,
                text.get(d.range.clone()).unwrap_or(""),
                d.message,
                if fixes.is_empty() { String::new() } else { format!(" ({})", fixes.join("; ")) }
            );
        }
    }
    eprintln!(
        "{} diagnostics in {} words; checker built in {built:.1?}, checked in {first:.1?} (again: {second:.1?})",
        diagnostics.len(),
        text.split_whitespace().count(),
    );
}

fn list_rules() {
    use harper_core::linting::LintGroup;
    use harper_core::spell::FstDictionary;
    let group = LintGroup::new_curated(FstDictionary::curated(), harper_core::Dialect::American);
    let mut rules: Vec<_> = group.iter_keys().collect();
    rules.sort();
    for rule in rules {
        let state = if DEFAULT_DISABLED_RULES.contains(&rule) {
            "off (Longhand)"
        } else if group.config.is_rule_enabled(rule) {
            "on"
        } else {
            "off (Harper)"
        };
        println!("{rule:40} {state}");
    }
}

fn line_col(text: &str, offset: usize) -> (usize, usize) {
    let before = text.get(..offset).unwrap_or(text);
    let line = before.matches('\n').count() + 1;
    let col = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    (line, col)
}

#[expect(clippy::exit, reason = "nothing is buffered here; the exit code tells scripts it failed")]
fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(2)
}
