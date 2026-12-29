//! Per-pane session. Worker threads publish only the most recent frame and clock.
use longhand_core::num::LossyFrom as _;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
#[cfg(target_os = "linux")]
mod audio;
#[cfg(target_os = "linux")]
mod isolation;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(all(test, target_os = "linux"))]
mod monitor;
#[cfg(target_os = "linux")]
mod validation;
mod waveform;
#[cfg(target_os = "linux")]
pub use validation::source_worker;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp(u64, u64, u64, i64, i64, i64, i64);
#[derive(Clone, Copy, Default)]
struct Command {
    seq: u64,
    play: bool,
    position: u64,
    rate: u16,
    end: Option<u64>,
    repeat: Option<u64>,
}
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Resume {
    pub position: u64,
    pub rate: u16,
    pub volume: u8,
}
pub const RATES: [u16; 6] = [50, 75, 100, 125, 150, 200];
pub struct State {
    command: Command,
    last_confirmed: u64,
    volume_changed: bool,
    pub duration: u64,
    pub has_audio: bool,
    pub has_video: bool,
    pub waveform: waveform::Waveform,
    pub volume: u8,
    pub labels: Vec<String>,
    pub cues: Vec<Option<(u64, String)>>,
    pub frame: Option<(u32, u32, Vec<u8>)>,
    pub digest: Option<String>,
    pub source_size: Option<u64>,
    pub source_failed: bool,
    pending_digest: Option<String>,
    request: u64,
    confirmed: u64,
    pub error: Option<String>,
    pub warning: Option<String>,
    pub visible: bool,
    feedback: Option<(u64, i64, Instant)>,
    sample: Option<(u64, bool)>,
    received: Instant,
}
impl State {
    /// A deferred jump must yield to any later transport command.
    pub fn command_sequence(&self) -> u64 {
        self.command.seq
    }
    pub fn request_check(&mut self) -> u64 {
        self.request += 1;
        self.request
    }
    pub fn checked(&self, ticket: u64) -> bool {
        self.confirmed >= ticket
    }
    pub fn ready(&self) -> bool {
        self.error.is_none() && self.duration > 0
    }
    pub fn playing(&self) -> bool {
        self.ready() && self.command.play
    }
    pub fn looping(&self) -> bool {
        self.command.repeat.is_some()
    }
    pub fn rate(&self) -> u16 {
        self.command.rate
    }
    pub fn set_volume(&mut self, volume: u8) {
        self.volume = volume.min(100);
        self.volume_changed = true;
    }
    pub fn position(&self) -> u64 {
        let Some((at, running)) = self.sample else {
            return self.command.position;
        };
        let elapsed = if running {
            u64::lossy_from(self.received.elapsed().as_millis().min(150)) * u64::from(self.rate())
                / 100
        } else {
            0
        };
        at.saturating_add(elapsed)
            .min(self.command.end.unwrap_or(self.duration))
    }
    pub fn capture(&self) -> Option<u64> {
        (self.ready()
            && self.sample.is_some()
            && self.received.elapsed()
                < if self.playing() {
                    Duration::from_millis(150)
                } else {
                    Duration::from_secs(1)
                })
        .then(|| self.position())
    }
    pub fn resume(&self) -> Resume {
        Resume {
            position: self.sample.map_or(self.last_confirmed, |s| s.0),
            volume: self.volume,
            rate: self.rate(),
        }
    }
    pub fn restore(&mut self, r: Resume) -> Option<u64> {
        if !RATES.contains(&r.rate) || r.volume > 100 || r.position > self.duration {
            return None;
        }
        let position = if r.position == self.duration {
            0
        } else {
            r.position
        };
        if self.command.seq != 0 || self.volume_changed {
            return (position != 0).then_some(position);
        }
        self.volume = r.volume;
        self.command.rate = r.rate;
        self.seek(position, false);
        self.last_confirmed = position;
        None
    }
    pub fn speed(&mut self, rate: u16) {
        if RATES.contains(&rate) {
            let at = self.position();
            self.command.rate = rate;
            self.send(at, self.playing());
        }
    }
    pub fn range(&mut self, start: u64, end: u64, repeat: bool) {
        if start >= end || end > self.duration || repeat && end - start < 500 {
            return;
        }
        self.command.end = Some(end);
        self.command.repeat = repeat.then_some(start);
        self.send(start, true);
    }
    pub fn clear_range(&mut self) {
        self.command.end = None;
        self.command.repeat = None;
    }
    pub fn stop_range(&mut self) {
        if self.command.end.is_some() {
            let at = self.position();
            self.clear_range();
            self.send(at, self.playing());
        }
    }
    pub fn seek(&mut self, at: u64, play: bool) {
        if self.command.repeat.is_none_or(|start| at < start)
            || self.command.end.is_some_and(|end| at >= end)
        {
            self.clear_range();
        }
        self.send(at, play);
    }
    fn send(&mut self, at: u64, play: bool) {
        if !self.ready() {
            return;
        }
        self.feedback = None;
        if let Some((at, _)) = self.sample.take() {
            self.last_confirmed = at;
        }
        if self.has_video {
            self.frame = None;
        }
        self.waveform = Default::default();
        self.cues.fill(None);
        self.command.position = at.min(self.duration);
        self.command.play = play && at < self.duration;
        self.command.seq += 1;
    }
}
struct Shared {
    state: Mutex<State>,
    stop: AtomicBool,
    #[cfg(target_os = "linux")]
    channels: Mutex<std::collections::BTreeMap<&'static str, std::os::unix::net::UnixStream>>,
}
impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    fn cancel(&self) {
        self.stop.store(true, Ordering::Release);
        #[cfg(target_os = "linux")]
        {
            let mut channels = self.channels.lock().unwrap_or_else(|e| e.into_inner());
            for socket in channels.values() {
                // A worker that finished has already closed its side.
                socket.shutdown(std::net::Shutdown::Both).ok();
            }
            channels.clear();
        }
    }
    fn fail(&self, error: String) {
        if !self.stop.swap(true, Ordering::AcqRel) {
            self.cancel();
            let mut s = self.lock();
            s.error = Some(error);
            s.command.play = false;
            s.digest = None;
        }
    }
}
pub struct Session(Arc<Shared>);
impl Drop for Session {
    fn drop(&mut self) {
        self.0.cancel();
    }
}
impl Session {
    pub fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock()
    }
    fn idle() -> Arc<Shared> {
        Arc::new(Shared {
            stop: AtomicBool::new(false),
            #[cfg(target_os = "linux")]
            channels: Mutex::default(),
            state: Mutex::new(State {
                last_confirmed: 0,
                volume_changed: false,
                has_audio: false,
                has_video: false,
                waveform: Default::default(),
                command: Command {
                    rate: 100,
                    ..Default::default()
                },
                volume: 75,
                labels: vec![],
                cues: vec![],
                duration: 0,
                frame: None,
                digest: None,
                source_size: None,
                source_failed: false,
                pending_digest: None,
                request: 0,
                confirmed: 0,
                error: None,
                warning: None,
                visible: true,
                feedback: None,
                sample: None,
                received: Instant::now(),
            }),
        })
    }
    #[cfg(all(test, target_os = "linux"))]
    pub fn fixture(root: &Path, path: &str, ms: u64) -> Self {
        let shared = Self::idle();

        {
            let mut state = shared.lock();
            state.confirmed = u64::MAX;
            state.digest = Some(
                blake3::hash(&std::fs::read(root.join(path)).expect("read recording fixture"))
                    .to_hex()
                    .to_string(),
            );
            state.duration = 10000;
            state.has_audio = true;
            state.has_video = path.ends_with(".mp4") || path.ends_with(".webm");
            state.sample = Some((ms, false));
        }
        Self(shared)
    }
    pub fn start(root: PathBuf, path: String, slot: Arc<Mutex<()>>) -> Self {
        let shared = Self::idle();
        #[cfg(target_os = "linux")]
        {
            let group = shared.clone();
            std::thread::spawn(move || {
                if let Err(e) = validation::run(group.clone(), &root, &path, slot) {
                    group.fail(format!("{e:#}"))
                }
            });
        }
        #[cfg(not(target_os = "linux"))]
        shared.fail("Playback requires Linux.".into());
        Self(shared)
    }
}

