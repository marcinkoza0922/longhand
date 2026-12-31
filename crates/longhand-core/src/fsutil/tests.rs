//! Real temporary files at each checked replacement boundary.

use super::*;
use crate::test_support::{Plan, child};
use std::io::ErrorKind;
use std::path::PathBuf;

const TARGET: &str = "scene.html";

fn temporary(root: &Path) -> Vec<PathBuf> {
    fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "tmp"))
        .collect()
}

#[test]
fn plans_match_only_the_selected_project_and_occurrence() {
    let first = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let path = first.path().join(TARGET);
    let plan = Plan::new(first.path(), TARGET, vec![(Op::Rename, 2, Effect::Fail)]);
    write_atomic(&path, b"first").unwrap();
    write_atomic(&other.path().join(TARGET), b"unrelated").unwrap();
    assert!(write_atomic(&path, b"second").is_err());
    assert_eq!(fs::read(&path).unwrap(), b"first");
    assert_eq!(plan.calls().iter().filter(|(op, _)| *op == Op::Rename).count(), 2);
    drop(plan);
    write_atomic(&path, b"second").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"second");
}

#[test]
fn checked_replacement_boundaries() {
    // docs/spec/persistence.md#save-006
    for before in [Some("old"), None] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let path = root.join(TARGET);
        if let Some(old) = before {
            fs::write(&path, old).unwrap();
        }
        let plan = Plan::new(root, TARGET, vec![]);
        write_checked(&path, before, "new text").unwrap();
        let mut expected = vec![Op::Create, Op::Write, Op::Sync, Op::Compare];
        if before.is_some() {
            expected.push(Op::Read);
        }
        expected.extend([Op::Rename, Op::Installed]);
        assert_eq!(
            plan.calls(),
            expected
                .into_iter()
                .map(|op| {
                    let absent = op == Op::Compare && before.is_none();
                    (op, absent.then_some(ErrorKind::NotFound))
                })
                .collect::<Vec<_>>()
        );
        drop(plan);
        for (op, effect, kind) in [
            (Op::Create, Effect::Collision, ErrorKind::AlreadyExists),
            (Op::Write, Effect::Prefix, ErrorKind::StorageFull),
            (Op::Sync, Effect::Fail, ErrorKind::Other),
            (Op::Read, Effect::Fail, ErrorKind::Other),
            (Op::Rename, Effect::Fail, ErrorKind::Other),
        ] {
            if op == Op::Read && before.is_none() {
                continue;
            }
            if let Some(old) = before {
                fs::write(&path, old).unwrap();
            } else if path.exists() {
                fs::remove_file(&path).unwrap();
            }
            let plan = Plan::new(root, TARGET, vec![(op, 1, effect)]);
            let Err(Error::Io { source, .. }) = write_checked(&path, before, "new text") else {
                panic!("{op:?}")
            };
            assert_eq!(source.kind(), kind);
            assert!(plan.calls().contains(&(op, Some(kind))));
            assert_eq!(fs::read_to_string(&path).ok().as_deref(), before);
            if op == Op::Create {
                let sentinel = temporary(root).pop().unwrap();
                assert_eq!(fs::read(&sentinel).unwrap(), b"sentinel");
                fs::remove_file(sentinel).unwrap();
            } else {
                assert_eq!(plan.calls().last(), Some(&(Op::Cleanup, None)));
            }
            assert!(temporary(root).is_empty());
        }
        let plan = Plan::new(
            root,
            TARGET,
            vec![(Op::Compare, 1, Effect::Replace("outside".into()))],
        );
        assert!(matches!(
            write_checked(&path, before, "new text"),
            Err(Error::ChangedOnDisk(_))
        ));
        assert_eq!(fs::read(&path).unwrap(), b"outside");
        assert_eq!(plan.calls().last(), Some(&(Op::Cleanup, None)));
    }
}

#[test]
fn cleanup_failure_preserves_original_error_and_owned_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(TARGET);
    for (op, effect, expected) in [
        (Op::Write, Effect::Prefix, "new "),
        (Op::Rename, Effect::Fail, "new text"),
    ] {
        let plan = Plan::new(
            dir.path(),
            TARGET,
            vec![(op, 1, effect), (Op::Cleanup, 1, Effect::Fail)],
        );
        let error = write_checked(&path, None, "new text").unwrap_err();
        let message = if op == Op::Write {
            "space error"
        } else {
            "write failure"
        };
        assert!(error.to_string().contains(message));
        assert!(!path.exists());
        let tmp = temporary(dir.path()).pop().unwrap();
        assert_eq!(fs::read_to_string(&tmp).unwrap(), expected);
        fs::remove_file(tmp).unwrap();
        assert_eq!(
            plan.calls().last(),
            Some(&(Op::Cleanup, Some(ErrorKind::Other)))
        );
    }
}

#[test]
#[ignore = "launched by atomic_interruption with a disposable fixture"]
fn writer() {
    let Some((root, step)) = child::fixture() else {
        return;
    };
    let op = match step.as_str() {
        "Compare" => Op::Compare,
        "Installed" => Op::Installed,
        other => panic!("unknown checkpoint {other}"),
    };
    let plan = Plan::new(&root, TARGET, vec![(op, 1, Effect::Stop)]);
    write_checked(&root.join(TARGET), Some("old"), "new").unwrap();
    println!("{:?}", plan.calls());
    println!("completed writer {step}");
}

#[test]
fn atomic_interruption() {
    for (step, kill) in [
        ("Compare", false),
        ("Compare", true),
        ("Installed", false),
        ("Installed", true),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(TARGET);
        fs::write(&path, "old").unwrap();
        child::run("fsutil::tests::writer", dir.path(), step, kill);
        let orphan = kill && step == "Compare";
        let expected = if orphan { "old" } else { "new" };
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        let files = temporary(dir.path());
        assert_eq!(files.len(), usize::from(orphan));
        for file in files {
            assert_eq!(fs::read(file).unwrap(), b"new");
        }
        println!("destination={expected} orphan={orphan}");
    }
}
