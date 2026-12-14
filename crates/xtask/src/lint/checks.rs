//! The checks of `cargo xtask lint`, each over a [`Repo`] and the
//! [`Allowlist`], each returning the [`Problem`]s it finds.

use std::collections::BTreeSet;

use super::markdown::{self, Mention};
use super::{Allowlist, Problem, Repo, Severity, allow};

/// Most lines an `.rs` file may have.
pub const MAX_RS_LINES: usize = 500;
/// Words a doc should stay under, and the most it may have.
pub const AIM_WORDS: usize = 2_000;
pub const MAX_WORDS: usize = 3_000;

const MANUAL: &str = "crates/longhand/manual/";

pub fn all(repo: &Repo, allow: &Allowlist) -> Vec<Problem> {
    let mut problems = Vec::new();
    problems.extend(rust_files(repo, allow));
    problems.extend(doc_sizes(repo, allow));
    problems.extend(stale_allowances(repo, allow));
    problems.extend(readmes(repo));
    problems.extend(links(repo, allow));
    problems.extend(mentions(repo, allow));
    problems
}

/// Docs the size rule covers: `docs/`, skills and `AGENTS.md`.
pub fn is_doc(path: &str) -> bool {
    path == "AGENTS.md" || (path.ends_with(".md") && (path.starts_with("docs/") || path.starts_with(".claude/skills/")))
}

fn is_manual(path: &str) -> bool {
    path.starts_with(MANUAL) && path.ends_with(".md")
}

fn is_rust(path: &str) -> bool {
    path.starts_with("crates/") && path.ends_with(".rs")
}

/// Markdown whose links are checked: the docs, the manual and the root README.
fn has_checked_links(path: &str) -> bool {
    is_doc(path) || is_manual(path) || path == "README.md"
}

/// `1234` as `1,234`.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `.rs` files: at most 500 lines (unless allowed), and a `//!` doc first.
fn rust_files(repo: &Repo, allow: &Allowlist) -> Vec<Problem> {
    let mut problems = Vec::new();
    for path in repo.files().filter(|p| is_rust(p)) {
        let Some(text) = repo.text(path) else {
            problems.push(Problem::new(Severity::Error, path, 1, "not UTF-8"));
            continue;
        };
        let lines = text.lines().count();
        if lines > MAX_RS_LINES && !allow.allows_size(path) {
            let message = format!("{lines} lines, over {MAX_RS_LINES}: split it along a clean seam");
            problems.push(Problem::new(Severity::Error, path, MAX_RS_LINES + 1, message));
        }
        if !text.lines().find(|l| !l.trim().is_empty()).is_some_and(|l| l.starts_with("//!")) {
            problems.push(Problem::new(
                Severity::Error,
                path,
                1,
                "doesn't start with a `//!` doc saying what it holds",
            ));
        }
    }
    problems
}

/// Docs at most 3,000 words (warning over 2,000); manual chapters over 2,000 as info.
fn doc_sizes(repo: &Repo, allow: &Allowlist) -> Vec<Problem> {
    let mut problems = Vec::new();
    for path in repo.files().filter(|p| is_doc(p) || is_manual(p)) {
        let Some(text) = repo.text(path) else { continue };
        let words = markdown::word_count(&text);
        if words <= AIM_WORDS || allow.exceptions.contains_key(path) {
            continue;
        }
        let (severity, advice) = if is_manual(path) {
            (Severity::Info, "(the manual isn't held to the doc limit)")
        } else if words > MAX_WORDS {
            (Severity::Error, "over 3,000: split it into a directory with a README.md")
        } else {
            (Severity::Warning, "over 2,000: aim lower, or split it")
        };
        problems.push(Problem::new(severity, path, 1, format!("{} words, {advice}", thousands(words))));
    }
    problems
}

/// Allowlist entries that no longer allow anything.
fn stale_allowances(repo: &Repo, allow: &Allowlist) -> Vec<Problem> {
    let mut problems = Vec::new();
    let over = |path: &str| {
        let text = repo.text(path)?;
        Some(if is_rust(path) { text.lines().count() > MAX_RS_LINES } else { markdown::word_count(&text) > MAX_WORDS })
    };
    let paths =
        allow.exceptions.keys().map(|p| (p, "exception")).chain(allow.temporary.iter().map(|p| (p, "temporary")));
    for (path, list) in paths {
        let message = match over(path).filter(|_| repo.is_file(path)) {
            None => format!("`{path}` is on the {list} list but doesn't exist: remove it"),
            Some(false) => format!("`{path}` is on the {list} list but is within its limit now: remove it"),
            Some(true) => continue,
        };
        problems.push(Problem::new(Severity::Error, allow::PATH, 1, message));
    }
    for path in allow.generated.keys().filter(|p| repo.is_file(p)) {
        let message = format!("`{path}` is listed as generated but is in the repository: remove it");
        problems.push(Problem::new(Severity::Error, allow::PATH, 1, message));
    }
    problems
}

