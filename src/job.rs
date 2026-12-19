use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::encode::{encode, Timing};
use crate::ltc::frame_bits;
use crate::timecode::{Counting, Rate, Timecode};
use crate::wav::{self, Levels};

/// What the app sends as JSON. Missing fields take their default; unknown fields are an error.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Config {
    pub project_name: String,
    pub track_name: String,
    pub track_number: Option<u32>,
    pub rate: Rate,
    pub drop_frame: bool,
    pub start: Timecode,
    /// The length as a timecode measure (hours, minutes, seconds, frames) at the rate's nominal fps, up to 24:00:00:00.
    pub length: Timecode,
    pub preroll_seconds: u32,
    pub sample_rate: u32,
    pub bit_depth: u8,
    pub level_db: i8,
}

#[derive(Clone, Debug)]
pub struct Derived {
    pub filename: String,
    pub first_tc: String,
    pub last_tc: String,
    pub total_frames: u32,
    pub total_samples: u64,
    pub file_bytes: u64,
    pub preview_bits: Vec<u8>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            project_name: String::new(),
            track_name: String::new(),
            track_number: None,
            rate: Rate::F30,
            drop_frame: false,
            start: Timecode { hh: 1, mm: 0, ss: 0, ff: 0 },
            length: Timecode::minutes(5),
            preroll_seconds: 0,
            sample_rate: 48000,
            bit_depth: 16,
            level_db: -6,
        }
    }
}

/// Samples in the prefilled runs the writer copies from.
const RUN_SAMPLES: usize = 32;

const MAX_NAME_CHARS: usize = 100;
const FORBIDDEN_NAME_CHARS: &str = "/\\:*?\"<>|";

/// Names become part of the filename, so they must be valid on macOS and Windows.
fn validate_name(label: &str, name: &str) -> Result<(), String> {
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(format!("{label} must be at most {MAX_NAME_CHARS} characters"));
    }
    if let Some(c) = name.chars().find(|c| c.is_control() || FORBIDDEN_NAME_CHARS.contains(*c)) {
        return Err(format!("{label} cannot contain {c:?}"));
    }
    Ok(())
}

/// The length in frames of timecode time (no drop-frame correction: a minute is 60 × nominal frames).
fn length_frames(config: &Config, nominal: u32) -> Result<u32, String> {
    let l = config.length;
    if l.mm > 59 {
        return Err("Length minutes must be 0–59".into());
    }
    if l.ss > 59 {
        return Err("Length seconds must be 0–59".into());
    }
    if u32::from(l.ff) >= nominal {
        return Err(format!("Length frames must be 0–{}", nominal - 1));
    }
    let frames = ((u32::from(l.hh) * 60 + u32::from(l.mm)) * 60 + u32::from(l.ss)) * nominal + u32::from(l.ff);
    if !(1..=24 * 3600 * nominal).contains(&frames) {
        return Err("Length must be from one frame to 24 hours".into());
    }
    Ok(frames)
}

/// The length for the filename: only the parts that are not zero, such as `5m`, `1h30m` or `3m30s12f`.
fn length_text(frames: u32, nominal: u32) -> String {
    let seconds = frames / nominal;
    [(seconds / 3600, 'h'), (seconds % 3600 / 60, 'm'), (seconds % 60, 's'), (frames % nominal, 'f')]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, unit)| format!("{n}{unit}"))
        .collect()
}

/// A validated job.
struct Job<'a> {
    config: &'a Config,
    counting: Counting,
    first_frame: u32,
    /// Frames of the length, without the pre-roll.
    length_frames: u32,
    total_frames: u32,
    timing: Timing,
    total_samples: u64,
    file_bytes: u64,
}

