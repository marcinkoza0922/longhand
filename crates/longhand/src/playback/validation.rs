//! A trusted, disposable process resolves grants. Only the resulting file goes to the decoder.
use super::*;
use anyhow::{Context, Result, ensure};
use rustix::net::*;
use std::{
    fs::File,
    io::{IoSlice, IoSliceMut, Read, Write},
    mem::MaybeUninit,
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    process::Command,
    thread,
};

pub fn source_worker() {
    if let Err(e) = serve() {
        eprintln!("Recording check failed. {e:#}");
    }
}

fn serve() -> Result<()> {
    let mut stream = UnixStream::from(rustix::io::dup(std::io::stdin())?);
    let root = PathBuf::from(std::env::var_os("LONGHAND_SOURCE_ROOT").context("Missing root")?);
    let path = std::env::var("LONGHAND_SOURCE_ITEM")?;
    let (file, stamp) = linux::open(&root, &path)?;
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let fds = [file.as_fd()];
    let mut ancillary = SendAncillaryBuffer::new(&mut space);
    ensure!(
        ancillary.push(SendAncillaryMessage::ScmRights(&fds)),
        "Missing descriptor"
    );
    sendmsg(
        &stream,
        &[IoSlice::new(b"+")],
        &mut ancillary,
        SendFlags::NOSIGNAL,
    )?;
    stream.write_all(&stamp.2.to_le_bytes())?;
    while stream.read(&mut [0])? != 0 {
        verify(&root, &path, stamp)?;
        stream.write_all(b"+")?;
    }
    Ok(())
}

// The test executable has a libtest entry point instead of main.
#[test]
fn source_subprocess() {
    if std::env::var_os("LONGHAND_SOURCE_ITEM").is_some() {
        source_worker();
    }
}

fn start(root: &Path, path: &str, shared: &Shared) -> Result<(linux::Worker, File)> {
    let (local, remote) = shared.pair("validation")?;
    local.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut command = Command::new(std::env::current_exe()?);
    #[cfg(test)]
    command.args(["--exact", "playback::validation::source_subprocess"]);
    #[cfg(not(test))]
    command.arg("--recording-source");
    let child = command
        .env("LONGHAND_SOURCE_ROOT", root)
        .env("LONGHAND_SOURCE_ITEM", path)
        .stdin(OwnedFd::from(remote))
        .stdout(std::process::Stdio::null())
        .spawn()?;
    let mut worker = linux::Worker {
        socket: std::io::BufReader::new(local),
        child,
    };
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut ancillary = RecvAncillaryBuffer::new(&mut space);
    recvmsg(
        worker.socket.get_ref(),
        &mut [IoSliceMut::new(&mut [0])],
        &mut ancillary,
        RecvFlags::CMSG_CLOEXEC,
    )
    .inspect_err(|_| {
        shared.fail("The recording drive stopped responding. Retry when it responds.".into())
    })?;
    let Some(RecvAncillaryMessage::ScmRights(mut rights)) = ancillary.drain().next() else {
        anyhow::bail!("Could not open the recording. Check its location and access.");
    };
    let mut bytes = [0; 8];
    worker.socket.read_exact(&mut bytes)?;
    shared.lock().source_size = Some(u64::from_le_bytes(bytes));
    Ok((
        worker,
        File::from(rights.next().context("Missing recording")?),
    ))
}

pub(super) fn acquire<'a>(
    slot: &'a Mutex<()>,
    shared: &Shared,
    limit: Duration,
) -> Result<MutexGuard<'a, ()>> {
    let start = Instant::now();
    loop {
        ensure!(!shared.stopped(), "Recording closed.");
        if let Ok(guard) = slot.try_lock() {
            return Ok(guard);
        }
        ensure!(
            start.elapsed() < limit,
            "The recording drive is busy. Retry when it responds."
        );
        thread::sleep(Duration::from_millis(20));
    }
}

fn check(worker: &mut linux::Worker) -> std::io::Result<()> {
    worker.socket.get_mut().write_all(b"?")?;
    worker.socket.read_exact(&mut [0])
}

