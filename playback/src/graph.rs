//! Fixed local graphs. No filenames, metadata or user strings enter the parser.
use anyhow::{Context, Result, bail, ensure};
use gst::prelude::*;
use gstreamer_app::AppSink;
use std::sync::{Arc, Mutex};

const QUEUE: &str = "queue max-size-bytes=8388608 max-size-time=2000000000";
const SOUND: &str = "audioconvert ! audioresample ! audio/x-raw,format=F32LE,channels=2,rate=48000,layout=interleaved ! scaletempo ! appsink name=audio max-buffers=2 ts-offset=-50000000 sync=true wait-on-eos=false";
const VIDEO: &str = "videoconvert ! videoflip video-direction=auto ! videoscale add-borders=false ! videorate drop-only=true ! video/x-raw,format=BGRA,width=(int)[1,1280],height=(int)[1,720],framerate=(fraction)[0/1,30/1],pixel-aspect-ratio=1/1 ! appsink name=video max-buffers=1 drop=true sync=true wait-on-eos=false";

fn h264() -> &'static str {
    if gst::ElementFactory::find("avdec_h264").is_some() {
        "avdec_h264"
    } else {
        "openh264dec"
    }
}

#[derive(Default, Clone)]
pub struct Tracks {
    pub audio: Option<AppSink>,
    pub video: Option<AppSink>,
    pub text: Vec<AppSink>,
    error: Option<String>,
    complete: bool,
}
impl Tracks {
    fn connect(&mut self, pipeline: &gst::Pipeline, pad: &gst::Pad, container: &str) -> Result<()> {
        let caps = pad.current_caps().context("Missing stream type")?;
        let s = caps.structure(0).context("Empty stream")?;
        let (name, chain) = match (container, s.name().as_str()) {
            ("mp4", "video/x-h264") | ("webm", "video/x-vp9") if self.video.is_none() => {
                let w = s.get::<i32>("width")?;
                let h = s.get::<i32>("height")?;
                ensure!(
                    (1..=4096).contains(&w) && (1..=4096).contains(&h) && w * h <= 3840 * 2160,
                    "Video exceeds the picture limit"
                );
                let decoder = if container == "mp4" && h264() == "openh264dec" {
                    "h264parse config-interval=-1 ! video/x-h264,stream-format=byte-stream,alignment=au ! openh264dec"
                } else if container == "mp4" {
                    "h264parse ! avdec_h264 max-threads=2"
                } else {
                    "vp9dec threads=2"
                };
                ("video", format!("{decoder} ! {VIDEO}"))
            }
            ("mp4" | "m4a", "audio/mpeg")
                if self.audio.is_none() && s.get::<i32>("mpegversion") == Ok(4) =>
            {
                ("audio", format!("aacparse ! avdec_aac ! {SOUND}"))
            }
            ("mp4", "audio/mpeg")
                if self.audio.is_none() && s.get::<i32>("mpegversion") == Ok(1) =>
            {
                // qtdemux can omit the layer. Verify it after parsing.
                (
                    "audio",
                    format!("mpegaudioparse ! audio/mpeg,layer=3 ! mpg123audiodec ! {SOUND}"),
                )
            }
            ("webm" | "mp4", "audio/x-opus") if self.audio.is_none() => {
                ("audio", format!("opusdec ! {SOUND}"))
            }
            ("ogg" | "webm", "audio/x-vorbis") if self.audio.is_none() => {
                ("audio", format!("vorbisdec ! {SOUND}"))
            }
            (_, "text/x-raw") if self.text.len() < 16 && s.get::<&str>("format") == Ok("utf8") => (
                "cue",
                "appsink name=cue sync=true async=false max-buffers=8 drop=true wait-on-eos=false"
                    .to_owned(),
            ),
            _ => return Ok(()),
        };
        let bin = gst::parse::bin_from_description(&format!("{QUEUE} ! {chain}"), true)?;
        let sink = bin
            .by_name(name)
            .context("Missing stream sink")?
            .downcast::<AppSink>()
            .ok()
            .context("Invalid sink")?;
        pipeline.add(&bin)?;
        pad.link(&bin.static_pad("sink").context("Missing input")?)?;
        bin.sync_state_with_parent()?;
        match name {
            "audio" => self.audio = Some(sink),
            "video" => self.video = Some(sink),
            _ => self.text.push(sink),
        }
        Ok(())
    }
}

