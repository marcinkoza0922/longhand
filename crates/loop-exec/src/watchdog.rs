//! Bound silence in the combined Codex stdout and stderr transcript.
use anyhow::{Context, Result, bail};
use std::{
    env,
    fs::File,
    io::Write,
    process::{Child, ExitStatus},
    thread,
    time::{Duration, Instant},
};

pub fn timeout() -> Result<Option<Duration>> {
    let seconds = match env::var("LOOP_EXEC_IDLE_SECS") {
        Ok(value) => value
            .parse()
            .context("Expected whole seconds for LOOP_EXEC_IDLE_SECS")?,
        Err(env::VarError::NotPresent) => 900,
        Err(error) => return Err(error.into()),
    };
    Ok((seconds != 0).then(|| Duration::from_secs(seconds)))
}

pub fn wait(child: &mut Child, mut log: &File, limit: Duration) -> Result<ExitStatus> {
    let mut last = Instant::now();
    let mut size = 0;
    let mut poll = Duration::from_millis(10);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        let current = log.metadata()?.len();
        if current != size {
            size = current;
            last = Instant::now();
        }
        let remaining = limit.saturating_sub(last.elapsed());
        if remaining.is_zero() {
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            stop(child)?;
            let reason = format!("Agent stalled after {}s without output", limit.as_secs());
            writeln!(log, "\n{reason}")?;
            bail!("{reason}");
        }
        thread::sleep(poll.min(remaining));
        poll = (poll * 2).min(Duration::from_secs(1));
    }
}

// Kill the isolated group before reaping its leader so its PID cannot be reused.
fn stop(child: &mut Child) -> Result<()> {
    #[cfg(unix)]
    {
        use rustix::process::{Pid, Signal, kill_process_group};
        kill_process_group(Pid::from_child(child), Signal::KILL)?;
    }
    #[cfg(not(unix))]
    child.kill()?;
    child.wait()?;
    Ok(())
}
