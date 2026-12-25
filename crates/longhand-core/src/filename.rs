//! File names the writer types or titles become: which ones a file system
//! takes, and the order lists of files are shown in. A project is copied
//! between systems, so what Windows refuses is refused everywhere.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use crate::{Error, Result};

/// New project folders get a suffix. Existing projects are identified by their manifest.
pub const PROJECT_EXTENSION: &str = "longhand";

/// Keep dots in the title and accept a suffix supplied in a save dialog.
pub fn project_folder(mut path: PathBuf) -> PathBuf {
    if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case(PROJECT_EXTENSION)) {
        path.add_extension(PROJECT_EXTENSION);
    }
    path
}

/// The folder name without the optional project suffix, for naming a copy.
pub fn project_stem(path: &Path) -> &std::ffi::OsStr {
    if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case(PROJECT_EXTENSION)) {
        path.file_stem().unwrap_or_default()
    } else {
        path.file_name().unwrap_or_default()
    }
}

/// The longest name, in characters, and in bytes: file systems commonly
/// allow 255 bytes, and the number of a second file, the extension and what
/// an atomic write adds must fit too. Outside Latin script a character takes
/// 2 to 4 bytes.
const MAX_CHARS: usize = 100;
const MAX_BYTES: usize = 190;

/// Whether no file name may hold `c`.
fn is_refused(c: char) -> bool {
    c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

/// Whether Windows takes `name`, with any extension, for a device.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_lowercase();
    let numbered = stem.strip_prefix("com").or_else(|| stem.strip_prefix("lpt"));
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || numbered.is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()))
}

/// `name`, trimmed, if it can be a file's name (without its extension);
/// otherwise why not.
pub fn check_name(name: &str) -> Result<&str> {
    let name = name.trim();
    let invalid = |why: String| Err(Error::Invalid(why));
    if name.is_empty() {
        return invalid("a name can't be empty".into());
    }
    if let Some(c) = name.chars().find(|c| is_refused(*c)) {
        return invalid(match c.is_control() {
            true => "a file's name can't hold control characters".into(),
            false => format!("a file's name can't hold “{c}”"),
        });
    }
    if name.starts_with('.') || name.ends_with('.') {
        return invalid("a file's name can't start or end with a dot".into());
    }
    if is_device(name) {
        return invalid(format!("“{name}” is a name Windows keeps for itself"));
    }
    if name.chars().count() > MAX_CHARS || name.len() > MAX_BYTES {
        return invalid("that name is too long for a file".into());
    }
    Ok(name)
}

/// A title as a file name: no path separators or characters Windows
/// refuses, no leading dot, not too long; "Untitled" if nothing is left.
pub fn safe_name(title: &str) -> String {
    let replaced: String = title.chars().map(|c| if is_refused(c) { '-' } else { c }).collect();
    let mut name: String = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    name = name.trim_start_matches(['.', ' ']).trim_end_matches(['.', ' ']).to_owned();
    let fits = |(n, (at, c)): &(usize, (usize, char))| *n < MAX_CHARS && at + c.len_utf8() <= MAX_BYTES;
    let cut: String = name.char_indices().enumerate().take_while(fits).map(|(_, (_, c))| c).collect();
    if cut.len() < name.len() {
        name = cut.trim_end_matches(['.', ' ']).to_owned();
    }
    if name.is_empty() {
        return "Untitled".into();
    }
    if is_device(&name) {
        // Before any extension, which wouldn't hide the device's name.
        name = match name.split_once('.') {
            Some((stem, rest)) => format!("{stem}_.{rest}"),
            None => format!("{name}_"),
        };
    }
    name
}

/// Alphabetical order as a reader expects it: ignoring case, and numbers by
/// value ("Draft 2" before "Draft 10").
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    fn digits(text: &str) -> (&str, &str) {
        let end = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
        text.split_at(end)
    }
    let (mut left, mut right) = (a, b);
    loop {
        let ((n, left_rest), (m, right_rest)) = (digits(left), digits(right));
        if !n.is_empty() && !m.is_empty() {
            let (n, m) = (n.trim_start_matches('0'), m.trim_start_matches('0'));
            let order = n.len().cmp(&m.len()).then_with(|| n.cmp(m));
            if order.is_ne() {
                return order;
            }
            (left, right) = (left_rest, right_rest);
            continue;
        }
        let (mut l, mut r) = (left.chars(), right.chars());
        match (l.next(), r.next()) {
            // The same but for case or leading zeros: some fixed order.
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = x.to_lowercase().cmp(y.to_lowercase());
                if order.is_ne() {
                    return order;
                }
            }
        }
        (left, right) = (l.as_str(), r.as_str());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_names_keep_dots_and_only_strip_the_project_suffix() {
        let root = project_folder("Draft 1.2".into());
        assert_eq!(root, Path::new("Draft 1.2.longhand"));
        assert_eq!(project_folder(root.clone()), root);
        assert_eq!(project_stem(&root), "Draft 1.2");
        assert_eq!(project_stem(Path::new("Draft 1.2")), "Draft 1.2");
        assert_eq!(project_folder("A.LONGHAND".into()), Path::new("A.LONGHAND"));
    }

    #[test]
    fn names_a_file_system_refuses() {
        for name in ["", "  ", "a/b", "a\\b", "Why?", "a:b", "tab\there", ".hidden", "end.", "CON", "nul.txt", "Lpt1"] {
            assert!(check_name(name).is_err(), "{name:?}");
        }
        assert!(check_name(&"é".repeat(101)).is_err());
        for name in ["Ideas for act two", "v1.2", "Console", "com10", "Ça va…", "com"] {
            assert_eq!(check_name(name).unwrap(), name);
        }
        assert_eq!(check_name("  Ideas ").unwrap(), "Ideas");
    }

    #[test]
    fn safe_names_pass_the_check() {
        for title in ["a/b: c?", "...", "", "con", "nul.txt", &"語".repeat(300), ". x .", "Tobin"] {
            let name = safe_name(title);
            assert_eq!(check_name(&name).unwrap(), name, "{title:?}");
        }
        assert_eq!(safe_name("Who: the king?"), "Who- the king-");
    }

    #[test]
    fn numbers_sort_by_value() {
        let mut names = ["draft 10", "Draft 2", "apple", "Zebra", "draft 02", "draft", "Draft 2b"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(names, ["apple", "draft", "Draft 2", "draft 02", "Draft 2b", "draft 10", "Zebra"]);
    }
}