pub fn verify(root: &Path, path: &str, stamp: Stamp) -> anyhow::Result<()> {
    #[cfg(target_os = "linux")]
    if linux::open(root, path)?.1 == stamp {
        return Ok(());
    }
    anyhow::bail!("The recording changed. Reopen it before saving.")
}
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    #[test]
    fn replacement_and_substituted_links_invalidate_marks() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let name = "research/interview.wav";
        let file = root.join(name);
        std::fs::create_dir(root.join("research")).unwrap();
        std::fs::write(&file, b"abc").unwrap();
        let (_, stamp) = linux::open(root, name).unwrap();
        verify(root, name, stamp).unwrap();
        let old = root.join("research/original.wav");
        std::fs::rename(&file, &old).unwrap();
        std::fs::write(&file, b"def").unwrap();
        assert!(verify(root, name, stamp).is_err());
        std::fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink(old, file).unwrap();
        assert!(linux::open(root, name).is_err());
    }

    #[test]
    fn pending_seeks_keep_the_last_confirmed_resume_point() {
        let session = Session(Session::idle());
        let mut state = session.state();
        state.duration = 8000;
        state.sample = Some((0, false));
        state.restore(Resume {
            position: 4500,
            volume: 30,
            rate: 100,
        });
        assert_eq!(state.resume().position, 4500);
        state.sample = Some((4600, true));
        state.seek(7000, false);
        state.seek(2000, false);
        assert_eq!(state.resume().position, 4600);
        assert_eq!(state.capture(), None);
    }

    #[test]
    fn changing_volume_during_verification_prevents_auto_resume() {
        let session = Session(Session::idle());
        let mut state = session.state();
        state.duration = 8000;
        state.set_volume(0);
        let saved = Resume {
            position: 4500,
            volume: 75,
            rate: 150,
        };
        assert_eq!(state.restore(saved), Some(4500));
        assert_eq!(state.volume, 0);
        assert_eq!(state.position(), 0);
        assert_eq!(state.rate(), 100);
        assert_eq!(
            state.restore(Resume {
                position: 8000,
                ..saved
            }),
            None
        );
    }

    #[test]
    fn late_verification_preserves_the_new_position() {
        let session = Session(Session::idle());
        let mut state = session.state();
        state.duration = 8000;
        state.seek(2300, true);
        assert_eq!(state.capture(), None);
        let saved = Resume {
            position: 5000,
            volume: 10,
            rate: 50,
        };
        assert_eq!(state.restore(saved), Some(5000));
        assert_eq!(state.position(), 2300);
        assert_eq!(state.rate(), 100);
        assert!(state.playing());
    }

    #[test]
    fn deselecting_a_loop_preserves_the_playhead_and_play_state() {
        let session = Session(Session::idle());
        let mut state = session.state();
        state.duration = 8000;
        state.range(1000, 2000, true);
        state.seek(1300, false);
        assert!(state.looping());
        let seq = state.command.seq;
        state.stop_range();
        assert!(!state.looping());
        assert_eq!(state.command.end, None);
        assert_eq!(state.command.seq, seq + 1);
        assert_eq!(state.position(), 1300);
        assert!(!state.playing());
    }

    #[test]
    fn isolated_recordings() {
        let Some(folder) = std::env::var_os("LONGHAND_PLAYBACK_FIXTURES") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("research")).unwrap();
        for ext in ["mp4", "webm", "ogg", "mp3", "wav", "flac", "m4a"] {
            let path = format!("research/test.{ext}");
            std::fs::copy(
                Path::new(&folder).join(format!("test.{ext}")),
                dir.path().join(&path),
            )
            .unwrap();
            let session = Session::start(dir.path().into(), path, Default::default());
            let start = Instant::now();
            let mut phase = 0;
            loop {
                std::thread::sleep(Duration::from_millis(20));
                let mut s = session.state();
                assert!(s.error.is_none(), "{ext} {:?}", s.error);
                assert!(
                    start.elapsed() < Duration::from_secs(15),
                    "{ext} phase {phase} {} {:?}",
                    s.position(),
                    s.sample
                );
                match phase {
                    0 if s.capture().is_some()
                        && s.digest.is_some()
                        && (s.frame.is_some() || !matches!(ext, "mp4" | "webm")) =>
                    {
                        s.seek(3456, true);
                        phase = 1;
                    }
                    1 if s.position() > 3756 => {
                        s.speed(150);
                        s.seek(1200, true);
                        phase = 2;
                    }
                    2 if s.capture().is_some_and(|n| (1600..3000).contains(&n)) => {
                        s.range(3000, 3600, false);
                        phase = 3;
                    }
                    3 if !s.playing() => {
                        assert!(s.position().abs_diff(3600) < 100);
                        s.range(2000, 2600, true);
                        phase = 4;
                    }
                    4 if s.position() > 2450 => phase = 5,
                    5 if s.position() < 2250 => {
                        assert!(s.playing() && s.looping());
                        s.seek(4000, false);
                        phase = 6;
                    }
                    6 if s.capture().is_some() => {
                        assert!(!s.looping() && !s.playing());
                        assert!(s.position().abs_diff(4000) < 100);
                        if !matches!(ext, "mp4" | "webm") {
                            break;
                        }
                        s.visible = false;
                        s.seek(5000, false);
                        phase = 7;
                    }
                    7 if s.capture().is_some() => {
                        assert!(s.frame.is_none());
                        s.visible = true;
                        phase = 8;
                    }
                    8 if s.frame.is_some() => break,
                    _ => {}
                }
            }
        }
    }
}
