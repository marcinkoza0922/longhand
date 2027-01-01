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
    regressions(&dir, target.run).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
}

fn regressions(dir: &Path, run: fn(&[u8])) -> std::io::Result<()> {
    let inputs = match fs::read_dir(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        other => other?,
    };
    for input in inputs {
        let path = input?.path();
        eprintln!("{}", path.display());
        run(&fs::read(&path)?);
    }
    Ok(())
}

#[test]
fn only_an_absent_regression_directory_can_be_skipped() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("target");
    regressions(&path, |_| unreachable!()).unwrap();
    fs::write(&path, b"not a directory").unwrap();
    assert!(regressions(&path, |_| unreachable!()).is_err());
}

#[test]
fn view_seeds_preview_on_the_sample() {
    let dir = tempfile::tempdir().unwrap();
    let project = longhand_core::sample::create(dir.path()).unwrap();
    for seed in seeds::views() {
        let view = longhand_core::views::View::parse(std::str::from_utf8(&seed).unwrap()).unwrap();
        let preview = view.preview(&project, None, &Default::default()).unwrap();
        assert!(preview.tables.values().all(|table| !table.rows.is_empty()));
    }
}

macro_rules! replays {
    ($($name:ident)*) => {
        $(#[test] fn $name() { replay(stringify!($name)); })*

        #[test]
        fn every_target_is_replayed_and_has_a_binary() {
            let targets: BTreeSet<String> = TARGETS.iter().map(|t| t.name.to_owned()).collect();
            assert_eq!(targets.len(), TARGETS.len(), "duplicate target name");
            assert_eq!(targets, [$(stringify!($name)),*].map(str::to_owned).into());
            assert_eq!(targets, names(&here("../../fuzz/fuzz_targets")));
            $(
                let expected: fn(&[u8]) = crate::$name;
                let registered = target(stringify!($name)).unwrap();
                assert!(std::ptr::fn_addr_eq(registered.run, expected), "{} runs the wrong target", registered.name);
            )*
            for name in &targets {
                let binary = fs::read_to_string(here(&format!("../../fuzz/fuzz_targets/{name}.rs"))).unwrap();
                assert!(binary.contains(&format!("longhand_fuzz::{name}(data)")), "{name} calls the wrong target");
            }
            let manifest: toml::Table = fs::read_to_string(here("../../fuzz/Cargo.toml")).unwrap().parse().unwrap();
            let bins = manifest["bin"].as_array().unwrap();
            assert_eq!(bins.len(), targets.len());
            let mut binaries = BTreeSet::new();
            for bin in bins {
                let name = bin["name"].as_str().unwrap();
                assert_eq!(bin["path"].as_str().unwrap(), format!("fuzz_targets/{name}.rs"));
                binaries.insert(name.to_owned());
            }
            assert_eq!(targets, binaries);
            let regressions = names(&here("regressions"));
            assert!(regressions.is_subset(&targets), "regressions of no target: {regressions:?}");
        }
    };
}

replays! {
    prose editing motions annotations search files views structure diffs story themes
    import_rtf import_docx import_odt import_markdown import_scrivener
    export_markdown export_packages export_pdf language mcp
}
