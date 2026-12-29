//! Isolated Linux playback worker. The parent owns audio output and file grants.
#![forbid(unsafe_code)]
mod cover;
mod graph;
mod output;
use anyhow::{Context, Result, bail, ensure};
use gst::{ClockTime as Time, State, prelude::*};
use rustix::{
    net::*,
    process::{Resource, Rlimit, setrlimit},
};
use std::{
    io::{self, BufRead, BufReader, IoSliceMut, Write},
    mem::MaybeUninit,
    os::unix::net::UnixStream,
    sync::mpsc,
    time::{Duration, Instant},
};

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--check")) {
        if let Err(e) = graph::check() {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--output")) {
        if let Err(e) = output::run() {
            eprintln!("Audio output failed. {e}");
            std::process::exit(1);
        }
        return;
    }
    if let Err(e) = run() {
        // Nothing can receive an error after the parent disconnects.
        writeln!(
            io::stdout(),
            "error {}",
            e.to_string().replace(['\r', '\n'], " ")
        )
        .ok();
    }
}

fn run() -> Result<()> {
    let limit = Some(2 * 1024 * 1024 * 1024);
    setrlimit(
        Resource::As,
        Rlimit {
            current: limit,
            maximum: limit,
        },
    )?;
    let socket = UnixStream::from(rustix::io::dup(io::stdin())?);
    println!("LH3");
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = RecvAncillaryBuffer::new(&mut space);
    let mut token = [0];
    recvmsg(
        &socket,
        &mut [IoSliceMut::new(&mut token)],
        &mut control,
        RecvFlags::CMSG_CLOEXEC,
    )?;
    let Some(RecvAncillaryMessage::ScmRights(mut rights)) = control.drain().next() else {
        bail!("No recording supplied")
    };
    let file = rights.next().context("Missing descriptor")?;
    rustix::stdio::dup2_stdin(&file)?;
    let mut input = BufReader::new(socket);
    let mut ext = String::new();
    input.read_line(&mut ext)?;
    if ext.trim() == "digest" {
        rustix::process::nice(10)?;
        use std::os::unix::fs::FileExt;
        let mut hash = blake3::Hasher::new();
        let mut bytes = vec![0; 256 * 1024];
        let source = std::fs::File::from(file);
        let mut offset = 0;
        loop {
            let count = source.read_at(&mut bytes, offset)?;
            if count == 0 {
                break;
            }
            hash.update(bytes.get(..count).context("Invalid read")?);
            offset += u64::try_from(count)?;
            println!("progress");
            std::thread::yield_now();
        }
        println!("digest {}", hash.finalize());
        return Ok(());
    }
    gst::init()?;
    let (pipe, tracks) = graph::open(ext.trim())?;
    let (tx, rx) = mpsc::sync_channel(8);
    std::thread::spawn(move || {
        for line in input.lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let result = drive(&pipe, tracks, rx);
    pipe.set_state(State::Null)?;
    result
}
fn position(p: &gst::Pipeline) -> Result<u64> {
    Ok(p.query_position::<Time>()
        .context("No playback position")?
        .mseconds())
}
fn seek(p: &gst::Pipeline, ms: u64, rate: f64, end: Option<u64>) -> Result<()> {
    use gst::{SeekFlags as F, SeekType as T};
    p.seek(
        rate,
        F::FLUSH | F::ACCURATE,
        T::Set,
        Time::from_mseconds(ms),
        T::Set,
        end.map(Time::from_mseconds),
    )?;
    let (result, _, _) = p.state(Time::from_seconds(5));
    ensure!(result? != gst::StateChangeSuccess::Async, "Seek timed out");
    Ok(())
}
fn drive(p: &gst::Pipeline, t: graph::Tracks, rx: mpsc::Receiver<String>) -> Result<()> {
    let bus = p.bus().context("Missing bus")?;
    let duration = p
        .query_duration::<Time>()
        .context("Unknown recording duration")?
        .mseconds();
    ensure!(duration > 0, "Empty recording");
    if t.video.is_none()
        && let Some(art) = t.audio.as_ref().and_then(cover::read)
    {
        println!("cover {} {}", art.width(), art.height());
        io::stdout().write_all(art.as_raw())?;
    }
    seek(p, 0, 1., None)?;
    println!(
        "ready {duration} {} {} {}",
        u8::from(t.audio.is_some()),
        u8::from(t.video.is_some()),
        t.text.len()
    );
    for (ix, sink) in t.text.iter().enumerate() {
        if let Some(tag) = sink
            .static_pad("sink")
            .and_then(|pad| pad.sticky_event::<gst::event::Tag>(0))
            && let Some(lang) = tag.tag().get::<gst::tags::LanguageCode>()
        {
            println!(
                "lang {ix} {}",
                lang.get()
                    .chars()
                    .filter(char::is_ascii_alphabetic)
                    .take(12)
                    .collect::<String>()
            );
        }
    }
    let mut seq = 0u64;
    let mut playing = false;
    let mut hidden = false;
    let mut preroll = true;
    let mut last = None;
    let mut stop = None;
    let mut repeat = None;
    let mut rate = 1.;
    let mut output = io::stdout().lock();
    let mut cycle = 0u64;
    let mut origin = 0;
    let mut clock = None;
    let offset = |us: i64| {
        for sink in t.video.iter().chain(t.text.iter()) {
            sink.set_property("ts-offset", us * 1000);
        }
    };
    loop {
        let mut command = None;
        loop {
            match rx.try_recv() {
                Ok(line) if line == "close" => return Ok(()),
                Ok(line) if line == "hide" => hidden = true,
                Ok(line) if line == "show" => {
                    hidden = false;
                    preroll = true;
                }
                Ok(line) if line.starts_with("heard ") => {
                    let fields: Vec<_> = line.split_whitespace().collect();
                    let ["heard", generation, lap, elapsed] = fields.as_slice() else {
                        bail!("Invalid clock")
                    };
                    if playing && generation.parse::<u64>()? == seq && lap.parse::<u64>()? == cycle
                    {
                        let heard = elapsed.parse::<i64>()?;
                        let running =
                            i64::try_from(p.current_running_time().unwrap_or_default().useconds())?;
                        let delay = (running - heard).clamp(-200_000, 200_000);
                        offset(delay);
                        clock = Some((heard, Instant::now()));
                    }
                }
                Ok(line) => command = Some(line),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
            }
        }
        if let Some(cmd) = command {
            let mut fields = cmd.split_whitespace();
            let mut next = || fields.next().context("Missing playback parameter");
            seq = next()?.parse()?;
            playing = next()? == "1";
            let start = next()?.parse::<u64>()?.min(duration);
            rate = next()?.parse()?;
            stop = next()?
                .parse::<u64>()
                .ok()
                .filter(|v| *v > start && *v <= duration);
            repeat = next()?
                .parse::<u64>()
                .ok()
                .filter(|v| stop.is_some_and(|e| e.saturating_sub(*v) >= 500));
            clock = None;
            cycle = 0;
            origin = start;
            offset(0);
            p.set_state(State::Paused)?;
            seek(p, start, rate, stop)?;
            let actual = position(p)?;
            if actual.abs_diff(start) > 100 {
                playing = false;
                repeat = None;
                writeln!(output, "miss {seq} {actual}")?;
            }
            if playing {
                p.set_state(State::Playing)?;
            }
            preroll = true;
            last = None;
        }
        let mut finished = false;
        for msg in bus.iter() {
            match msg.view() {
                gst::MessageView::Error(e) => bail!("{}", e.error()),
                gst::MessageView::Eos(_) => finished = true,
                _ => {}
            }
        }
        // Immediately after a flushing seek, a sink can still report the
        // previous segment's end. Use the new segment's running time until
        // the first device feedback arrives, and across gaps in sound.
        let at = if playing {
            let elapsed = clock
                .filter(|(_, at)| at.elapsed() < Duration::from_millis(200))
                .map(|(heard, at)| {
                    let us = heard.saturating_add(
                        i64::try_from(at.elapsed().as_micros()).unwrap_or_default(),
                    );
                    u64::try_from(us).unwrap_or_default()
                })
                .unwrap_or_else(|| p.current_running_time().unwrap_or_default().useconds());
            origin
                .saturating_add((elapsed as f64 * rate / 1000.) as u64)
                .min(stop.unwrap_or(duration))
        } else {
            position(p)?.min(duration)
        };
        if playing && (finished || at >= stop.unwrap_or(duration)) {
            if let Some(start) = repeat {
                cycle += 1;
                clock = None;
                origin = start;
                writeln!(output, "loop {seq} {cycle}")?;
                seek(p, start, rate, stop)?;
                ensure!(
                    position(p)?.abs_diff(start) <= 40,
                    "Loop seek missed its start"
                );
            } else {
                playing = false;
                p.set_state(State::Paused)?;
                writeln!(output, "end {seq} {}", stop.unwrap_or(duration))?;
            }
            last = Some(Instant::now());
        }
        if last.is_none_or(|time: Instant| {
            time.elapsed() >= Duration::from_millis(if playing { 30 } else { 500 })
        }) {
            writeln!(output, "time {seq} {} {}", at, u8::from(playing))?;
            last = Some(Instant::now());
        }
        if playing && let Some(audio) = &t.audio {
            while let Some(sample) = audio.try_pull_sample(Time::ZERO) {
                let buffer = sample.buffer().context("Missing audio")?;
                let data = buffer.map_readable()?;
                let running = sample
                    .segment()
                    .and_then(|s| s.downcast_ref::<Time>())
                    .and_then(|s| s.to_running_time(buffer.pts()?))
                    .context("Missing audio timestamp")?
                    .useconds();
                for (i, chunk) in data.chunks(38400).enumerate() {
                    writeln!(
                        output,
                        "pcm {seq} {} {}",
                        chunk.len(),
                        running + u64::try_from(i)? * 100_000
                    )?;
                    output.write_all(chunk)?;
                }
            }
        }
        if let Some(video) = &t.video
            && (playing || (preroll && !hidden))
        {
            let frame = if playing {
                video.try_pull_sample(Time::ZERO)
            } else {
                video.try_pull_preroll(Time::ZERO)
            };
            if let Some(sample) = frame
                && !hidden
            {
                preroll = false;
                let caps = sample
                    .caps()
                    .and_then(|c| c.structure(0))
                    .context("Missing frame dimensions")?;
                let w = caps.get::<i32>("width")?;
                let h = caps.get::<i32>("height")?;
                let pixels = sample.buffer().context("Missing picture")?.map_readable()?;
                ensure!(
                    pixels.len() == usize::try_from(w * h * 4)?,
                    "Unexpected picture stride"
                );
                writeln!(output, "frame {seq} {w} {h}")?;
                output.write_all(&pixels)?;
            }
        }
        for (ix, sink) in t.text.iter().enumerate() {
            if let Some(sample) = sink.try_pull_sample(Time::ZERO) {
                let buffer = sample.buffer().context("Missing subtitle")?;
                let data = buffer.map_readable()?;
                if data.len() <= 16384 && std::str::from_utf8(&data).is_ok() {
                    let end = buffer.pts().unwrap_or_default().mseconds().saturating_add(
                        buffer
                            .duration()
                            .unwrap_or(Time::from_seconds(3))
                            .mseconds(),
                    );
                    writeln!(output, "cue {seq} {ix} {end} {}", data.len())?;
                    output.write_all(&data)?;
                }
            }
        }
        output.flush()?;
        std::thread::sleep(Duration::from_millis(if playing { 3 } else { 12 }));
    }
}
