//! Bound writes to the trusted audio process and report the audible running time.
use super::*;
use anyhow::{Context, Result, ensure};
use std::{
    io::{Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    process::{Child, Command},
};

struct Device {
    child: Child,
    socket: UnixStream,
}
impl Drop for Device {
    fn drop(&mut self) {
        // A disconnected device may already have terminated the process.
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

impl Device {
    pub fn start() -> Result<Self> {
        let (socket, remote) = UnixStream::pair()?;
        let timeout = Some(Duration::from_millis(300));
        socket.set_read_timeout(timeout)?;
        socket.set_write_timeout(timeout)?;
        let child = Command::new(linux::helper()?)
            .arg("--output")
            .stdin(OwnedFd::from(remote.try_clone()?))
            .stdout(OwnedFd::from(remote))
            .spawn()?;
        Ok(Self { child, socket })
    }

    fn exchange(&mut self, data: &[u8]) -> Result<u64> {
        self.socket
            .write_all(&u16::try_from(data.len())?.to_le_bytes())?;
        self.socket.write_all(data)?;
        let mut bytes = [0; 8];
        self.socket.read_exact(&mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }

    pub fn write(
        &mut self,
        mut data: Vec<u8>,
        running: u64,
        s: &Shared,
        seq: u64,
        cycle: u64,
    ) -> Result<()> {
        let volume = f32::from(s.lock().volume) / 100.;
        for frame in data.as_chunks_mut::<4>().0 {
            let sample = f32::from_le_bytes(*frame);
            ensure!(sample.is_finite(), "Invalid audio sample");
            frame.copy_from_slice(&(sample.clamp(-1., 1.) * volume).to_le_bytes());
        }
        let latency = self
            .exchange(&data)
            .context("Audio output unavailable. Check the sound device.")?;
        let heard = audible(running, u64::try_from(data.len() / 8)?, latency)?;
        let mut state = s.lock();
        if state.command.seq == seq {
            if !state.has_video && state.visible {
                state.waveform.push(&data);
            }
            state.feedback = Some((cycle, heard, Instant::now()));
        }
        Ok(())
    }

    pub fn finish(mut self) -> Result<()> {
        self.exchange(&[])
            .context("Could not finish playing sound.")?;
        Ok(())
    }
}

fn audible(start: u64, frames: u64, latency: u64) -> Result<i64> {
    ensure!(
        latency <= 200_000,
        "The sound device needs more than 200 ms of buffering."
    );
    Ok(i64::try_from(
        start
            .checked_add(frames * 1000 / 48)
            .context("Invalid audio timestamp")?,
    )? - i64::try_from(latency)?)
}

#[test]
fn clock_counts_stereo_frames_and_preserves_startup_delay() {
    assert_eq!(audible(0, 960, 45_000).unwrap(), -25_000);
    assert_eq!(audible(100_000, 4800, 35_000).unwrap(), 165_000);
    assert!(audible(0, 0, 201_000).is_err());
    assert!(audible(u64::MAX, 1, 0).is_err());
}

// A blocking device write must not hold up a picture or a clock reply on the
// decoder socket. Queue at most 100 ms here and another 100 ms at the device.
struct Chunk {
    bytes: Vec<u8>,
    running: u64,
    cycle: u64,
}

pub(super) struct Output {
    tx: std::sync::mpsc::SyncSender<Chunk>,
    task: std::thread::JoinHandle<()>,
}

impl Output {
    pub fn start(s: Arc<Shared>, seq: u64) -> Self {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Chunk>(5);
        let task = std::thread::spawn(move || {
            let play = || -> Result<()> {
                let mut device = Device::start()?;
                while !s.stopped() && s.lock().command.seq == seq {
                    match rx.recv_timeout(Duration::from_millis(10)) {
                        Ok(chunk) => {
                            device.write(chunk.bytes, chunk.running, &s, seq, chunk.cycle)?
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                            return device.finish();
                        }
                    }
                }
                Ok(())
            };
            let result = play();
            let current = s.lock().command.seq == seq;
            if let Err(e) = result
                && current
            {
                s.fail(format!("Check the sound device. {e:#}"));
            }
        });
        Self { tx, task }
    }

    pub fn write(&self, bytes: &[u8], running: u64, cycle: u64) -> Result<()> {
        for (index, data) in bytes.chunks(384 * 20).enumerate() {
            if self
                .tx
                .send(Chunk {
                    bytes: data.to_vec(),
                    running: running + u64::try_from(index)? * 20_000,
                    cycle,
                })
                .is_err()
            {
                // A seek or device error closed this generation.
                break;
            }
        }
        Ok(())
    }

    pub fn finish(self) -> Result<()> {
        drop(self.tx);
        self.task
            .join()
            .map_err(|_| anyhow::anyhow!("Audio output stopped."))
    }
}

#[test]
fn lost_output_process_fails_the_next_write() {
    if std::env::var_os("LONGHAND_TEST_SINK").is_none() {
        return;
    }
    let mut device = Device::start().unwrap();
    device.exchange(&[0; 7680]).unwrap();
    device.child.kill().unwrap();
    device.child.wait().unwrap();
    assert!(device.exchange(&[0; 7680]).is_err());
}
