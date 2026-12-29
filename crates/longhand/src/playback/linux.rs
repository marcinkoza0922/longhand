//! Spawn a confined worker, then send a validated descriptor over its private socket.
use super::*;
use anyhow::{Context as _, Result, bail, ensure};
use rustix::{fs::*, net::*};
use std::fs::File;
use std::{
    io::{BufRead, BufReader, IoSlice, Read, Write},
    mem::MaybeUninit,
    os::{
        fd::{AsFd, OwnedFd},
        unix::{fs::MetadataExt, net::UnixStream},
    },
    process::{Child, Command, Stdio},
    sync::Mutex,
    thread,
};

pub(super) fn open(root: &Path, path: &str) -> Result<(File, Stamp)> {
    let source = longhand_core::items::links::source(root, path)?;
    let file = File::from(openat2(
        CWD,
        &source,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?);
    let m = file.metadata()?;
    ensure!(m.is_file(), "Choose a regular recording file.");
    Ok((
        file,
        Stamp(
            m.dev(),
            m.ino(),
            m.len(),
            m.mtime(),
            m.mtime_nsec(),
            m.ctime(),
            m.ctime_nsec(),
        ),
    ))
}

fn helper() -> Result<PathBuf> {
    #[cfg(test)]
    if let Some(path) = std::env::var_os("LONGHAND_TEST_PLAYER") {
        return Ok(path.into());
    }
    Ok(std::env::current_exe()?.with_file_name("longhand-player"))
}
struct Worker {
    socket: BufReader<UnixStream>,
    child: Child,
}
impl Drop for Worker {
    fn drop(&mut self) {
        // The worker may already have closed the socket or exited.
        self.socket
            .get_ref()
            .shutdown(std::net::Shutdown::Both)
            .ok();
        for _ in 0..50 {
            if self.child.try_wait().ok().flatten().is_some() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        self.child.kill().ok();
        self.child.wait().ok();
    }
}
impl Worker {
    fn start(file: &File, ext: &str, session: &Shared) -> Result<Self> {
        let bin = helper()?;
        ensure!(
            bin.is_file(),
            "Install longhand-player beside Longhand to play recordings."
        );
        let (local, remote) = UnixStream::pair()?;
        {
            let mut channels = session.channels.lock().unwrap_or_else(|e| e.into_inner());
            ensure!(!session.stopped(), "Playback cancelled.");
            channels.push(local.try_clone()?);
        }
        local.set_read_timeout(Some(Duration::from_secs(10)))?;
        local.set_write_timeout(Some(Duration::from_secs(1)))?;
        let child = isolation::command(&bin)?
            .stdin(OwnedFd::from(remote.try_clone()?))
            .stdout(OwnedFd::from(remote))
            .spawn()
            .context("Install Bubblewrap to isolate playback")?;
        let mut w = Self {
            socket: BufReader::new(local),
            child,
        };
        ensure!(
            w.line()
                .context("Could not start the isolated player")?
                .trim()
                == "LH1",
            "Update the playback package."
        );
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let fds = [file.as_fd()];
        let mut ancillary = SendAncillaryBuffer::new(&mut space);
        ensure!(
            ancillary.push(SendAncillaryMessage::ScmRights(&fds)),
            "Cannot attach recording"
        );
        sendmsg(
            w.socket.get_ref(),
            &[IoSlice::new(&[1])],
            &mut ancillary,
            SendFlags::NOSIGNAL,
        )?;
        writeln!(w.socket.get_mut(), "{ext}")?;
        Ok(w)
    }
    fn line(&mut self) -> Result<String> {
        let mut line = String::new();
        (&mut self.socket).take(4096).read_line(&mut line)?;
        ensure!(
            line.ends_with('\n'),
            "Player disconnected or invalid reply."
        );
        if let Some(msg) = line.strip_prefix("error ") {
            bail!("{}", msg.trim())
        }
        Ok(line)
    }
    fn bytes(&mut self, size: usize) -> Result<Vec<u8>> {
        let mut data = vec![0; size];
        self.socket.read_exact(&mut data)?;
        Ok(data)
    }
}
pub(super) fn digest(file: &File, shared: &Shared) -> Result<String> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ensure!(!shared.stopped(), "Cancelled");
    let mut w = Worker::start(file, "digest", shared)?;
    while !shared.stopped() {
        let line = w.line()?;
        if line.trim() == "progress" {
            continue;
        }
        let hash = line
            .trim()
            .strip_prefix("digest ")
            .context("Missing digest")?;
        ensure!(blake3::Hash::from_hex(hash).is_ok(), "Invalid digest");
        return Ok(hash.into());
    }
    bail!("Cancelled")
}

struct Output(Child);
impl Drop for Output {
    fn drop(&mut self) {
        // Closing an already failed device is harmless.
        self.0.kill().ok();
        self.0.wait().ok();
    }
}
impl Output {
    fn start() -> Result<Self> {
        let output = Self(
            Command::new("/usr/bin/paplay")
                .args([
                    "--raw",
                    "--format=float32le",
                    "--rate=48000",
                    "--channels=2",
                    "--latency-msec=30",
                    "--client-name=Longhand",
                ])
                .stdin(Stdio::piped())
                .spawn()
                .context("Install paplay for sound")?,
        );
        let pipe = output.0.stdin.as_ref().context("Audio output closed")?;
        fcntl_setfl(pipe, fcntl_getfl(pipe)? | OFlags::NONBLOCK)?;
        Ok(output)
    }
    fn write(&mut self, mut data: Vec<u8>, volume: u8, s: &Shared, seq: u64) -> Result<()> {
        for frame in data.as_chunks_mut::<4>().0 {
            let sample = f32::from_le_bytes(*frame);
            ensure!(sample.is_finite(), "Invalid audio sample");
            frame
                .copy_from_slice(&(sample.clamp(-1., 1.) * f32::from(volume) / 100.).to_le_bytes());
        }
        let pipe = self.0.stdin.as_mut().context("Audio output closed")?;
        let start = Instant::now();
        let mut rest = data.as_slice();
        while !rest.is_empty() && !s.stopped() && s.lock().command.seq == seq {
            ensure!(
                start.elapsed() < Duration::from_millis(200),
                "The sound device stopped responding."
            );
            match pipe.write(rest) {
                Ok(0) => bail!("Audio output closed"),
                Ok(n) => rest = rest.get(n..).context("Invalid audio write")?,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(2))
                }
                Err(e) => {
                    return Err(e).context("Audio output unavailable. Check the sound device.");
                }
            }
        }
        Ok(())
    }
    fn finish(mut self) -> Result<()> {
        drop(self.0.stdin.take());
        for _ in 0..100 {
            if let Some(status) = self.0.try_wait()? {
                ensure!(
                    status.success(),
                    "Audio output unavailable. Check the sound device."
                );
                return Ok(());
            }
            thread::sleep(Duration::from_millis(2));
        }
        bail!("The sound device stopped responding.")
    }
}

