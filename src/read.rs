use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use crate::decode::{Decoder, Frame, MIN_SAMPLE_RATE};
use crate::encode::Timing;
use crate::ltc::parse_frame;
use crate::timecode::{Counting, Rate, Timecode};
use crate::wav;

/// Samples a frame may end away from its exact position. Covers generators that round edges differently.
const POSITION_TOLERANCE: u64 = 2;

const BLOCK_SAMPLES: u64 = 1 << 16;

#[derive(Clone, Debug)]
pub struct Reading {
    pub rate: Rate,
    pub drop_frame: bool,
    pub first_tc: String,
    pub last_tc: String,
    pub total_frames: u32,
    pub total_samples: u64,
    pub sample_rate: u32,
    pub bit_depth: u8,
    pub level_db: f64,
}

/// The timecode run so far.
struct Run {
    counting: Counting,
    drop_frame: bool,
    first: Timecode,
    /// Frame number of the last frame.
    last: u32,
}

/// Checks each frame against the ones before it: the timecode must count up by one, and the
/// frame must end where one of the supported frame rates puts it.
struct Sequence {
    /// Frame rates whose frame positions fit every frame so far.
    rates: Vec<(Rate, Timing)>,
    frames: u32,
    run: Option<Run>,
}

impl Sequence {
    fn new(sample_rate: u32) -> Self {
        let rates = [Rate::F23_976, Rate::F24, Rate::F25, Rate::F29_97, Rate::F30];
        Self { rates: rates.map(|rate| (rate, Timing::new(sample_rate, rate))).to_vec(), frames: 0, run: None }
    }

    fn add(&mut self, frame: &Frame) -> Result<(), String> {
        self.frames += 1;
        let (index, end) = (self.frames, frame.end);
        let (tc, drop_frame) = parse_frame(&frame.bits).map_err(|e| format!("Frame {index}, ending at sample {end}: {e}"))?;
        let at = format!("frame {index} ({})", tc.display(drop_frame));

        self.rates.retain(|(_, timing)| timing.total_samples(u64::from(index)).abs_diff(end) <= POSITION_TOLERANCE);
        // 24, 25 and 30 fps frames differ by far more than the tolerance, so the rates left share a nominal rate.
        let Some(&(rate, _)) = self.rates.first() else {
            return Err(format!("No supported frame rate has {at} ending at sample {end}"));
        };

        let Some(run) = &mut self.run else {
            let counting = Counting::new(rate, drop_frame).map_err(|e| format!("At {at}: {e}"))?;
            counting.validate(tc).map_err(|e| format!("At {at}: {e}"))?;
            self.run = Some(Run { counting, drop_frame, first: tc, last: counting.frame_number(tc) });
            return Ok(());
        };
        if drop_frame != run.drop_frame {
            return Err(format!("The drop-frame flag changes at {at}"));
        }
        run.counting.validate(tc).map_err(|e| format!("At {at}: {e}"))?;
        let number = run.counting.frame_number(tc);
        if number != run.counting.advance(run.last, 1) {
            let previous = run.counting.timecode(run.last).display(drop_frame);
            return Err(format!("Timecode jumps from {previous} to {} at frame {index}", tc.display(drop_frame)));
        }
        run.last = number;
        Ok(())
    }
}

pub fn read(r: &mut impl Read) -> Result<Reading, String> {
    let format = wav::read_header(r)?;
    if format.sample_rate < MIN_SAMPLE_RATE {
        return Err(format!("Sample rate {} Hz is too low for LTC (minimum {MIN_SAMPLE_RATE} Hz)", format.sample_rate));
    }

    let width = usize::from(format.bit_depth / 8);
    let mut decoder = Decoder::new(format.sample_rate);
    let mut sequence = Sequence::new(format.sample_rate);
    let mut peak = 0u32;
    let mut block = vec![0u8; BLOCK_SAMPLES as usize * width];
    let mut remaining = format.total_samples;
    while remaining > 0 {
        let count = remaining.min(BLOCK_SAMPLES);
        let bytes = &mut block[..count as usize * width];
        r.read_exact(bytes).map_err(|e| format!("Cannot read the sample data: {e}"))?;
        for sample in bytes.chunks_exact(width) {
            let value = wav::sample(sample);
            peak = peak.max(value.unsigned_abs());
            if let Some(frame) = decoder.push(value > 0)? {
                sequence.add(&frame)?;
            }
        }
        remaining -= count;
    }
    if peak == 0 {
        return Err("The file is silent".into());
    }
    if let Some(frame) = decoder.finish()? {
        sequence.add(&frame)?;
    }

    let run = sequence.run.expect("a signal that ends on a frame boundary has at least one frame");
    let [(rate, _)] = sequence.rates[..] else {
        return Err("The file is too short to determine its frame rate".into());
    };
    Ok(Reading {
        rate,
        drop_frame: run.drop_frame,
        first_tc: run.first.display(run.drop_frame),
        last_tc: run.counting.timecode(run.last).display(run.drop_frame),
        total_frames: sequence.frames,
        total_samples: format.total_samples,
        sample_rate: format.sample_rate,
        bit_depth: format.bit_depth,
        level_db: 20.0 * (f64::from(peak) / wav::full_scale(format.bit_depth)).log10(),
    })
}