/// Every directory under `docs/` has a README.md linking each file and
/// subdirectory in it.
fn readmes(repo: &Repo) -> Vec<Problem> {
    let mut dirs = BTreeSet::new();
    for path in repo.files().filter(|p| p.starts_with("docs/")) {
        let mut dir = parent(path);
        while dir.starts_with("docs") && dirs.insert(dir.to_owned()) {
            dir = parent(dir);
        }
    }
    let mut problems = Vec::new();
    for dir in &dirs {
        let readme = format!("{dir}/README.md");
        let Some(text) = repo.text(&readme).filter(|_| repo.is_file(&readme)) else {
            problems.push(Problem::new(Severity::Error, dir, 1, "directory has no README.md indexing it"));
            continue;
        };
        let linked: BTreeSet<String> = markdown::links(&text)
            .iter()
            .filter_map(|l| resolve(dir, l.target.split('#').next().unwrap_or("")))
            .map(|p| p.strip_suffix("/README.md").unwrap_or(&p).trim_end_matches('/').to_owned())
            .collect();
        let children: BTreeSet<&str> = repo
            .files()
            .filter_map(|p| p.strip_prefix(dir.as_str())?.strip_prefix('/'))
            .map(|rest| rest.split('/').next().unwrap_or(rest))
            .filter(|&child| child != "README.md")
            .collect();
        for child in children {
            if !linked.contains(&format!("{dir}/{child}")) {
                let message = format!("doesn't link `{child}`: give it a line with a one-line summary");
                problems.push(Problem::new(Severity::Error, &readme, 1, message));
            }
        }
    }
    problems
}

/// Relative links in Markdown resolve, anchors included.
fn links(repo: &Repo, allow: &Allowlist) -> Vec<Problem> {
    let mut problems = Vec::new();
    for path in repo.files().filter(|p| has_checked_links(p)) {
        let Some(text) = repo.text(path) else { continue };
        for link in markdown::links(&text) {
            let target = link.target.as_str();
            if target.contains("://") || target.starts_with("mailto:") || target.is_empty() {
                continue;
            }
            let (file, anchor) = match target.split_once('#') {
                Some((file, anchor)) => (file, Some(anchor)),
                None => (target, None),
            };
            let resolved = if file.is_empty() { Some(path.to_owned()) } else { resolve(parent(path), &decode(file)) };
            let problem = match resolved {
                None => Some(format!("link `{target}` leaves the repository")),
                Some(resolved) => missing(repo, allow, &resolved, anchor).map(|why| format!("link `{target}`: {why}")),
            };
            problems.extend(problem.map(|message| Problem::new(Severity::Error, path, link.line, message)));
        }
    }
    problems
}

/// `docs/….md` mentions in code, config and docs resolve, anchors included.
fn mentions(repo: &Repo, allow: &Allowlist) -> Vec<Problem> {
    let mut problems = Vec::new();
    // The lint's own sources are full of example mentions that don't resolve.
    let own = |p: &str| p == "crates/xtask/src/lint.rs" || p.starts_with("crates/xtask/src/lint/");
    let scanned = |p: &&str| !own(p) && (p.ends_with(".rs") || p.ends_with(".toml") || has_checked_links(p));
    for path in repo.files().filter(scanned) {
        let Some(text) = repo.text(path) else { continue };
        let text = if path.ends_with(".md") { markdown::without_fenced_code(&text) } else { text.to_string() };
        for Mention { line, path: target, anchor, new } in markdown::mentions(&text) {
            if new && !repo.is_file(&target) {
                continue;
            }
            if let Some(why) = missing(repo, allow, &target, anchor.as_deref()) {
                let shown = anchor.map_or(target.clone(), |a| format!("{target}#{a}"));
                let message = format!("mentions `{shown}`: {why} (mark a doc still to be written ` (new)`)");
                problems.push(Problem::new(Severity::Error, path, line, message));
            }
        }
    }
    problems
}

/// Why `path` (relative to the root) with `anchor` doesn't resolve, if it doesn't.
fn missing(repo: &Repo, allow: &Allowlist, path: &str, anchor: Option<&str>) -> Option<String> {
    if allow.generated.contains_key(path) {
        return None;
    }
    if !repo.is_file(path) {
        return (!repo.is_dir(path)).then(|| format!("no such file `{path}`"));
    }
    let anchor = anchor.filter(|a| !a.is_empty() && path.ends_with(".md"))?;
    let text = repo.text(path)?;
    let anchors = markdown::anchors(&text);
    (!anchors.iter().any(|a| a == anchor)).then(|| format!("`{path}` has no heading with anchor `#{anchor}`"))
}

/// The directory of a relative path (`""` for the root).
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// `target` relative to `dir`, normalized; `None` if it leaves the root.
fn resolve(dir: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = if target.starts_with('/') { Vec::new() } else { dir.split('/').collect() };
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop().filter(|p| !p.is_empty())?;
            }
            _ => parts.push(part),
        }
    }
    let joined = parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/");
    Some(if target.ends_with('/') && !joined.is_empty() { joined + "/" } else { joined })
}

/// `%20` and other percent escapes in a link target.
fn decode(target: &str) -> String {
    let bytes = target.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%').then(|| target.get(i + 1..i + 3)).flatten();
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(b) => {
                out.push(b);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
#[path = "checks/tests.rs"]
mod tests;
