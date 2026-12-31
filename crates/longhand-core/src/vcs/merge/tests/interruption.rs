//! Kill an actual installation and reopen offline in a fresh process.

use super::*;
use crate::test_support::{Effect, Op, Plan, child};

const JOURNAL: &str = ".git/longhand-update.json";
const CHILD: &str = "vcs::merge::tests::interruption::writer";

#[test]
#[ignore = "launched by interrupted_installation with a disposable fixture"]
fn writer() {
    let Some((root, step)) = child::fixture() else {
        return;
    };
    let (target, op) = match step.as_str() {
        "Open" => {
            Project::open(&root).unwrap();
            println!("completed writer {step}");
            return;
        }
        "Installed" => (SCENE, Op::Installed),
        "Advanced" => (JOURNAL, Op::Advanced),
        other => panic!("unknown checkpoint {other}"),
    };
    let mut work = Vcs::open_or_init(&root).unwrap();
    let update = check(&root).unwrap().prepare().unwrap();
    let plan = Plan::new(&root, target, vec![(op, 1, Effect::Stop)]);
    update.apply(&mut work).unwrap();
    println!("{:?}", plan.calls());
    println!("completed writer {step}");
}

#[test]
fn interrupted_installation() {
    // docs/spec/history.md#history-027
    if !remote::git_available() {
        eprintln!("skipped merge interruptions: Git unavailable");
        return;
    }
    for (step, kill, outside) in [
        ("Installed", false, false),
        ("Installed", true, false),
        ("Installed", true, true),
        ("Advanced", false, false),
        ("Advanced", true, false),
        ("Advanced", true, true),
    ] {
        let c = copies();
        let before = history::head_id(&c.here).unwrap();
        let old = fs::read(c.here.join(SCENE)).unwrap();
        save(&c.there, "Incoming");
        let new = fs::read(c.there.join(SCENE)).unwrap();
        fs::write(c.there.join("research/letter"), "More").unwrap();
        let after = c.send();
        child::run(CHILD, &c.here, step, kill);
        let advanced = !kill || step == "Advanced";
        let journal = c.here.join(JOURNAL);
        let letter = c.here.join("research/letter");
        assert_eq!(journal.exists(), kill);
        assert_eq!(fs::read(c.here.join(SCENE)).unwrap(), new);
        assert_eq!(letter.exists(), advanced);
        assert_eq!(
            &history::head_id(&c.here).unwrap(),
            if advanced { &after } else { &before }
        );
        let index = run(&c.here, &["write-tree"]).unwrap();
        let expected = if kill { &before } else { &after };
        assert_eq!(
            index,
            run(&c.here, &["rev-parse", &format!("{expected}^{{tree}}")]).unwrap()
        );
        println!("before={before} after={after} journal={kill} letter={advanced} index={index}");
        fs::rename(&c.bare, c.bare.with_extension("offline")).unwrap();
        if outside {
            if advanced {
                run(
                    &c.here,
                    &[
                        "-c",
                        "user.name=Writer",
                        "-c",
                        "user.email=writer@example.org",
                        "commit",
                        "--allow-empty",
                        "-m",
                        "Other revision",
                    ],
                )
                .unwrap();
            } else {
                fs::write(c.here.join(SCENE), "intervening text").unwrap();
            }
            let bytes = fs::read(c.here.join(SCENE)).unwrap();
            assert!(Project::open(&c.here).is_err());
            assert_eq!(fs::read(c.here.join(SCENE)).unwrap(), bytes);
            assert!(journal.exists());
            continue;
        }
        for _ in 0..2 {
            child::run(CHILD, &c.here, "Open", false);
            assert_eq!(
                &fs::read(c.here.join(SCENE)).unwrap(),
                if advanced { &new } else { &old }
            );
            assert_eq!(letter.exists(), advanced);
            c.clean();
        }
    }
}