impl<'a> Job<'a> {
    fn new(config: &'a Config) -> Result<Self, String> {
        validate_name("Project name", &config.project_name)?;
        validate_name("Track name", &config.track_name)?;
        if config.track_number.is_some_and(|n| n > 999) {
            return Err("Track number must be 0–999".into());
        }
        let counting = Counting::new(config.rate, config.drop_frame)?;
        counting.validate(config.start)?;
        let nominal = config.rate.nominal();
        let length_frames = length_frames(config, nominal)?;
        if config.preroll_seconds > 600 {
            return Err("Pre-roll must be 0–600 seconds".into());
        }
        if ![44100, 48000].contains(&config.sample_rate) {
            return Err("Sample rate must be 44100 or 48000".into());
        }
        if ![8, 16, 24].contains(&config.bit_depth) {
            return Err("Bit depth must be 8, 16 or 24".into());
        }
        if !(-18..=0).contains(&config.level_db) {
            return Err("Level must be −18…0 dBFS".into());
        }

        let preroll_frames = config.preroll_seconds * nominal;
        let total_frames = preroll_frames + length_frames;
        let timing = Timing::new(config.sample_rate, config.rate);
        let total_samples = timing.total_samples(u64::from(total_frames));
        let file_bytes = wav::file_bytes(total_samples, config.bit_depth);
        if file_bytes > u64::from(u32::MAX) {
            return Err(format!(
                "File would be {:.2} GiB; WAV is limited to 4 GiB. Reduce duration, sample rate or bit depth.",
                file_bytes as f64 / (1u64 << 30) as f64
            ));
        }

        Ok(Self {
            config,
            counting,
            first_frame: counting.rewind(counting.frame_number(config.start), preroll_frames),
            length_frames,
            total_frames,
            timing,
            total_samples,
            file_bytes,
        })
    }

    fn timecode(&self, index: u32) -> Timecode {
        self.counting.timecode(self.counting.advance(self.first_frame, index))
    }

    fn bits(&self, index: u32) -> [u8; 80] {
        frame_bits(self.timecode(index), self.config.drop_frame, self.config.rate)
    }

    fn filename(&self) -> String {
        let c = self.config;
        let rate = match c.rate {
            Rate::F23_976 => "23_976",
            Rate::F24 => "24",
            Rate::F25 => "25",
            Rate::F29_97 => "29_97",
            Rate::F30 => "30",
        };
        let drop = match (c.rate.allows_drop_frame(), c.drop_frame) {
            (false, _) => "",
            (true, false) => "_NDF",
            (true, true) => "_DF",
        };
        let sample_rate = match c.sample_rate {
            44100 => "44.1k".to_string(),
            other => format!("{}k", other / 1000),
        };
        let preroll = if c.preroll_seconds > 0 {
            format!("_PR{}s", c.preroll_seconds)
        } else {
            String::new()
        };
        let track_number = c.track_number.map(|n| format!("{n:02}")).unwrap_or_default();
        let prefix: String = [c.project_name.trim(), &track_number, c.track_name.trim()]
            .iter()
            .filter(|part| !part.is_empty())
            .map(|part| format!("{part}_"))
            .collect();
        format!(
            "{prefix}LTC_{:02}{:02}{:02}{:02}_{}_{}{}_FPS_{}_{}bit{}.wav",
            c.start.hh,
            c.start.mm,
            c.start.ss,
            c.start.ff,
            length_text(self.length_frames, c.rate.nominal()),
            rate,
            drop,
            sample_rate,
            c.bit_depth,
            preroll
        )
    }

    fn write(&self, w: &mut impl Write) -> io::Result<()> {
        let c = self.config;
        let levels = Levels::new(c.bit_depth, c.level_db);
        wav::write_header(w, c.sample_rate, c.bit_depth, self.total_samples)?;
        // A run of equal samples is written in one call: a run is a half bit cell, 13 samples at most.
        let width = usize::from(c.bit_depth / 8);
        let run = |high: bool| levels.bytes(high).repeat(RUN_SAMPLES);
        let (high_run, low_run) = (run(true), run(false));
        encode(self.timing, (0..self.total_frames).map(|i| self.bits(i)), |high, count| {
            let samples = if high { &high_run } else { &low_run };
            let mut left = count as usize;
            while left > 0 {
                let n = left.min(RUN_SAMPLES);
                w.write_all(&samples[..n * width])?;
                left -= n;
            }
            Ok::<(), io::Error>(())
        })?;
        wav::write_trailer(w, self.total_samples, c.bit_depth)
    }
}

pub fn describe(config: &Config) -> Result<Derived, String> {
    let job = Job::new(config)?;
    Ok(Derived {
        filename: job.filename(),
        first_tc: job.timecode(0).display(config.drop_frame),
        last_tc: job.timecode(job.total_frames - 1).display(config.drop_frame),
        total_frames: job.total_frames,
        total_samples: job.total_samples,
        file_bytes: job.file_bytes,
        preview_bits: job.bits(0).to_vec(),
    })
}

/// Writes the file next to `path` under a temporary name and renames it into place, so a failed or interrupted
/// write never touches an existing file at `path`.
pub fn write_file(config: &Config, path: &Path) -> Result<(), String> {
    let job = Job::new(config)?;
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = std::path::PathBuf::from(part);
    let write = || -> io::Result<()> {
        let mut w = BufWriter::with_capacity(1 << 20, File::create(&part)?);
        job.write(&mut w)?;
        w.flush()?;
        drop(w);
        std::fs::rename(&part, path)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&part);
        format!("{}: {e}", path.display())
    })
}

