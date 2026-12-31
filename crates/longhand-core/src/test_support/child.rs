//! Block a fresh test process at a real I/O boundary, then resume or kill it.

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

struct Reap(Child);

impl Drop for Reap {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            // Even a failed handshake must release the project's locks.
            self.0.kill().ok();
            self.0.wait().expect("reap writer");
        }
    }
}

const WRITER: &str = "LONGHAND_TEST_WRITER";

pub fn fixture() -> Option<(PathBuf, String)> {
    // A direct --ignored run can have an interactive stdin.
    if std::env::var(WRITER).as_deref() != Ok("1") {
        return None;
    }
    // Only the parent sets the working directory and sends a step over the pipe.
    let mut request = String::new();
    std::io::stdin().read_line(&mut request).unwrap();
    let step = request.strip_prefix("longhand writer ").expect("missing writer request");
    Some((std::env::current_dir().unwrap(), step.trim_end().to_owned()))
}

pub fn run(test: &str, root: &Path, step: &str, kill: bool) {
    let mut child = Reap(
        Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", test, "--nocapture"])
            .env(WRITER, "1")
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    );
    writeln!(child.0.stdin.as_mut().unwrap(), "longhand writer {step}").unwrap();
    let stdout = child.0.stdout.take().unwrap();
    let (sender, receiver) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            if sender.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    let mut log = Vec::new();
    let mut reached = false;
    let mut completed = false;
    loop {
        match receiver.recv_timeout(Duration::from_secs(20)) {
            Ok(line) => {
                if line.contains(&format!("checkpoint {step}")) {
                    assert!(!reached);
                    reached = true;
                    if kill {
                        child.0.kill().unwrap();
                    } else {
                        child
                            .0
                            .stdin
                            .take()
                            .unwrap()
                            .write_all(b"continue\n")
                            .unwrap();
                    }
                }
                if line.contains(&format!("completed writer {step}")) {
                    assert!(!completed);
                    completed = true;
                }
                log.push(line);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => panic!("timed out at {step}: {log:?}"),
        }
    }
    reader.join().unwrap();
    let status = child.0.wait().unwrap();
    assert_eq!(reached, step != "Open", "{step}: {log:?}");
    assert_eq!(status.success(), !kill, "{step}: {status}: {log:?}");
    assert_eq!(completed, !kill, "{step}: {log:?}");
    println!("{test} {step} #1 kill={kill} status={status} {log:?}");
}

#[test]
fn direct_writer_exits_with_stdin_open() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Reap(
        Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "fsutil::tests::writer"])
            .env_remove(WRITER)
            .current_dir(dir.path())
            .stdin(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let start = std::time::Instant::now();
    while child.0.try_wait().unwrap().is_none() {
        assert!(start.elapsed() < Duration::from_secs(20), "writer waited for input");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(child.0.wait().unwrap().success());
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}
