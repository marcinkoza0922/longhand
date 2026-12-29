//! Opt-in end-to-end clock test with a dedicated PulseAudio monitor and flash/tone fixture.
use super::*;
use std::{
    io::Read,
    process::{Child, Command, Stdio},
    thread,
};

struct Monitor(Child);
impl Drop for Monitor {
    fn drop(&mut self) {
        // The server may have already closed the monitor.
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

#[test]
fn flash_and_tone() {
    let Ok(sink) = std::env::var("LONGHAND_TEST_SINK") else {
        return;
    };
    assert_eq!(std::env::var("PULSE_SINK").unwrap(), sink);
    let fixtures = PathBuf::from(std::env::var_os("LONGHAND_PLAYBACK_FIXTURES").unwrap());
    for name in ["test.mp4", "opus.mp4", "mp3.mp4", "vorbis.webm"] {
        let source = fixtures.join(name);
        if name == "test.mp4" || source.exists() {
            eprintln!("Checking sound in {name}");
            check_video(&sink, &source).unwrap();
        }
    }
}

fn check_video(sink: &str, source: &Path) -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    std::fs::create_dir(root.path().join("research"))?;
    let path = format!(
        "research/{}",
        source.file_name().expect("fixture name").to_string_lossy()
    );
    std::fs::copy(source, root.path().join(&path))?;
    let session = Session::start(root.path().into(), path, Default::default());
    let mut monitor = Monitor(
        Command::new("parec")
            .args([
                "--raw",
                "--rate=48000",
                "--channels=1",
                "--format=s16le",
                "--latency-msec=10",
                "--process-time-msec=5",
                "--device",
                &format!("{sink}.monitor"),
            ])
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut pcm = monitor.0.stdout.take().expect("piped monitor");
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut data = [0; 480];
        let mut sound = false;
        while pcm.read_exact(&mut data).is_ok() {
            let next = data
                .as_chunks::<2>()
                .0
                .iter()
                .any(|v| i16::from_le_bytes(*v).unsigned_abs() > 100);
            if next && !sound && tx.send(Instant::now()).is_err() {
                break;
            }
            sound = next;
        }
    });
    let start = Instant::now();
    for rate in [100, 150] {
        let mut white = false;
        let mut flashes = vec![];
        let mut tones = vec![];
        let mut started = false;
        loop {
            thread::sleep(Duration::from_millis(3));
            let mut state = session.state();
            assert!(state.error.is_none(), "{:?}", state.error);
            assert!(start.elapsed() < Duration::from_secs(20));
            if !started && state.capture().is_some() && state.digest.is_some() {
                assert!(state.has_audio);
                state.speed(rate);
                state.range(500, 3500, false);
                started = true;
            }
            if !started {
                continue;
            }
            if let Some((_, _, data)) = state.frame.take() {
                let bright = data.first().is_some_and(|byte| *byte > 200);
                if bright && !white {
                    flashes.push(Instant::now());
                }
                white = bright;
            }
            for time in rx.try_iter() {
                if tones
                    .last()
                    .is_none_or(|(last, _)| time.duration_since(*last) > Duration::from_millis(300))
                {
                    tones.push((time, state.position()));
                }
            }
            if !state.playing() {
                break;
            }
        }
        assert_eq!(flashes.len(), 3);
        assert_eq!(tones.len(), 3);
        for (ix, (flash, (tone, at))) in flashes.into_iter().zip(tones).enumerate() {
            let gap = flash.duration_since(tone).max(tone.duration_since(flash));
            eprintln!(
                "{rate}% pulse {}: picture gap {gap:?}, clock {at} ms",
                ix + 1
            );
            assert!(gap < Duration::from_millis(100));
            assert!(at.abs_diff((ix as u64 + 1) * 1000) < 150);
        }
    }

    if !source.ends_with("test.mp4") {
        return Ok(());
    }
    // Loop across a single pulse. Compare output intervals to the requested
    // segment duration, including the time spent seeking back to its start.
    for rate in [100, 150] {
        {
            let mut state = session.state();
            state.speed(rate);
            state.range(500, 1500, true);
        }
        let mut last = rx.recv_timeout(Duration::from_secs(3))?;
        for _ in 0..3 {
            let now = loop {
                let now = rx.recv_timeout(Duration::from_secs(2))?;
                if now.duration_since(last) > Duration::from_millis(300) {
                    break now;
                }
            };
            let interval = now.duration_since(last);
            eprintln!("{rate}% loop interval {interval:?}");
            assert!(
                interval.abs_diff(Duration::from_micros(100_000_000 / u64::from(rate)))
                    < Duration::from_millis(50)
            );
            last = now;
        }
        session.state().seek(500, false);
        thread::sleep(Duration::from_millis(300));
        assert!(!session.state().playing());
    }
    Ok(())
}

#[test]
fn embedded_covers() {
    let Some(folder) = std::env::var_os("LONGHAND_PLAYBACK_FIXTURES") else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("research")).unwrap();
    for ext in ["mp3", "m4a", "flac", "ogg"] {
        let source = Path::new(&folder).join(format!("cover.{ext}"));
        if !source.exists() {
            continue;
        }
        let path = format!("research/cover.{ext}");
        std::fs::copy(source, root.path().join(&path)).unwrap();
        let session = Session::start(root.path().into(), path, Default::default());
        let start = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(20));
            let s = session.state();
            assert!(s.error.is_none(), "{ext} {:?}", s.error);
            assert!(start.elapsed() < Duration::from_secs(15));
            if s.ready() {
                assert!(!s.has_video);
                let (w, h, bytes) = s
                    .frame
                    .as_ref()
                    .unwrap_or_else(|| panic!("missing cover for {ext}"));
                assert!(*w <= 512 && *h <= 512);
                assert_eq!(bytes.len() as u32, w * h * 4);
                break;
            }
        }
    }
}
