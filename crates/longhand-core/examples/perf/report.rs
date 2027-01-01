//! One machine-readable sample group in the human-readable benchmark log.

use std::process::Command;
use std::time::Duration;

use longhand_core::Project;
use serde_json::json;

pub struct Report {
    fixture: serde_json::Value,
    metrics: std::collections::BTreeMap<String, Vec<f64>>,
}

pub fn begin(fixtures: usize, rounds: usize) {
    println!("LONGHAND_PERF_BEGIN {}", json!({"fixtures": fixtures, "rounds": rounds}));
}

pub fn end() {
    println!("LONGHAND_PERF_END");
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let result = Command::new(program).args(args).output().ok()?;
    result.status.success().then(|| String::from_utf8_lossy(&result.stdout).trim().to_owned())
}

impl Report {
    pub fn new(label: &str, project: &Project) -> Self {
        let words: usize = project.documents().map(|(_, s)| longhand_core::text::word_count(s.prose())).sum();
        let mut prose = blake3::Hasher::new();
        let mut marks = 0;
        for (id, scene) in project.documents() {
            prose.update(id.as_str().as_bytes());
            prose.update(blake3::hash(scene.prose().as_bytes()).as_bytes());
            marks += project.annotations(id).iter().count();
        }
        let fixture = json!({
            "label": label,
            "prose": prose.finalize().to_hex().to_string(),
            "marks": marks,
            "events": project.records::<longhand_core::story::records::Event>().len(),
            "scenes": project.documents().count(),
            "entities": project.entities().count(),
            "words": words,
            "books": project.manuscripts().count(),
            "fixture_revision": std::env::var("LONGHAND_PERF_FIXTURE").ok(),
        });
        Self { fixture, metrics: Default::default() }
    }

    pub fn timings(&mut self, name: &str, samples: &[Duration]) {
        assert!(!samples.is_empty());
        let values = samples.iter().map(Duration::as_secs_f64).map(|s| s * 1000.).collect();
        assert!(self.metrics.insert(format!("{name}_ms"), values).is_none());
    }

    pub fn finish(self) {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let kib = |key: &str| {
            status.lines().find_map(|line| line.strip_prefix(key)?.split_whitespace().next()?.parse::<u64>().ok())
        };
        let cpu = std::fs::read_to_string("/proc/cpuinfo").ok().and_then(|s| {
            s.lines().find_map(|line| line.strip_prefix("model name")?.split_once(':').map(|(_, v)| v.trim().to_owned()))
        });
        let report = json!({
            "revision": output("git", &["rev-parse", "HEAD"]),
            "dirty": output("git", &["status", "--porcelain"]).map(|s| !s.is_empty()),
            "environment": {
                "os": std::env::consts::OS, "arch": std::env::consts::ARCH, "cpu": cpu,
                "rustc": output("rustc", &["--version"]), "debug_assertions": cfg!(debug_assertions),
                "rustflags": std::env::var("RUSTFLAGS").unwrap_or_default(),
                "runner": std::env::var("LONGHAND_PERF_RUNNER").ok(),
            },
            "fixture": self.fixture, "metrics": self.metrics,
            "rss_kib": kib("VmRSS:"), "peak_kib": kib("VmHWM:"),
        });
        println!("LONGHAND_PERF {report}");
    }
}
