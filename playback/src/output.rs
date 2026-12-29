//! Trusted output mode. Only fixed-format PCM crosses this socket, never media files.
use anyhow::{Result, ensure};
use libpulse_binding::{
    def::BufferAttr,
    sample::{Format, Spec},
    stream::Direction,
};
use libpulse_simple_binding::Simple;
use std::io::{Read, Write};

pub fn run() -> Result<()> {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let stream = Simple::new(
        None,
        "Longhand",
        Direction::Playback,
        None,
        "Recording",
        &Spec {
            format: Format::F32le,
            channels: 2,
            rate: 48000,
        },
        None,
        Some(&BufferAttr {
            maxlength: 384 * 100,
            tlength: 384 * 60,
            prebuf: 384 * 20,
            minreq: 384 * 10,
            fragsize: u32::MAX,
        }),
    )?;
    let mut data = [0; 384 * 20];
    loop {
        let mut header = [0; 2];
        input.read_exact(&mut header)?;
        let size = usize::from(u16::from_le_bytes(header));
        if size == 0 {
            stream.drain()?;
            output.write_all(&0u64.to_le_bytes())?;
            return Ok(());
        }
        ensure!(size <= data.len() && size.is_multiple_of(8), "Invalid PCM");
        input.read_exact(&mut data[..size])?;
        stream.write(&data[..size])?;
        output.write_all(&stream.get_latency()?.0.to_le_bytes())?;
        output.flush()?;
    }
}