pub fn read_file(path: &Path) -> Result<Reading, String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    read(&mut BufReader::with_capacity(1 << 20, file))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::encode;
    use crate::job::{describe, render, Config};
    use crate::ltc::frame_bits;

    const HEADER_BYTES: usize = 44;

    fn config() -> Config {
        Config { length: Timecode::minutes(1), ..Config::default() }
    }

    /// The samples of a generated file, as bytes.
    fn data(config: &Config) -> Vec<u8> {
        let file = render(config);
        let bytes = describe(config).unwrap().total_samples as usize * usize::from(config.bit_depth / 8);
        file[HEADER_BYTES..HEADER_BYTES + bytes].to_vec()
    }

    fn read_data(sample_rate: u32, bit_depth: u8, data: &[u8]) -> Result<Reading, String> {
        let mut file = Vec::new();
        wav::write_header(&mut file, sample_rate, bit_depth, (data.len() / usize::from(bit_depth / 8)) as u64).unwrap();
        file.extend(data);
        read(&mut &file[..])
    }

    #[test]
    fn reads_back_generated_files() {
        let tc = |hh, mm, ss, ff| Timecode { hh, mm, ss, ff };
        let cases = [
            (Rate::F23_976, false, tc(1, 0, 0, 0)),
            (Rate::F24, false, tc(10, 0, 0, 23)),
            // Pre-roll starts before midnight.
            (Rate::F25, false, tc(0, 0, 1, 0)),
            (Rate::F29_97, false, tc(1, 0, 0, 0)),
            // Crosses a dropped minute boundary.
            (Rate::F29_97, true, tc(1, 1, 0, 2)),
            (Rate::F30, false, tc(1, 0, 0, 0)),
            (Rate::F30, true, tc(0, 9, 59, 29)),
        ];
        for (rate, drop_frame, start) in cases {
            for sample_rate in [44100, 48000] {
                for (bit_depth, level_db) in [(8, -18), (16, -6), (24, 0)] {
                    let c = Config { rate, drop_frame, start, preroll_seconds: 2, sample_rate, bit_depth, level_db, ..config() };
                    let d = describe(&c).unwrap();
                    let r = read(&mut &render(&c)[..]).unwrap();
                    assert_eq!((r.rate, r.drop_frame), (rate, drop_frame), "{c:?}");
                    assert_eq!((&r.first_tc, &r.last_tc), (&d.first_tc, &d.last_tc), "{c:?}");
                    assert_eq!((r.total_frames, r.total_samples), (d.total_frames, d.total_samples), "{c:?}");
                    assert_eq!((r.sample_rate, r.bit_depth), (sample_rate, bit_depth), "{c:?}");
                    assert!((r.level_db - f64::from(level_db)).abs() < 0.02, "{c:?}: {} dB", r.level_db);
                }
            }
        }
    }

    #[test]
    fn reads_a_file_without_polarity_correction() {
        let rate = Rate::F29_97;
        let c = Counting::new(rate, true).unwrap();
        let first = c.frame_number(Timecode { hh: 1, mm: 0, ss: 59, ff: 0 });
        let frames = (0..60).map(|i| {
            let mut bits = frame_bits(c.timecode(first + i), true, rate);
            bits[27] = 0;
            bits
        });
        let mut data = Vec::new();
        encode(Timing::new(48000, rate), frames, |high, count| {
            let value: i16 = if high { 1000 } else { -1000 };
            (0..count).for_each(|_| data.extend(value.to_le_bytes()));
            Ok::<(), std::convert::Infallible>(())
        })
        .unwrap();
        // Two samples more than the frames need.
        data.extend([data[data.len() - 2], data[data.len() - 1]].repeat(2));

        let r = read_data(48000, 16, &data).unwrap();
        assert_eq!((r.rate, r.drop_frame, r.total_frames), (rate, true, 60));
        assert_eq!((r.first_tc.as_str(), r.last_tc.as_str()), ("01:00:59;00", "01:01:01;01"));
    }

    #[test]
    fn rejects_damaged_timecode() {
        let c = config();
        let data = data(&c);
        let frame = 1600 * 2;
        let error = |sample_rate: u32, data: &[u8]| read_data(sample_rate, 16, data).err().unwrap();

        // Frame 11 removed.
        let cut = [&data[..10 * frame], &data[11 * frame..]].concat();
        assert_eq!(error(48000, &cut), "Timecode jumps from 01:00:00:09 to 01:00:00:11 at frame 11");

        // Frame 11 sent twice.
        let repeated = [&data[..11 * frame], &data[10 * frame..]].concat();
        assert_eq!(error(48000, &repeated), "Timecode jumps from 01:00:00:10 to 01:00:00:10 at frame 12");

        // Three samples repeated inside frame 11.
        let at = 10 * frame + 100;
        let stretched = [&data[..at], &data[at - 6..]].concat();
        assert_eq!(error(48000, &stretched), "No supported frame rate has frame 11 (01:00:00:10) ending at sample 17603");

        // 30 fps played back at 44.1 kHz is 27.56 fps.
        assert_eq!(error(44100, &data), "No supported frame rate has frame 1 (01:00:00:00) ending at sample 1600");

        // The sync word of frame 2 is broken: its last bit loses its mid-cell transition,
        // which also merges it with the first bit cell of frame 3.
        let mut broken = data.clone();
        let last_half = 2 * frame - 10 * 2;
        let (before, after) = broken.split_at_mut(last_half);
        after[..20].copy_from_slice(&before[last_half - 20..]);
        assert_eq!(error(48000, &broken), "Frame 2, ending at sample 3220: no sync word");

        assert_eq!(error(48000, &data[..frame + 800]), "The file ends inside an LTC frame, after bit 20 of 80");
        assert_eq!(error(48000, &vec![0; frame]), "The file is silent");
        assert_eq!(error(48000, &[]), "The file is silent");
        assert_eq!(error(8000, &data), "Sample rate 8000 Hz is too low for LTC (minimum 16000 Hz)");
    }

    #[test]
    fn rejects_inconsistent_timecode() {
        // A drop-frame flag at 25 fps.
        let c = Counting::new(Rate::F25, false).unwrap();
        let frames = (0..50).map(|i| frame_bits(c.timecode(i), true, Rate::F25));
        let mut data = Vec::new();
        encode(Timing::new(48000, Rate::F25), frames, |high, count| {
            data.extend(std::iter::repeat(if high { 200u8 } else { 56 }).take(count as usize));
            Ok::<(), std::convert::Infallible>(())
        })
        .unwrap();
        assert_eq!(
            read_data(48000, 8, &data).err().unwrap(),
            "At frame 1 (00:00:00;00): Drop frame is only valid at 29.97 and 30 fps"
        );

        // 25 fps timecode in 24 fps frames.
        let frames = (0..50).map(|i| frame_bits(c.timecode(i), false, Rate::F25));
        let mut data = Vec::new();
        encode(Timing::new(48000, Rate::F24), frames, |high, count| {
            data.extend(std::iter::repeat(if high { 200u8 } else { 56 }).take(count as usize));
            Ok::<(), std::convert::Infallible>(())
        })
        .unwrap();
        assert_eq!(read_data(48000, 8, &data).err().unwrap(), "At frame 25 (00:00:00:24): Frames must be 0–23");
    }

    #[test]
    fn short_files() {
        let c = Config { rate: Rate::F29_97, ..config() };
        let data = data(&c);
        // One 29.97 fps frame is 1602 samples, two more than a 30 fps frame: within the tolerance of both.
        assert_eq!(read_data(48000, 16, &data[..1602 * 2]).err().unwrap(), "The file is too short to determine its frame rate");
        let r = read_data(48000, 16, &data[..3203 * 2]).unwrap();
        assert_eq!((r.rate, r.total_frames, r.total_samples), (Rate::F29_97, 2, 3203));
        assert_eq!((r.first_tc.as_str(), r.last_tc.as_str()), ("01:00:00:00", "01:00:00:01"));
    }
}

/// Reads a file made by another program and prints what was found:
/// `LTC_IN=/some/file.wav cargo test read_external_file -- --ignored --nocapture`
#[cfg(test)]
#[test]
#[ignore]
fn read_external_file() {
    let path = std::env::var("LTC_IN").expect("set LTC_IN to a WAV file");
    println!("{:#?}", read_file(Path::new(&path)));
}
