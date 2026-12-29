//! Scripted Codex and Cargo for the disposable Git repository in execution.rs.

use std::{
    env, fs,
    io::{self, Read, Write},
    path::PathBuf,
    process,
};

fn main() {
    let root = PathBuf::from(env::var_os("FAKE_ROOT").unwrap());
    let args: Vec<_> = env::args().skip(1).collect();
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join("calls"))
        .unwrap();
    if args.first().unwrap() != "exec" {
        writeln!(log, "{}", args.join(" ")).unwrap();
        if root.join("fail-check").exists() {
            fs::remove_file(root.join("fail-check")).unwrap();
            eprintln!("regression in the importer");
            process::exit(1);
        }
        return;
    }
    let flag = |name: &str| args.windows(2).find(|pair| pair[0] == name).unwrap()[1].clone();
    let mut prompt = String::new();
    io::stdin().read_to_string(&mut prompt).unwrap();
    let field = |key: &str| {
        prompt
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .unwrap()
            .trim()
    };
    let action = field("Action:");
    let heading = prompt
        .lines()
        .find_map(|line| line.strip_prefix("Roadmap heading: "))
        .unwrap_or("default");
    if heading != "default" {
        writeln!(log, "{heading}").unwrap();
    }
    writeln!(
        log,
        "{action} {} {} {}",
        flag("--model"),
        flag("--effort"),
        flag("--sandbox")
    )
    .unwrap();
    let tree = PathBuf::from(flag("--cd"));
    fs::write(root.join("tree"), tree.to_str().unwrap()).unwrap();
    let mut report = r#"{"status":"complete","summary":"checked","findings":[]}"#;
    match action {
        "plan" | "tasks" => {
            let plan = tree.join(field("Plan:"));
            fs::create_dir_all(plan.parent().unwrap()).unwrap();
            let tasks = if action == "plan" && root.join("defer").exists() {
                "[]"
            } else {
                r#"[{"title":"Build importer","requirements":[1],"tests":"import","manual":"update"}]"#
            };
            let requirement = if prompt.contains("Require UTF-8") {
                "Import UTF-8"
            } else {
                "Import text"
            };
            fs::write(plan, format!(r#"{{"requirements":["R1 {requirement}"],"acceptance":["Text appears"],"phases":[{{"title":"Import","tasks":{tasks}}}]}}"#)).unwrap();
        }
        "implement" => {
            if root.join("heartbeat").exists() {
                for _ in 0..5 {
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    eprintln!("working");
                }
            }
            if root.join("stall").exists() {
                fs::remove_file(root.join("stall")).unwrap();
                fs::write(tree.join("partial"), "progress").unwrap();
                std::thread::sleep(std::time::Duration::from_secs(10));
            } else if prompt.contains("Agent stalled") {
                assert_eq!(fs::read_to_string(tree.join("partial")).unwrap(), "progress");
                fs::write(root.join("retry"), &prompt).unwrap();
            }
            if root.join("decision").exists() && !prompt.contains("Operator guidance: Use UTF-8") {
                fs::write(
                    flag("--output-last-message"),
                    r#"{"status":"blocked","summary":"Which encoding?","findings":[]}"#,
                )
                .unwrap();
                return;
            }
            if root.join("interrupt").exists() {
                fs::remove_file(root.join("interrupt")).unwrap();
                fs::write(tree.join("partial"), "progress").unwrap();
                process::exit(1);
            }
            if root.join("malformed").exists() {
                fs::remove_file(root.join("malformed")).unwrap();
                report = "unfinished";
            } else {
                fs::write(tree.join("import"), heading).unwrap();
            }
        }
        "review" if root.join("block-review").exists() => {
            fs::remove_file(root.join("block-review")).unwrap();
            report = r#"{"status":"blocked","summary":"Choose encoding","findings":[{"id":"S1","detail":"Which encoding?"}]}"#;
        }
        "review" if root.join("revise").exists() => {
            if prompt.contains("Operator guidance: Use UTF-8") {
                assert!(field("Findings:").contains("Which encoding?"));
            }
            fs::remove_file(root.join("revise")).unwrap();
            report = r#"{"status":"complete","summary":"spec issue","findings":[{"id":"S1","detail":"Require UTF-8"}]}"#;
        }
        "review" if root.join("finding").exists() => {
            report = r#"{"status":"complete","summary":"issue","findings":[{"id":"F1","detail":"empty text"}]}"#;
        }
        "correct" => {
            assert!(prompt.contains("empty text"));
            fs::write(tree.join("fix"), "empty text handled").unwrap();
        }
        "repair" => {
            assert!(prompt.contains("regression in the importer"));
            fs::write(tree.join("repair"), "regression fixed").unwrap();
        }
        "recheck" => assert!(prompt.contains("F1")),
        "review" => (),
        other => panic!("unexpected action {other}"),
    }
    fs::write(flag("--output-last-message"), report).unwrap();
}
