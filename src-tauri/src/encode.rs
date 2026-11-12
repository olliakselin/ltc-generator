use crate::ltc::FRAME_BITS;
use crate::timecode::Rate;

const HALF_BITS_PER_FRAME: u64 = 2 * FRAME_BITS as u64;

/// Maps half-bit slot indices to sample positions with exact integer math.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// Samples per second times the frame-rate denominator.
    numerator: u64,
    /// Half-bit slots per second times the frame-rate denominator.
    denominator: u64,
}

impl Timing {
    pub fn new(sample_rate: u32, rate: Rate) -> Self {
        let (num, den) = rate.exact();
        Self {
            numerator: u64::from(sample_rate) * den,
            denominator: num * HALF_BITS_PER_FRAME,
        }
    }

    /// Sample index of the edge that starts half-bit slot `k`, rounded to nearest.
    pub fn position(self, k: u64) -> u64 {
        (k * self.numerator + self.denominator / 2) / self.denominator
    }

    pub fn total_samples(self, frames: u64) -> u64 {
        self.position(frames * HALF_BITS_PER_FRAME)
    }
}

/// Biphase-mark encodes `frames`, calling `emit(high, sample_count)` once per half-bit slot.
/// The signal toggles at the start of every bit cell and again mid-cell for a 1.
/// The first half-cell is low.
pub fn encode<E>(
    timing: Timing,
    frames: impl Iterator<Item = [u8; FRAME_BITS]>,
    mut emit: impl FnMut(bool, u64) -> Result<(), E>,
) -> Result<(), E> {
    let mut high = true;
    let mut slot = 0u64;
    let mut position = 0u64;
    for bits in frames {
        for bit in bits {
            for half in 0..2 {
                if half == 0 || bit == 1 {
                    high = !high;
                }
                slot += 1;
                let next = timing.position(slot);
                emit(high, next - position)?;
                position = next;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ltc::frame_bits;
    use crate::timecode::{Counting, Timecode};
    use std::convert::Infallible;

    fn render(timing: Timing, frames: impl Iterator<Item = [u8; FRAME_BITS]>) -> Vec<bool> {
        let mut samples = Vec::new();
        encode(timing, frames, |high, count| {
            samples.extend(std::iter::repeat(high).take(count as usize));
            Ok::<(), Infallible>(())
        })
        .unwrap();
        samples
    }

    /// Independent biphase-mark decoder: classifies edge-to-edge intervals as half or full cells.
    fn decode(samples: &[bool], samples_per_bit: f64) -> Vec<u8> {
        let mut edges = vec![0usize];
        edges.extend((1..samples.len()).filter(|&i| samples[i] != samples[i - 1]));
        edges.push(samples.len());
        let mut bits = Vec::new();
        let mut i = 0;
        while i + 1 < edges.len() {
            let interval = (edges[i + 1] - edges[i]) as f64;
            if interval > 0.75 * samples_per_bit {
                bits.push(0);
                i += 1;
            } else {
                let second = (edges[i + 2] - edges[i + 1]) as f64;
                assert!(second < 0.75 * samples_per_bit, "lone half cell");
                bits.push(1);
                i += 2;
            }
        }
        bits
    }

    fn parse(frame: &[u8]) -> (Timecode, bool) {
        let field = |at: usize, width: usize| (0..width).fold(0u8, |v, i| v | frame[at + i] << i);
        assert_eq!(&frame[64..], &[0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1]);
        let tc = Timecode {
            hh: field(48, 4) + 10 * field(56, 2),
            mm: field(32, 4) + 10 * field(40, 3),
            ss: field(16, 4) + 10 * field(24, 3),
            ff: field(0, 4) + 10 * field(8, 2),
        };
        (tc, frame[10] == 1)
    }

    #[test]
    fn round_trip_all_rates() {
        let cases = [
            (Rate::F23_976, false),
            (Rate::F24, false),
            (Rate::F25, false),
            (Rate::F29_97, false),
            (Rate::F29_97, true),
            (Rate::F30, false),
            (Rate::F30, true),
        ];
        for (rate, drop) in cases {
            for sample_rate in [44100u32, 48000] {
                let c = Counting::new(rate, drop).unwrap();
                // Crosses a dropped minute boundary and midnight.
                let first = c.frame_number(Timecode { hh: 23, mm: 59, ss: 30, ff: 0 });
                let total = 60 * rate.nominal();
                let timing = Timing::new(sample_rate, rate);
                let samples = render(
                    timing,
                    (0..total).map(|i| frame_bits(c.timecode(c.advance(first, i)), drop, rate)),
                );
                assert_eq!(samples.len() as u64, timing.total_samples(u64::from(total)));
                assert!(!samples[0], "first sample must be low");

                let (num, den) = rate.exact();
                let samples_per_bit = f64::from(sample_rate) * den as f64 / (num as f64 * 80.0);
                let bits = decode(&samples, samples_per_bit);
                assert_eq!(bits.len(), total as usize * FRAME_BITS);
                for (i, frame) in bits.chunks(FRAME_BITS).enumerate() {
                    let (tc, flag) = parse(frame);
                    assert_eq!(tc, c.timecode(c.advance(first, i as u32)), "{rate:?} df={drop} frame {i}");
                    assert_eq!(flag, drop);
                }
            }
        }
    }

    #[test]
    fn frame_start_polarity_is_constant() {
        let rate = Rate::F25;
        let c = Counting::new(rate, false).unwrap();
        let timing = Timing::new(48000, rate);
        let samples = render(timing, (0..250).map(|i| frame_bits(c.timecode(i), false, rate)));
        for frame in 0..250u64 {
            assert!(!samples[timing.total_samples(frame) as usize], "frame {frame}");
        }
    }

    #[test]
    fn sample_counts() {
        assert_eq!(Timing::new(48000, Rate::F30).total_samples(1800), 2_880_000);
        assert_eq!(Timing::new(48000, Rate::F29_97).total_samples(1800), 2_882_880);
        assert_eq!(Timing::new(44100, Rate::F23_976).total_samples(1440), 2_648_646);
    }
}
