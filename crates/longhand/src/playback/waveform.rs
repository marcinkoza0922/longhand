//! Two seconds of stereo peaks, independent of decoder packet boundaries.
#[derive(Default)]
pub struct Waveform {
    pub peaks: [f32; 32],
    peak: f32,
    samples: usize,
}

impl Waveform {
    #[cfg(target_os = "linux")]
    pub(super) fn push(&mut self, pcm: &[u8]) {
        for bytes in pcm.as_chunks::<4>().0 {
            self.peak = self.peak.max(f32::from_le_bytes(*bytes).abs().min(1.));
            self.samples += 1;
            if self.samples == 2 * 48_000 / 16 {
                self.peaks.rotate_left(1);
                if let Some(last) = self.peaks.last_mut() {
                    *last = self.peak.sqrt();
                }
                self.samples = 0;
                self.peak = 0.;
            }
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn peaks_span_packets_and_follow_silence() {
    let mut wave = Waveform::default();
    wave.push(&(-0.25_f32).to_le_bytes());
    wave.push(&vec![0; 5999 * 4]);
    wave.push(&vec![0; 6000 * 4]);
    assert_eq!(wave.peaks[30..], [0.5, 0.]);
}
