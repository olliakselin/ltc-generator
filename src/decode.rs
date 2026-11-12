use crate::ltc::FRAME_BITS;

/// Runs shorter than 1/3000 s are half cells: a half cell lasts at most 1/3836 s (23.976 fps),
/// a full cell at least 1/2400 s (30 fps).
const HALF_CELL_LIMIT_HZ: u64 = 3000;

/// The limit must be more than a sample away from both cell lengths, which needs 13.8 kHz.
/// This is the next standard rate up.
pub const MIN_SAMPLE_RATE: u32 = 16000;

/// 80 decoded bits and the sample index just past their last bit cell.
pub struct Frame {
    pub bits: [u8; FRAME_BITS],
    pub end: u64,
}

/// Biphase-mark decoder. Takes the signal one sample at a time, as its sign, and cuts the bit
/// stream into 80-bit frames starting at the first sample.
pub struct Decoder {
    sample_rate: u64,
    high: bool,
    /// Samples in the current run of equal sign.
    run: u64,
    /// Samples taken so far.
    position: u64,
    /// The previous run was the first half of a 1.
    half_pending: bool,
    bits: [u8; FRAME_BITS],
    filled: usize,
}

impl Decoder {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: u64::from(sample_rate),
            high: false,
            run: 0,
            position: 0,
            half_pending: false,
            bits: [0; FRAME_BITS],
            filled: 0,
        }
    }

    /// Returns the frame that ended just before this sample, if one did.
    pub fn push(&mut self, high: bool) -> Result<Option<Frame>, String> {
        let frame = if self.run > 0 && high != self.high { self.end_run()? } else { None };
        self.high = high;
        self.run += 1;
        self.position += 1;
        Ok(frame)
    }

    /// The end of the signal ends the last run. Returns the frame that ends there.
    pub fn finish(mut self) -> Result<Option<Frame>, String> {
        let frame = if self.run > 0 { self.end_run()? } else { None };
        if self.half_pending || self.filled > 0 {
            return Err(format!("The file ends inside an LTC frame, after bit {} of {FRAME_BITS}", self.filled));
        }
        Ok(frame)
    }

    fn end_run(&mut self) -> Result<Option<Frame>, String> {
        let half = self.run * HALF_CELL_LIMIT_HZ < self.sample_rate;
        self.run = 0;
        let bit = match (self.half_pending, half) {
            (false, false) => 0,
            (false, true) => {
                self.half_pending = true;
                return Ok(None);
            }
            (true, true) => 1,
            (true, false) => return Err(format!("Not LTC: unpaired half bit before sample {}", self.position)),
        };
        self.half_pending = false;
        self.bits[self.filled] = bit;
        self.filled += 1;
        if self.filled < FRAME_BITS {
            return Ok(None);
        }
        self.filled = 0;
        Ok(Some(Frame { bits: self.bits, end: self.position }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::{encode, Timing};
    use crate::ltc::frame_bits;
    use crate::timecode::{Counting, Rate, Timecode};
    use std::convert::Infallible;

    fn decode(sample_rate: u32, samples: &[bool]) -> Result<Vec<Frame>, String> {
        let mut decoder = Decoder::new(sample_rate);
        let mut frames = Vec::new();
        for &high in samples {
            frames.extend(decoder.push(high)?);
        }
        frames.extend(decoder.finish()?);
        Ok(frames)
    }

    fn signal(timing: Timing, frames: &[[u8; FRAME_BITS]]) -> Vec<bool> {
        let mut samples = Vec::new();
        encode(timing, frames.iter().copied(), |high, count| {
            samples.extend(std::iter::repeat(high).take(count as usize));
            Ok::<(), Infallible>(())
        })
        .unwrap();
        samples
    }

    fn second(rate: Rate) -> Vec<[u8; FRAME_BITS]> {
        let c = Counting::new(rate, false).unwrap();
        let first = c.frame_number(Timecode { hh: 1, mm: 0, ss: 0, ff: 0 });
        (0..rate.nominal()).map(|i| frame_bits(c.timecode(first + i), false, rate)).collect()
    }

    #[test]
    fn frames_and_positions_at_all_rates() {
        for rate in [Rate::F23_976, Rate::F24, Rate::F25, Rate::F29_97, Rate::F30] {
            for sample_rate in [MIN_SAMPLE_RATE, 44100, 48000, 96000] {
                let timing = Timing::new(sample_rate, rate);
                let sent = second(rate);
                let mut samples = signal(timing, &sent);
                for inverted in [false, true] {
                    let frames = decode(sample_rate, &samples).unwrap();
                    assert_eq!(frames.len(), sent.len());
                    for (i, frame) in frames.iter().enumerate() {
                        assert_eq!(frame.bits, sent[i], "{rate:?} {sample_rate} inverted={inverted} frame {i}");
                        assert_eq!(frame.end, timing.total_samples(i as u64 + 1));
                    }
                    samples.iter_mut().for_each(|s| *s = !*s);
                }
            }
        }
    }

    #[test]
    fn rejects_broken_signals() {
        let timing = Timing::new(48000, Rate::F30);
        let samples = signal(timing, &second(Rate::F30));

        assert!(decode(48000, &[]).unwrap().is_empty());
        assert!(decode(48000, &samples[..1600 + 400]).err().unwrap().contains("ends inside an LTC frame, after bit 20"));
        assert!(decode(48000, &samples[5..]).err().unwrap().contains("unpaired half bit"));
        assert!(decode(48000, &[false; 4800]).err().unwrap().contains("ends inside an LTC frame"));
    }
}
