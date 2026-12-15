//! Every target on its seeds and its regressions, on the stable toolchain.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::*;

fn here(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// The names of the files (without extension) or folders in `dir`.
fn names(dir: &Path) -> BTreeSet<String> {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    entries.map(|e| e.unwrap().path().file_stem().unwrap().to_string_lossy().into_owned()).collect()
}

/// Run `target` on its seeds, then on each input that once broke it.
fn replay(name: &str) {
    let target = target(name).unwrap();
    for seed in (target.seeds)() {
        (target.run)(&seed);
    }
    let dir = here("regressions").join(name);
    let Ok(inputs) = fs::read_dir(&dir) else { return };
    for input in inputs {
        let path = input.unwrap().path();
        eprintln!("{}", path.display());
        (target.run)(&fs::read(&path).unwrap());
    }
}

macro_rules! replays {
    ($($name:ident)*) => {
        $(#[test] fn $name() { replay(stringify!($name)); })*

        #[test]
        fn every_target_is_replayed_and_has_a_binary() {
            let targets: BTreeSet<String> = TARGETS.iter().map(|t| t.name.to_owned()).collect();
            assert_eq!(targets, [$(stringify!($name)),*].map(str::to_owned).into());
            assert_eq!(targets, names(&here("../../fuzz/fuzz_targets")));
            let manifest: toml::Table = fs::read_to_string(here("../../fuzz/Cargo.toml")).unwrap().parse().unwrap();
            let bins = manifest["bin"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap().to_owned());
            assert_eq!(targets, bins.collect());
            let regressions = names(&here("regressions"));
            assert!(regressions.is_subset(&targets), "regressions of no target: {regressions:?}");
        }
    };
}

replays! {
    prose editing motions annotations search files structure diffs story themes
    import_rtf import_docx import_markdown import_scrivener
    export_markdown export_packages export_pdf language mcp
}
