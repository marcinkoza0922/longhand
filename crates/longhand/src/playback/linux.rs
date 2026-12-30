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
    process::Child,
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

pub(super) fn helper() -> Result<PathBuf> {
    #[cfg(test)]
    if let Some(path) = std::env::var_os("LONGHAND_TEST_PLAYER") {
        return Ok(path.into());
    }
    Ok(std::env::current_exe()?.with_file_name("longhand-player"))
}
pub(super) struct Worker {
    pub(super) socket: BufReader<UnixStream>,
    pub(super) child: Child,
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
impl Shared {
    pub(super) fn pair(&self, role: &'static str) -> Result<(UnixStream, UnixStream)> {
        let (local, remote) = UnixStream::pair()?;
        {
            let mut channels = self.channels.lock().unwrap_or_else(|e| e.into_inner());
            ensure!(!self.stopped(), "Playback cancelled.");
            channels.insert(role, local.try_clone()?);
        }
        Ok((local, remote))
    }
}
impl Worker {
    fn start(file: &File, ext: &str, session: &Shared) -> Result<Self> {
        let bin = helper()?;
        ensure!(
            bin.is_file(),
            "Install longhand-player beside Longhand to play recordings."
        );
        let (local, remote) = session.pair(if ext == "digest" { "digest" } else { "decoder" })?;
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
                == "LH3",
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
// A playing pane can take priority over a paused pane. Drop and reap the
// old helper before releasing the slot. Its partial hash is never published.
static DIGEST: Mutex<()> = Mutex::new(());
static WAITING: Mutex<Vec<std::sync::Weak<Shared>>> = Mutex::new(Vec::new());

struct Request<'a>(&'a Arc<Shared>);
impl Drop for Request<'_> {
    fn drop(&mut self) {
        WAITING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|w| !w.ptr_eq(&Arc::downgrade(self.0)));
    }
}

fn yield_digest(shared: &Shared) -> bool {
    if shared.lock().playing() {
        return false;
    }
    WAITING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .filter_map(std::sync::Weak::upgrade)
        .any(|s| !s.stopped() && s.lock().playing())
}

pub(super) fn digest(file: &File, shared: &Arc<Shared>) -> Result<String> {
    let _request = Request(shared);
    WAITING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(Arc::downgrade(shared));
    let mut waiting = Instant::now();
    while !shared.stopped() {
        if !yield_digest(shared)
            && let Ok(_guard) = DIGEST.try_lock()
        {
            if let Some(hash) = hash_file(file, shared)? {
                return Ok(hash);
            }
            waiting = Instant::now();
        }
        ensure!(
            waiting.elapsed() < Duration::from_secs(10),
            "The recording drive is busy. Retry when it responds."
        );
        thread::sleep(Duration::from_millis(20));
    }
    bail!("Cancelled")
}

fn hash_file(file: &File, shared: &Shared) -> Result<Option<String>> {
    let mut w = Worker::start(file, "digest", shared)?;
    while !shared.stopped() {
        let line = w.line().inspect_err(|_| {
            shared.fail(
                "Could not finish checking the recording. Retry when the drive responds.".into(),
            );
        })?;
        if line.trim() == "progress" {
            if yield_digest(shared) {
                return Ok(None);
            }
            continue;
        }
        let hash = line
            .trim()
            .strip_prefix("digest ")
            .context("Missing digest")?;
        ensure!(blake3::Hash::from_hex(hash).is_ok(), "Invalid digest");
        return Ok(Some(hash.into()));
    }
    bail!("Cancelled")
}

use super::audio::Output;
pub(super) fn decode(file: File, ext: &str, s: Arc<Shared>) -> Result<()> {
    let mut w = Worker::start(&file, ext, &s)?;
    let mut header = w.line()?;
    let mut cover = None;
    if let ["cover", width, height] = header.split_whitespace().collect::<Vec<_>>().as_slice() {
        let (width, height) = (width.parse::<u32>()?, height.parse::<u32>()?);
        ensure!(
            (1..=512).contains(&width) && (1..=512).contains(&height),
            "Invalid cover size"
        );
        cover = Some((
            width,
            height,
            w.bytes(usize::try_from(width * height * 4)?)?,
        ));
        header = w.line()?;
    }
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
        state.has_audio = has_audio;
        state.has_video = *v == "1";
        if !state.has_video {
            state.frame = cover;
        }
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
            let (cmd, show, stall, feedback) = {
                let mut state = sender.lock();
                (
                    state.command,
                    state.visible,
                    state.received.elapsed() > Duration::from_secs(6),
                    state.feedback.take(),
                )
            };
            if stall {
                sender.fail("The player stopped responding. Retry playback.".into());
                break;
            }
            // A paused seek has just one preroll frame. Hide before seeking
            // so the decoder can keep it until the pane is shown again.
            if show != visible {
                visible = show;
                if writeln!(writer, "{}", if show { "show" } else { "hide" }).is_err() {
                    break;
                }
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
            if let Some((cycle, heard, time)) = feedback {
                let now = heard
                    .saturating_add(i64::try_from(time.elapsed().as_micros()).unwrap_or_default());
                if writeln!(writer, "heard {sent} {cycle} {now}").is_err() {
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
    let mut cycle = 0;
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
        if generation != seq {
            sound = None;
            generation = seq;
            cycle = 0;
        }
        match parts.as_slice() {
            ["time", _, ms, _] | ["end", _, ms] | ["miss", _, ms] => {
                if parts.first() == Some(&"end")
                    && let Some(out) = sound.take()
                {
                    out.finish()?;
                }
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
                    state.clear_range();
                } else if parts.first() == Some(&"end") {
                    state.clear_range();
                }
            }
            ["loop", _, lap] => {
                cycle = lap.parse()?;
                let mut state = s.lock();
                if seq == state.command.seq {
                    state.cues.fill(None);
                }
            }
            ["pcm", _, len, time] => {
                let size = len.parse::<usize>()?;
                ensure!(
                    has_audio && size <= 38400 && size % 8 == 0,
                    "Invalid audio length"
                );
                let bytes = w.bytes(size)?;
                let active = {
                    let state = s.lock();
                    seq == state.command.seq && state.playing()
                };
                if active {
                    if sound.is_none() {
                        sound = Some(Output::start(s.clone(), seq));
                    }
                    if let Some(out) = &mut sound {
                        let running = time.parse::<u64>()?;
                        ensure!(
                            running <= duration * 2000 + 1_000_000,
                            "Invalid audio timestamp"
                        );
                        out.write(&bytes, running, cycle)?;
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
                let mut state = s.lock();
                if seq == state.command.seq
                    && let Some(slot) = state.cues.get_mut(ix.parse::<usize>()?)
                {
                    *slot = Some((end.parse()?, text));
                }
            }
            _ => bail!("Unknown playback reply"),
        }
    }
    Ok(())
}