pub(super) fn run(s: Arc<Shared>, root: &Path, path: &str, slot: Arc<Mutex<()>>) -> Result<()> {
    let _guard = acquire(&slot, &s, Duration::from_secs(2))?;
    let (mut validator, file) =
        start(root, path, &s).inspect_err(|_| s.lock().source_failed = true)?;
    let ext = path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let decoder = s.clone();
    let input = file.try_clone()?;
    thread::spawn(move || {
        if let Err(e) = linux::decode(input, &ext, decoder.clone()) {
            decoder.fail(format!("{e:#}"));
        }
    });
    let hash = s.clone();
    thread::spawn(move || match linux::digest(&file, &hash) {
        Ok(digest) => hash.lock().pending_digest = Some(digest),
        Err(e) => hash.fail(format!("Could not verify recording. {e:#}")),
    });
    let mut last = Instant::now();
    while !s.stopped() {
        let (ticket, digest) = {
            let mut state = s.lock();
            if state.request == state.confirmed
                && state.pending_digest.is_none()
                && last.elapsed() < Duration::from_secs(1)
            {
                drop(state);
                thread::sleep(Duration::from_millis(20));
                continue;
            }
            (state.request, state.pending_digest.take())
        };
        if let Err(e) = check(&mut validator) {
            s.lock().source_failed = true;
            // Publish failure before Drop waits for a worker stuck in kernel I/O.
            s.fail(format!(
                "The recording changed or the drive stopped responding. Reopen it. {e}"
            ));
            return Ok(());
        }
        last = Instant::now();
        let mut state = s.lock();
        state.confirmed = ticket;
        if digest.is_some() && !s.stopped() {
            state.digest = digest;
        }
    }
    Ok(())
}

#[test]
fn validator_detects_replacement() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("research")).unwrap();
    let path = "research/test.wav";
    std::fs::write(root.path().join(path), b"original").unwrap();
    let shared = Session::idle();
    let (mut worker, mut file) = start(root.path(), path, &shared).unwrap();
    let mut data = Vec::new();
    file.read_to_end(&mut data).unwrap();
    assert_eq!(data, b"original");
    worker.socket.get_mut().write_all(b"?").unwrap();
    worker.socket.read_exact(&mut [0]).unwrap();
    std::fs::rename(root.path().join(path), root.path().join("old")).unwrap();
    std::fs::write(root.path().join(path), b"replaced").unwrap();
    worker.socket.get_mut().write_all(b"?").unwrap();
    assert!(worker.socket.read_exact(&mut [0]).is_err());
}

#[test]
fn busy_worker_does_not_build_a_queue_after_cancellation() {
    let slot = Mutex::new(());
    let shared = Session::idle();
    let guard = acquire(&slot, &shared, Duration::ZERO).unwrap();
    assert!(acquire(&slot, &shared, Duration::ZERO).is_err());
    shared.cancel();
    drop(guard);
    assert!(acquire(&slot, &shared, Duration::from_secs(2)).is_err());
}

#[test]
fn stalled_validator_times_out_and_is_reaped() {
    use rustix::process::{Pid, Signal, kill_process};
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("research")).unwrap();
    let path = "research/test.wav";
    std::fs::write(root.path().join(path), b"original").unwrap();
    let shared = Session::idle();
    let (mut worker, _) = start(root.path(), path, &shared).unwrap();
    let pid = Pid::from_raw(i32::try_from(worker.child.id()).unwrap()).unwrap();
    kill_process(pid, Signal::STOP).unwrap();
    // Sending SIGSTOP does not guarantee it has taken effect yet.
    let (_, status) = rustix::process::waitpid(Some(pid), rustix::process::WaitOptions::UNTRACED)
        .unwrap()
        .unwrap();
    assert!(status.stopped());
    let time = Instant::now();
    assert!(check(&mut worker).is_err());
    assert!(time.elapsed() < Duration::from_secs(3));
    drop(worker);
    assert_eq!(
        rustix::process::test_kill_process(pid),
        Err(rustix::io::Errno::SRCH)
    );
}