/// The file `write_file` would write.
#[cfg(test)]
pub fn render(config: &Config) -> Vec<u8> {
    let mut out = Vec::new();
    Job::new(config).unwrap().write(&mut out).unwrap();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config {
            project_name: String::new(),
            track_name: String::new(),
            track_number: None,
            rate: Rate::F30,
            drop_frame: false,
            start: Timecode { hh: 1, mm: 0, ss: 0, ff: 0 },
            length: Timecode::minutes(1),
            preroll_seconds: 0,
            sample_rate: 48000,
            bit_depth: 16,
            level_db: -6,
        }
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    fn u16_at(b: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ltc-generator-job-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn write_file_replaces_and_leaves_no_part_file() {
        let dir = temp_dir("replace");
        let path = dir.join("a.wav");
        std::fs::write(&path, b"old").unwrap();
        write_file(&config(), &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), render(&config()));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn failed_write_keeps_the_existing_file() {
        let dir = temp_dir("fail");
        let path = dir.join("a.wav");
        std::fs::write(&path, b"old").unwrap();
        // The temporary name is taken by a folder, so the write cannot start.
        std::fs::create_dir(dir.join("a.wav.part")).unwrap();
        assert!(write_file(&config(), &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"old");

        // The target is a folder, so the rename fails after the write: the temporary file is removed.
        let target = dir.join("folder.wav");
        std::fs::create_dir(&target).unwrap();
        assert!(write_file(&config(), &target).is_err());
        assert!(!dir.join("folder.wav.part").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn wav_16_bit() {
        let c = config();
        let file = render(&c);
        assert_eq!(file.len() as u64, describe(&c).unwrap().file_bytes);
        assert_eq!(&file[0..4], b"RIFF");
        assert_eq!(u32_at(&file, 4) as usize, file.len() - 8);
        assert_eq!(&file[8..16], b"WAVEfmt ");
        assert_eq!(u32_at(&file, 16), 16);
        assert_eq!(u16_at(&file, 20), 1);
        assert_eq!(u16_at(&file, 22), 1);
        assert_eq!(u32_at(&file, 24), 48000);
        assert_eq!(u32_at(&file, 28), 96000);
        assert_eq!(u16_at(&file, 32), 2);
        assert_eq!(u16_at(&file, 34), 16);
        assert_eq!(&file[36..40], b"data");
        assert_eq!(u32_at(&file, 40), 5_760_000);
        assert_eq!(&file[44 + 5_760_000..44 + 5_760_008], b"LIST\x3c\0\0\0");
        assert_eq!(44 + 5_760_000 + 8 + 0x3c, file.len());

        let mut values: Vec<i16> = file[44..44 + 5_760_000]
            .chunks(2)
            .map(|s| i16::from_le_bytes([s[0], s[1]]))
            .collect();
        assert_eq!(values[0], -16422);
        values.sort_unstable();
        values.dedup();
        assert_eq!(values, [-16422, 16422]);
    }

    #[test]
    fn wav_8_bit_unsigned_with_pad() {
        let c = Config { bit_depth: 8, rate: Rate::F23_976, sample_rate: 44100, level_db: 0, ..config() };
        let file = render(&c);
        let d = describe(&c).unwrap();
        assert_eq!(d.total_samples, 2_648_646);
        assert_eq!(u16_at(&file, 32), 1);
        assert_eq!(u16_at(&file, 34), 8);
        assert_eq!(u32_at(&file, 28), 44100);
        assert_eq!(u32_at(&file, 40), 2_648_646);
        assert_eq!(file[44], 1);
        let mut values = file[44..44 + 2_648_646].to_vec();
        values.sort_unstable();
        values.dedup();
        assert_eq!(values, [1, 255]);
        assert_eq!(&file[44 + 2_648_646..44 + 2_648_650], b"LIST");
        assert_eq!(u32_at(&file, 4) as usize, file.len() - 8);

        assert_eq!(wav::file_bytes(3, 8), 44 + 4 + 68);
        assert_eq!(wav::file_bytes(3, 24), 44 + 10 + 68);
    }

    #[test]
    fn wav_24_bit() {
        let c = Config { bit_depth: 24, level_db: 0, ..config() };
        let file = render(&c);
        assert_eq!(u16_at(&file, 32), 3);
        assert_eq!(u16_at(&file, 34), 24);
        assert_eq!(u32_at(&file, 28), 144_000);
        assert_eq!(u32_at(&file, 40), 8_640_000);
        assert_eq!(&file[44..47], [0x01, 0x00, 0x80]);
        assert_eq!(u32_at(&file, 4) as usize, file.len() - 8);
    }

    #[test]
    fn filenames() {
        let tc = |hh, mm, ss, ff| Timecode { hh, mm, ss, ff };
        let name = |c: Config| describe(&c).unwrap().filename;
        assert_eq!(name(config()), "LTC_01000000_1m_30_NDF_FPS_48k_16bit.wav");
        assert_eq!(
            name(Config { start: tc(1, 0, 59, 20), rate: Rate::F29_97, drop_frame: true, ..config() }),
            "LTC_01005920_1m_29_97_DF_FPS_48k_16bit.wav"
        );
        assert_eq!(
            name(Config { start: tc(0, 0, 59, 28), drop_frame: true, sample_rate: 44100, bit_depth: 24, ..config() }),
            "LTC_00005928_1m_30_DF_FPS_44.1k_24bit.wav"
        );
        assert_eq!(
            name(Config { start: tc(23, 59, 59, 24), rate: Rate::F25, bit_depth: 8, ..config() }),
            "LTC_23595924_1m_25_FPS_48k_8bit.wav"
        );
        assert_eq!(
            name(Config { start: tc(10, 0, 0, 0), rate: Rate::F24, length: Timecode::minutes(2), sample_rate: 44100, bit_depth: 8, ..config() }),
            "LTC_10000000_2m_24_FPS_44.1k_8bit.wav"
        );
        assert_eq!(
            name(Config { length: Timecode::minutes(5), preroll_seconds: 2, ..config() }),
            "LTC_01000000_5m_30_NDF_FPS_48k_16bit_PR2s.wav"
        );
        assert_eq!(
            name(Config { start: tc(0, 0, 0, 23), rate: Rate::F23_976, ..config() }),
            "LTC_00000023_1m_23_976_FPS_48k_16bit.wav"
        );
    }

    #[test]
    fn exact_length() {
        let tc = |hh, mm, ss, ff| Timecode { hh, mm, ss, ff };
        let describe = |c: Config| describe(&c);

        let d = describe(Config { length: tc(0, 3, 30, 0), ..config() }).unwrap();
        assert_eq!(d.filename, "LTC_01000000_3m30s_30_NDF_FPS_48k_16bit.wav");
        assert_eq!((d.total_frames, d.last_tc.as_str()), (6300, "01:03:29:29"));

        let name = |length| describe(Config { length, ..config() }).unwrap().filename;
        assert_eq!(name(tc(1, 30, 0, 0)), "LTC_01000000_1h30m_30_NDF_FPS_48k_16bit.wav");
        assert_eq!(name(tc(0, 3, 30, 12)), "LTC_01000000_3m30s12f_30_NDF_FPS_48k_16bit.wav");
        assert_eq!(name(tc(0, 0, 0, 12)), "LTC_01000000_12f_30_NDF_FPS_48k_16bit.wav");

        // Frames count at the rate's nominal frames per second; pre-roll comes on top.
        let d = describe(Config { rate: Rate::F25, length: tc(0, 0, 10, 24), preroll_seconds: 2, ..config() }).unwrap();
        assert_eq!((d.total_frames, d.first_tc.as_str(), d.last_tc.as_str()), (324, "00:59:58:00", "01:00:10:23"));

        let day = Config { length: tc(24, 0, 0, 0), bit_depth: 8, sample_rate: 44100, ..config() };
        assert_eq!(describe(day).unwrap().filename, "LTC_01000000_24h_30_NDF_FPS_44.1k_8bit.wav");

        for (length, message) in [
            (tc(0, 60, 0, 0), "Length minutes must be 0–59"),
            (tc(0, 0, 60, 0), "Length seconds must be 0–59"),
            (tc(0, 0, 0, 30), "Length frames must be 0–29"),
            (tc(0, 0, 0, 0), "Length must be from one frame to 24 hours"),
            (tc(24, 0, 0, 1), "Length must be from one frame to 24 hours"),
        ] {
            assert_eq!(describe(Config { length, ..config() }).unwrap_err(), message);
        }
    }

    #[test]
    fn filename_prefix() {
        let name = |project: &str, number: Option<u32>, track: &str| {
            let c = Config {
                project_name: project.into(),
                track_number: number,
                track_name: track.into(),
                length: Timecode::minutes(5),
                ..config()
            };
            describe(&c).map(|d| d.filename)
        };
        let base = "LTC_01000000_5m_30_NDF_FPS_48k_16bit.wav";
        assert_eq!(name("", None, "").unwrap(), base);
        assert_eq!(name("Jysk Awards", Some(3), "Opening").unwrap(), format!("Jysk Awards_03_Opening_{base}"));
        assert_eq!(name("Show", None, "").unwrap(), format!("Show_{base}"));
        assert_eq!(name("", Some(12), "").unwrap(), format!("12_{base}"));
        assert_eq!(name("", Some(0), "Walk-in").unwrap(), format!("00_Walk-in_{base}"));
        assert_eq!(name("  Show ", Some(123), " ").unwrap(), format!("Show_123_{base}"));
        assert!(name("A/B", None, "").unwrap_err().contains("Project name"));
        assert!(name("", None, "What?").unwrap_err().contains("Track name"));
        assert!(name("", Some(1000), "").is_err());
        assert!(name(&"x".repeat(101), None, "").is_err());
    }

    #[test]
    fn preroll() {
        let c = Config { preroll_seconds: 2, ..config() };
        let d = describe(&c).unwrap();
        assert_eq!(d.first_tc, "00:59:58:00");
        assert_eq!(d.last_tc, "01:00:59:29");
        assert_eq!(d.total_frames, 1860);
        assert_eq!(d.total_samples, 2_976_000);

        let c = Config {
            rate: Rate::F29_97,
            drop_frame: true,
            start: Timecode { hh: 1, mm: 1, ss: 0, ff: 2 },
            preroll_seconds: 2,
            ..config()
        };
        let d = describe(&c).unwrap();
        assert_eq!(d.first_tc, "01:00:58;00");
        assert_eq!(d.last_tc, "01:02:00;03");
        assert_eq!(d.preview_bits[10], 1);

        let c = Config { start: Timecode { hh: 0, mm: 0, ss: 1, ff: 0 }, preroll_seconds: 2, ..config() };
        assert_eq!(describe(&c).unwrap().first_tc, "23:59:59:00");
    }

    #[test]
    fn limits_and_validation() {
        let big = Config { length: Timecode::minutes(1440), bit_depth: 24, ..config() };
        assert!(describe(&big).unwrap_err().contains("4 GiB"));
        let ok = Config { length: Timecode::minutes(1440), bit_depth: 8, sample_rate: 44100, ..config() };
        assert!(describe(&ok).is_ok());

        let bad = |c: Config| assert!(describe(&c).is_err());
        bad(Config { length: Timecode::minutes(0), ..config() });
        bad(Config { length: Timecode::minutes(1441), ..config() });
        bad(Config { preroll_seconds: 601, ..config() });
        bad(Config { sample_rate: 96000, ..config() });
        bad(Config { bit_depth: 32, ..config() });
        bad(Config { level_db: 1, ..config() });
        bad(Config { level_db: -19, ..config() });
        bad(Config { rate: Rate::F25, drop_frame: true, ..config() });
        bad(Config { drop_frame: true, start: Timecode { hh: 1, mm: 1, ss: 0, ff: 0 }, ..config() });
        bad(Config { rate: Rate::F24, start: Timecode { hh: 1, mm: 0, ss: 0, ff: 24 }, ..config() });
    }
}

/// Writes sample files for decoding with external tools:
/// `LTC_OUT=/some/dir cargo test acceptance_files -- --ignored`
#[cfg(test)]
#[test]
#[ignore]
fn acceptance_files() {
    let dir = std::path::PathBuf::from(std::env::var("LTC_OUT").expect("set LTC_OUT to an output directory"));
    let base = Config {
        project_name: String::new(),
        track_name: String::new(),
        track_number: None,
        rate: Rate::F25,
        drop_frame: false,
        start: Timecode { hh: 1, mm: 0, ss: 0, ff: 0 },
        length: Timecode::minutes(1),
        preroll_seconds: 2,
        sample_rate: 48000,
        bit_depth: 16,
        level_db: -6,
    };
    let configs = [
        base.clone(),
        Config { rate: Rate::F29_97, drop_frame: true, start: Timecode { hh: 1, mm: 1, ss: 0, ff: 2 }, ..base.clone() },
        Config { rate: Rate::F23_976, sample_rate: 44100, start: Timecode { hh: 0, mm: 0, ss: 1, ff: 0 }, ..base.clone() },
        Config { rate: Rate::F30, preroll_seconds: 0, ..base },
    ];
    for config in configs {
        let name = describe(&config).unwrap().filename;
        write_file(&config, &dir.join(name)).unwrap();
    }
}