pub(super) fn decode(file: File, ext: &str, s: Arc<Shared>) -> Result<()> {
    let mut w = Worker::start(&file, ext, &s)?;
    let header = w.line()?;
    let fields = header.split_whitespace().collect::<Vec<_>>();
    let ["ready", ms, a, v, n] = fields.as_slice() else {
        bail!("Invalid player greeting")
    };
    let duration = ms.parse::<u64>()?;
    let count = n.parse::<usize>()?;
    ensure!(
        duration > 0 && duration <= u64::MAX / 1_000_000 && count <= 16,
        "Unsupported recording length or track count"
    );
    let has_audio = *a == "1";
    ensure!(has_audio || *v == "1", "No supported tracks");
    {
        let mut state = s.lock();
        state.duration = duration;
        state.received = Instant::now();
        state.labels = (1..=count).map(|i| format!("Track {i}")).collect();
        state.cues = vec![None; count];
    }
    let mut writer = w.socket.get_ref().try_clone()?;
    let sender = s.clone();

    thread::spawn(move || {
        let mut sent = 0;
        let mut visible = true;
        while !sender.stopped() {
            let (cmd, show, stall) = {
                let state = sender.lock();
                (
                    state.command,
                    state.visible,
                    state.received.elapsed() > Duration::from_secs(6),
                )
            };
            if stall {
                sender.fail("The player stopped responding. Retry playback.".into());
                break;
            }
            if cmd.seq != sent {
                sent = cmd.seq;
                if writeln!(
                    writer,
                    "{} {} {} {} {} {}",
                    sent,
                    u8::from(cmd.play),
                    cmd.position,
                    f64::from(cmd.rate) / 100.,
                    cmd.end.unwrap_or(0),
                    cmd.repeat.map_or_else(|| "-".into(), |x| x.to_string())
                )
                .is_err()
                {
                    break;
                }
            }
            if show != visible {
                visible = show;
                if writeln!(writer, "{}", if show { "show" } else { "hide" }).is_err() {
                    break;
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
        // Closing the control channel also wakes the reader.
        writer.shutdown(std::net::Shutdown::Both).ok();
    });
    let mut sound: Option<Output> = None;
    let mut generation = 0;
    while !s.stopped() {
        let line = w.line()?;
        let parts = line.split_whitespace().collect::<Vec<_>>();
        if let ["lang", ix, lang] = parts.as_slice() {
            if let Some(label) = s.lock().labels.get_mut(ix.parse::<usize>()?)
                && label.len() < 12
                && lang.len() <= 12
                && lang.bytes().all(|b| b.is_ascii_alphabetic())
            {
                label.push_str(&format!(" · {lang}"));
            }
            continue;
        }
        let seq = parts.get(1).context("Missing generation")?.parse::<u64>()?;
        let (active, volume) = {
            let state = s.lock();
            (seq == state.command.seq, state.volume)
        };
        if generation != seq {
            sound = None;
            generation = seq;
        }
        match parts.as_slice() {
            ["time", _, ms, _] | ["end", _, ms] | ["miss", _, ms] => {
                let mut state = s.lock();
                if seq != state.command.seq {
                    continue;
                }
                let at = ms.parse::<u64>()?;
                ensure!(at <= duration, "Invalid playback position");
                let playing = parts.get(3) == Some(&"1");
                state.received = Instant::now();
                state.sample = Some((at, playing));
                if !playing {
                    state.command.play = false;
                }
                if parts.first() == Some(&"miss") {
                    state.warning = Some(format!(
                        "Seek settled at {}. Looping stopped.",
                        longhand_core::research::media::time(at)
                    ));
                    state.command.repeat = None;
                }
                drop(state);
                if !playing
                    && let Some(out) = sound.take()
                    && parts.first() == Some(&"end")
                {
                    out.finish()?;
                }
            }
            ["pcm", _, len, _] => {
                let size = len.parse::<usize>()?;
                ensure!(
                    has_audio && size <= 38400 && size % 8 == 0,
                    "Invalid audio length"
                );
                let bytes = w.bytes(size)?;
                if active && s.lock().command.play {
                    if sound.is_none() {
                        sound = Some(Output::start()?);
                    }
                    if let Some(out) = &mut sound {
                        out.write(bytes, volume, &s, seq)?;
                    }
                }
            }
            ["frame", _, width, height] => {
                let (width, height) = (width.parse::<u32>()?, height.parse::<u32>()?);
                ensure!(
                    (1..=1280).contains(&width) && (1..=720).contains(&height),
                    "Invalid frame size"
                );
                let data = w.bytes(usize::try_from(width * height * 4)?)?;
                let mut state = s.lock();
                if seq == state.command.seq && state.visible {
                    state.frame = Some((width, height, data));
                }
            }
            ["cue", _, ix, end, len] => {
                let size = len.parse::<usize>()?;
                ensure!(size <= 16384, "Subtitle too long");
                let text = String::from_utf8(w.bytes(size)?)?;
                if active && let Some(slot) = s.lock().cues.get_mut(ix.parse::<usize>()?) {
                    *slot = Some((end.parse()?, text));
                }
            }
            _ => bail!("Unknown playback reply"),
        }
    }
    Ok(())
}
