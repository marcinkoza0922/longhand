//! Compare raw samples printed by the core and headless benchmark harnesses.

use std::collections::BTreeMap;
use std::fs;

use serde::Deserialize;
use serde_json::Value;

use crate::Result;

#[derive(Deserialize)]
struct Report {
    fixture: Value,
    environment: BTreeMap<String, Value>,
    // Git may be unavailable. Require explicit nulls for unknown values.
    #[serde(deserialize_with = "Option::deserialize")]
    revision: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    dirty: Option<bool>,
    metrics: BTreeMap<String, Vec<f64>>,
    rss_kib: Option<u64>,
    peak_kib: Option<u64>,
}

type Groups = BTreeMap<String, Vec<Report>>;

#[derive(Deserialize)]
struct Run {
    fixtures: usize,
    rounds: usize,
}

fn parse(log: &str) -> Result<Groups> {
    let mut groups = Groups::new();
    let mut run = None;
    let mut complete = false;
    for line in log.lines().filter(|line| line.starts_with("LONGHAND_PERF")) {
        if complete {
            return Err("unexpected benchmark records after end of run".into());
        }
        if let Some(header) = line.strip_prefix("LONGHAND_PERF_BEGIN ") {
            if run.is_some() {
                return Err("multiple benchmark runs in one log".into());
            }
            run = Some(serde_json::from_str::<Run>(header)?);
            continue;
        }
        if run.is_none() {
            return Err("missing LONGHAND_PERF_BEGIN".into());
        }
        if line == "LONGHAND_PERF_END" {
            complete = true;
            continue;
        }
        let line = line
            .strip_prefix("LONGHAND_PERF ")
            .ok_or("invalid benchmark record")?;
        let row: Report = serde_json::from_str(line)?;
        let label = row
            .fixture
            .get("label")
            .and_then(Value::as_str)
            .ok_or("missing fixture name")?;
        if row.metrics.is_empty()
            || row
                .metrics
                .values()
                .any(|v| v.is_empty() || v.iter().any(|&n| n < 0.))
        {
            return Err(format!("invalid timing samples for {label}").into());
        }
        groups.entry(label.to_owned()).or_default().push(row);
    }
    let run = run.ok_or("no benchmark run in output")?;
    if !complete {
        return Err("missing LONGHAND_PERF_END".into());
    }
    if groups.is_empty() || groups.len() != run.fixtures {
        return Err(format!("expected {} fixtures, found {}", run.fixtures, groups.len()).into());
    }
    let first = groups
        .values()
        .flatten()
        .next()
        .ok_or("empty benchmark run")?;
    for (label, rows) in &groups {
        if rows.len() != run.rounds {
            return Err(format!(
                "{label} expected {} rounds, found {}",
                run.rounds,
                rows.len()
            )
            .into());
        }
        let head = rows.first().ok_or("empty fixture")?;
        for row in rows {
            if row.revision != first.revision
                || row.dirty != first.dirty
                || row.environment != first.environment
            {
                return Err(
                    format!("{label} has mixed revisions, dirty states or environments").into(),
                );
            }
            if row.fixture != head.fixture
                || row.metrics.keys().ne(head.metrics.keys())
                || row
                    .metrics
                    .values()
                    .map(Vec::len)
                    .ne(head.metrics.values().map(Vec::len))
            {
                return Err(
                    format!("{label} has inconsistent workloads or samples across rounds").into(),
                );
            }
        }
    }
    Ok(groups)
}

fn percentiles(mut samples: Vec<f64>) -> Result<(f64, f64)> {
    samples.sort_by(f64::total_cmp);
    let rank = |p: usize| {
        samples
            .get((samples.len() * p).div_ceil(100).saturating_sub(1))
            .copied()
    };
    Ok((
        rank(50usize).ok_or("empty sample")?,
        rank(95usize).ok_or("empty sample")?,
    ))
}

fn memory(rows: &[Report]) -> String {
    let peak = rows.iter().filter_map(|r| r.peak_kib).max();
    let start = rows.first().and_then(|r| r.rss_kib);
    let end = rows.last().and_then(|r| r.rss_kib);
    if rows.iter().all(|r| r.rss_kib.is_none() && r.peak_kib.is_none()) {
        return "memory unavailable".into();
    }
    let rss = match (start, end) {
        (Some(a), Some(b)) if rows.iter().all(|r| r.rss_kib.is_some()) => format!("RSS {a} → {b} KiB"),
        _ => "RSS incomplete".into(),
    };
    let peak = match peak {
        Some(max) if rows.iter().all(|r| r.peak_kib.is_some()) => format!("process peak {max} KiB"),
        _ => "process peak incomplete".into(),
    };
    format!("{rss}, {peak}")
}