fn has_id3() -> bool {
    use std::os::unix::fs::FileExt;
    let mut magic = [0; 3];
    std::fs::File::open("/proc/self/fd/0")
        .and_then(|f| f.read_exact_at(&mut magic, 0))
        .is_ok()
        && magic == *b"ID3"
}

pub fn open(ext: &str) -> Result<(gst::Pipeline, Tracks)> {
    let demux = match ext {
        "mp4" | "m4a" => "qtdemux",
        "webm" => "matroskademux",
        "ogg" => "oggdemux",
        "wav" => "wavparse ! audio/x-raw",
        "mp3" if has_id3() => "id3demux ! mpegaudioparse ! audio/mpeg,layer=3 ! mpg123audiodec",
        "mp3" => "mpegaudioparse ! audio/mpeg,layer=3 ! mpg123audiodec",
        "flac" => "flacparse ! flacdec",
        _ => bail!("Unsupported recording format"),
    };
    let dynamic = matches!(ext, "mp4" | "m4a" | "webm" | "ogg");
    let tail = if dynamic {
        format!("{demux} name=container")
    } else {
        format!("{demux} ! {SOUND}")
    };
    let pipeline = gst::parse::launch(&format!("filesrc location=/proc/self/fd/0 ! {tail}"))?
        .downcast::<gst::Pipeline>()
        .ok()
        .context("Invalid pipeline")?;
    let tracks = Arc::new(Mutex::new(Tracks::default()));
    if dynamic {
        let discovered = tracks.clone();
        pipeline
            .by_name("container")
            .context("Missing demuxer")?
            .connect_no_more_pads(move |_| {
                if let Ok(mut streams) = discovered.lock() {
                    streams.complete = true;
                }
            });
        let streams = tracks.clone();
        let weak = pipeline.downgrade();
        let kind = ext.to_owned();
        pipeline
            .by_name("container")
            .context("Missing demuxer")?
            .connect_pad_added(move |_, pad| {
                if let Some(graph) = weak.upgrade()
                    && let Ok(mut streams) = streams.lock()
                    && let Err(e) = streams.connect(&graph, pad, &kind)
                {
                    streams.error = Some(e.to_string());
                }
            });
    } else {
        tracks.lock().expect("unique stream list").audio =
            pipeline.by_name("audio").and_then(|s| s.downcast().ok());
    }
    let result = (|| {
        pipeline.set_state(gst::State::Paused)?;
        let bus = pipeline.bus().context("Missing bus")?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            if let Some(m) = bus.timed_pop_filtered(
                gst::ClockTime::from_mseconds(20),
                &[gst::MessageType::Error, gst::MessageType::AsyncDone],
            ) && let gst::MessageView::Error(e) = m.view()
            {
                bail!("{}", e.error())
            }
            let t = tracks.lock().expect("stream list");
            if let Some(e) = &t.error {
                bail!("{e}")
            }
            if (!dynamic || t.complete)
                && (t.video.is_some() || t.audio.is_some())
                && pipeline.state(gst::ClockTime::ZERO).1 == gst::State::Paused
            {
                return Ok(t.clone());
            }
            ensure!(
                std::time::Instant::now() < deadline,
                "No playable tracks or recording timed out"
            );
        }
    })();
    if result.is_err() {
        pipeline.set_state(gst::State::Null)?;
    }
    Ok((pipeline, result?))
}

/// Check factories rather than plugin filenames. Distribution codec builds differ.
pub fn check() -> Result<()> {
    gst::init()?;
    let mut missing = Vec::new();
    for name in [
        "filesrc",
        "queue",
        "appsink",
        "audioconvert",
        "audioresample",
        "scaletempo",
        "videoconvert",
        "videoflip",
        "videoscale",
        "videorate",
        "wavparse",
        "id3demux",
        "mpegaudioparse",
        "mpg123audiodec",
        "flacparse",
        "flacdec",
        "oggdemux",
        "vorbisdec",
        "qtdemux",
        "aacparse",
        "avdec_aac",
        "h264parse",
        h264(),
        "matroskademux",
        "vp9dec",
        "opusdec",
    ] {
        if gst::ElementFactory::make(name).build().is_err() {
            missing.push(name);
        }
    }
    ensure!(
        missing.is_empty(),
        "Missing GStreamer elements: {}",
        missing.join(", ")
    );
    Ok(())
}