fn compare(before: &Groups, after: &Groups) -> Result<Vec<String>> {
    if before.keys().ne(after.keys()) {
        return Err("benchmark fixture names differ".into());
    }
    let mut lines = Vec::new();
    for (name, a) in before {
        let b = after.get(name).ok_or("missing fixture")?;
        let first = a.first().ok_or("empty baseline")?;
        let second = b.first().ok_or("empty candidate")?;
        if second.fixture != first.fixture
            || second.environment != first.environment
            || second.metrics.keys().ne(first.metrics.keys())
        {
            return Err(format!("{name} has different workloads, environments or metrics").into());
        }
        let revision = |row: &Report| {
            let mut id = row
                .revision
                .clone()
                .unwrap_or_else(|| "unknown revision".into());
            match row.dirty {
                Some(true) => id.push_str(" (dirty)"),
                Some(false) => {}
                None => id.push_str(" (unknown dirty state)"),
            }
            id
        };
        lines.push(format!(
            "{name}  {} → {}  ({} → {} rounds)",
            revision(first),
            revision(second),
            a.len(),
            b.len()
        ));
        lines.push(format!("  {} → {}", memory(a), memory(b)));
        for key in first.metrics.keys() {
            let stats = |rows: &[Report]| {
                let values: Vec<_> = rows
                    .iter()
                    .filter_map(|r| r.metrics.get(key))
                    .flatten()
                    .copied()
                    .collect();
                let n = values.len();
                percentiles(values).map(|(p50, p95)| (n, p50, p95))
            };
            let (n, median, tail) = stats(a)?;
            let (m, new, new_tail) = stats(b)?;
            let percent = if median == 0. {
                "n/a".into()
            } else {
                format!("{:+.1}%", 100. * (new - median) / median)
            };
            let warning = if n == m {
                ""
            } else {
                "  WARNING: sample counts differ"
            };
            lines.push(format!("  {key} n={n}→{m} p50 {median:.3}→{new:.3} ({percent}) p95 {tail:.3}→{new_tail:.3}{warning}"));
        }
    }
    Ok(lines)
}

pub fn run(args: &[String]) -> Result<()> {
    let [before, after] = args else {
        return Err("usage: cargo xtask perf-compare BASELINE CANDIDATE".into());
    };
    let read = |path: &str| parse(&fs::read_to_string(path)?);
    for line in compare(&read(before)?, &read(after)?)? {
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "LONGHAND_PERF {\"revision\":\"base\",\"dirty\":false,\"fixture\":{\"label\":\"sample\",\"words\":3},\"environment\":{},\"metrics\":{\"save_ms\":[1,2,3]},\"rss_kib\":1024,\"peak_kib\":3072}\n";

    fn run_log(fixtures: usize, rounds: usize, rows: &str) -> String {
        format!(
            "LONGHAND_PERF_BEGIN {{\"fixtures\":{fixtures},\"rounds\":{rounds}}}\n{rows}LONGHAND_PERF_END\n"
        )
    }

    #[test]
    fn detects_delay_and_growth_across_rounds() {
        let before = parse(&run_log(1, 1, LOG)).unwrap();
        let rows = format!(
            "{LOG}{}",
            LOG.replace("[1,2,3]", "[4,5,6]").replace("1024", "2048")
        );
        let after = parse(&run_log(1, 2, &rows.replace("base", "candidate"))).unwrap();
        let lines = compare(&before, &after).unwrap().join("\n");
        assert!(lines.contains("base → candidate"));
        assert!(lines.contains("WARNING: sample counts differ"));
        assert!(lines.contains("1024 → 2048 KiB"));
        assert!(lines.contains("+50.0%"));
        assert!(lines.contains("p95 3.000→6.000"));
    }

    #[test]
    fn requires_metadata_but_accepts_explicitly_unknown_git_state() {
        for invalid in [
            LOG.replace("\"revision\":\"base\",", ""),
            LOG.replace("\"dirty\":false,", ""),
            LOG.replace("{}", "null"),
        ] {
            assert!(parse(&run_log(1, 1, &invalid)).is_err());
        }
        let no_git = LOG.replace("\"base\"", "null").replace("false", "null");
        let run = parse(&run_log(1, 1, &no_git)).unwrap();
        let lines = compare(&run, &run).unwrap().join("\n");
        assert!(lines.contains("unknown revision (unknown dirty state)"));
    }

    #[test]
    fn flags_gaps_between_memory_samples() {
        let gap = LOG.replace("1024", "null").replace("3072", "null");
        let run = parse(&run_log(1, 3, &format!("{LOG}{gap}{LOG}"))).unwrap();
        let lines = compare(&run, &run).unwrap().join("\n");
        assert!(lines.contains("RSS incomplete, process peak incomplete"));
    }

    #[test]
    fn rejects_missing_samples_and_incompatible_runs() {
        assert!(parse("no benchmarks").is_err());
        assert!(parse(&run_log(1, 1, &LOG.replace("[1,2,3]", "[]"))).is_err());
        let before = parse(&run_log(1, 1, LOG)).unwrap();
        for changed in [
            LOG.replace(":3}", ":4}"),
            LOG.replace("save_ms", "load_ms"),
            LOG.replace("{}", "{\"cpu\":0}"),
        ] {
            assert!(compare(&before, &parse(&run_log(1, 1, &changed)).unwrap()).is_err());
        }
    }

    #[test]
    fn rejects_truncated_runs_and_partial_groups() {
        let other = LOG.replace("sample", "large");
        let full = run_log(2, 2, &format!("{LOG}{LOG}{other}{other}"));
        assert!(parse(&full).is_ok());
        assert!(parse(full.trim_end_matches("LONGHAND_PERF_END\n")).is_err());
        assert!(parse(&full.replacen(LOG, "", 1)).is_err());
        assert!(parse(&full.replace(&other, "")).is_err());
        assert!(parse(&full.replacen("[1,2,3]", "[1,2]", 1)).is_err());
        assert!(parse(&format!("{full}{full}")).is_err());
    }

    #[test]
    fn checks_metadata_across_fixtures() {
        let other = LOG.replace("sample", "large");
        for changed in [
            other.replace("base", "candidate"),
            other.replace("false", "true"),
            other.replace("{}", "{\"cpu\":0}"),
        ] {
            assert!(parse(&run_log(2, 1, &format!("{LOG}{changed}"))).is_err());
        }
    }
}
