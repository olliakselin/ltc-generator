//! Pure presentation logic: turning edits into `Config` changes and `Config`/`Derived` into display values.

use std::path::PathBuf;

use crate::job::{Config, Derived};
use crate::read::Reading;
use crate::timecode::Rate;
use crate::Field;

pub const RATES: [Rate; 5] = [Rate::F23_976, Rate::F24, Rate::F25, Rate::F29_97, Rate::F30];
pub const RATE_LABELS: [&str; 5] = ["23.976 fps", "24 fps", "25 fps", "29.97 fps", "30 fps"];
pub const SAMPLE_RATES: [u32; 2] = [44100, 48000];
pub const SAMPLE_RATE_LABELS: [&str; 2] = ["44100 Hz", "48000 Hz"];
pub const BIT_DEPTHS: [u8; 3] = [8, 16, 24];
pub const BIT_DEPTH_LABELS: [&str; 3] = ["8-bit", "16-bit", "24-bit"];

/// Height of the waveform drawing, in logical pixels.
pub const WAVE_HEIGHT: f32 = 120.0;
const WAVE_MID: f32 = WAVE_HEIGHT / 2.0;
const WAVE_FULL: f32 = WAVE_HEIGHT / 2.0 - 10.0;

pub fn index_of<T: PartialEq>(options: &[T], value: T) -> usize {
    options.iter().position(|o| *o == value).expect("value is one of the options")
}

/// Range and display of an integer field. Out-of-range values are not clamped: the core rejects them.
struct IntSpec {
    min: u32,
    max: u32,
    padded: bool,
}

impl IntSpec {
    fn width(&self) -> usize {
        self.max.to_string().len()
    }
}

fn int_spec(config: &Config, field: Field) -> IntSpec {
    match field {
        Field::Hours => IntSpec { min: 0, max: 23, padded: true },
        Field::Minutes | Field::Seconds => IntSpec { min: 0, max: 59, padded: true },
        Field::Frames => IntSpec { min: 0, max: config.rate.nominal() - 1, padded: true },
        Field::Duration => IntSpec { min: 1, max: 1440, padded: false },
        Field::Preroll => IntSpec { min: 0, max: 600, padded: false },
        Field::TrackNumber => IntSpec { min: 0, max: 999, padded: false },
        Field::ProjectName | Field::TrackName => unreachable!("{field:?} is not an integer field"),
    }
}

/// The last `width` digits of `text`, ignoring everything else. `None` when there are no digits.
pub fn last_digits(text: &str, width: usize) -> Option<u32> {
    let digits: Vec<char> = text.chars().filter(char::is_ascii_digit).collect();
    let tail: String = digits[digits.len().saturating_sub(width)..].iter().collect();
    tail.parse().ok()
}

fn get_int(config: &Config, field: Field) -> u32 {
    match field {
        Field::Hours => config.start.hh.into(),
        Field::Minutes => config.start.mm.into(),
        Field::Seconds => config.start.ss.into(),
        Field::Frames => config.start.ff.into(),
        Field::Duration => config.duration_minutes,
        Field::Preroll => config.preroll_seconds,
        Field::TrackNumber => config.track_number.expect("track number is set"),
        Field::ProjectName | Field::TrackName => unreachable!("{field:?} is not an integer field"),
    }
}

fn set_int(config: &mut Config, field: Field, value: u32) {
    // Timecode fields hold at most two digits, so the narrowing cannot fail.
    let byte = || u8::try_from(value).expect("at most two digits");
    match field {
        Field::Hours => config.start.hh = byte(),
        Field::Minutes => config.start.mm = byte(),
        Field::Seconds => config.start.ss = byte(),
        Field::Frames => config.start.ff = byte(),
        Field::Duration => config.duration_minutes = value,
        Field::Preroll => config.preroll_seconds = value,
        Field::TrackNumber => config.track_number = Some(value),
        Field::ProjectName | Field::TrackName => unreachable!("{field:?} is not an integer field"),
    }
}

/// Applies text typed into `field`.
pub fn edit(config: &mut Config, field: Field, text: &str) {
    match field {
        Field::ProjectName => config.project_name = text.to_string(),
        Field::TrackName => config.track_name = text.to_string(),
        Field::TrackNumber => config.track_number = last_digits(text, 3),
        _ => {
            let width = int_spec(config, field).width();
            set_int(config, field, last_digits(text, width).unwrap_or(0));
        }
    }
}

/// Arrow up (+1) / down (−1) in an integer field, stopping at the field's range.
pub fn step(config: &mut Config, field: Field, delta: i32) {
    let spec = int_spec(config, field);
    let value = get_int(config, field);
    let next = if delta > 0 { spec.max.min(value + 1) } else { spec.min.max(value.saturating_sub(1)) };
    set_int(config, field, next);
}

pub fn set_rate(config: &mut Config, rate: Rate) {
    config.rate = rate;
    config.drop_frame = rate.allows_drop_frame() && config.drop_frame;
}

/// What an integer field displays.
pub fn int_text(config: &Config, field: Field) -> String {
    if field == Field::TrackNumber && config.track_number.is_none() {
        return String::new();
    }
    let spec = int_spec(config, field);
    let value = get_int(config, field);
    if spec.padded {
        format!("{value:0width$}", width = spec.width())
    } else {
        value.to_string()
    }
}

fn minus(value: i8) -> String {
    if value == 0 {
        "0".into()
    } else {
        format!("−{}", -i16::from(value))
    }
}

pub fn amplitude(level_db: i8) -> f64 {
    10f64.powf(f64::from(level_db) / 20.0)
}

pub fn level_text(level_db: i8) -> String {
    format!("{} dBFS", minus(level_db))
}

pub fn amplitude_text(level_db: i8) -> String {
    format!("Amplitude: {}%", (100.0 * amplitude(level_db)).round())
}

pub fn format_bytes(bytes: u64) -> String {
    let b = bytes as f64;
    if bytes >= 1 << 30 {
        format!("{:.2} GiB", b / (1u64 << 30) as f64)
    } else {
        format!("{:.1} MiB", b / (1u64 << 20) as f64)
    }
}

pub fn format_duration(seconds: f64) -> String {
    let total = seconds.round() as u64;
    let (h, m, s) = (total / 3600, total % 3600 / 60, total % 60);
    let hours = if h > 0 { format!("{h} h ") } else { String::new() };
    format!("{hours}{m} min {s} s")
}

fn group_thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Aligned "label: value" lines for the log.
fn rows(rows: &[(&str, String)]) -> Vec<String> {
    rows.iter().map(|(label, value)| format!("{label:<16}{value}")).collect()
}

/// Wall-clock duration and frame count.
fn length_text(total_samples: u64, sample_rate: u32, total_frames: u32) -> String {
    format!(
        "{} · {} frames",
        format_duration(total_samples as f64 / f64::from(sample_rate)),
        group_thousands(total_frames)
    )
}

pub fn derived_lines(derived: &Derived, sample_rate: u32) -> Vec<String> {
    rows(&[
        ("File:", derived.filename.clone()),
        ("File starts at:", derived.first_tc.clone()),
        ("Ends at:", derived.last_tc.clone()),
        ("Length:", length_text(derived.total_samples, sample_rate, derived.total_frames)),
        ("Size:", format_bytes(derived.file_bytes)),
    ])
}

/// What was read from a file, with the labels `derived_lines` uses for the same values.
pub fn reading_lines(reading: &Reading) -> Vec<String> {
    let counting = match (reading.rate.allows_drop_frame(), reading.drop_frame) {
        (false, _) => "",
        (true, false) => " NDF",
        (true, true) => " DF",
    };
    rows(&[
        ("Frame rate:", format!("{}{counting}", RATE_LABELS[index_of(&RATES, reading.rate)])),
        ("File starts at:", reading.first_tc.clone()),
        ("Ends at:", reading.last_tc.clone()),
        ("Length:", length_text(reading.total_samples, reading.sample_rate, reading.total_frames)),
        ("Format:", format!("{} Hz · {}-bit", reading.sample_rate, reading.bit_depth)),
        ("Level:", format!("{:.1} dBFS", reading.level_db).replace('-', "−")),
    ])
}

/// A file given to the reader and, once it has been read, what was found.
pub type ReadEntry = (PathBuf, Option<Result<Reading, String>>);

/// The Read log: one block per file, in the order the files were given.
pub fn read_log(entries: &[ReadEntry]) -> String {
    let block = |(path, result): &ReadEntry| {
        let mut lines = rows(&[("File:", path.display().to_string())]);
        match result {
            None => lines.push("Reading…".into()),
            Some(Ok(reading)) => lines.extend(reading_lines(reading)),
            Some(Err(error)) => lines.push(error.clone()),
        }
        lines.join("\n")
    };
    entries.iter().map(block).collect::<Vec<_>>().join("\n\n")
}

/// Biphase-mark: toggle at the start of every bit cell, and again mid-cell for a 1. First half-cell low.
pub fn half_cells(bits: &[u8]) -> Vec<bool> {
    let mut out = Vec::with_capacity(bits.len() * 2);
    let mut high = true;
    for &bit in bits {
        high = !high;
        out.push(high);
        if bit == 1 {
            high = !high;
        }
        out.push(high);
    }
    out
}

pub struct Waveform {
    /// SVG path commands. x is in half-cells (viewbox width = `cells`), y in pixels (viewbox height = `WAVE_HEIGHT`).
    pub commands: String,
    pub cells: usize,
    /// y of the full-scale and centre guides.
    pub guides: [f32; 3],
    /// y of the level label, below the full-scale label when they would overlap. `None` at 0 dB.
    pub level_label: Option<(String, f32)>,
}

pub fn waveform(bits: &[u8], level_db: i8) -> Waveform {
    let swing = WAVE_FULL * amplitude(level_db) as f32;
    let (y_high, y_low) = (WAVE_MID - swing, WAVE_MID + swing);
    let cells = half_cells(bits);
    let mut commands = String::new();
    for (i, &high) in cells.iter().enumerate() {
        let y = if high { y_high } else { y_low };
        let verb = if i == 0 { 'M' } else { 'L' };
        commands.push_str(&format!("{verb}{i} {y} L{} {y} ", i + 1));
    }
    let top = WAVE_MID - WAVE_FULL;
    Waveform {
        commands: commands.trim_end().to_string(),
        cells: cells.len(),
        guides: [top, WAVE_MID, WAVE_MID + WAVE_FULL],
        level_label: (level_db < 0).then(|| (format!("{} dB", minus(level_db)), y_high.max(top + 11.0))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_digits_keeps_the_tail_and_ignores_non_digits() {
        assert_eq!(last_digits("013", 2), Some(13));
        assert_eq!(last_digits("1a2", 3), Some(12));
        assert_eq!(last_digits("abc", 2), None);
        assert_eq!(last_digits("", 4), None);
        assert_eq!(last_digits("99999", 4), Some(9999));
    }

    #[test]
    fn edit_and_display_timecode_fields() {
        let mut c = Config::default();
        edit(&mut c, Field::Minutes, "005");
        assert_eq!(c.start.mm, 5);
        assert_eq!(int_text(&c, Field::Minutes), "05");
        edit(&mut c, Field::Frames, "");
        assert_eq!(c.start.ff, 0);
        // No clamping: the core reports the error.
        edit(&mut c, Field::Seconds, "75");
        assert_eq!(c.start.ss, 75);
    }

    #[test]
    fn track_number_is_optional() {
        let mut c = Config::default();
        assert_eq!(int_text(&c, Field::TrackNumber), "");
        edit(&mut c, Field::TrackNumber, "1234");
        assert_eq!(c.track_number, Some(234));
        assert_eq!(int_text(&c, Field::TrackNumber), "234");
        edit(&mut c, Field::TrackNumber, "x");
        assert_eq!(c.track_number, None);
    }

    #[test]
    fn step_stops_at_range() {
        let mut c = Config::default();
        c.start.hh = 23;
        step(&mut c, Field::Hours, 1);
        assert_eq!(c.start.hh, 23);
        c.duration_minutes = 1;
        step(&mut c, Field::Duration, -1);
        assert_eq!(c.duration_minutes, 1);
        set_rate(&mut c, Rate::F25);
        c.start.ff = 23;
        step(&mut c, Field::Frames, 1);
        step(&mut c, Field::Frames, 1);
        assert_eq!(c.start.ff, 24);
    }

    #[test]
    fn rate_change_clears_drop_frame_where_not_allowed() {
        let mut c = Config::default();
        c.drop_frame = true;
        set_rate(&mut c, Rate::F29_97);
        assert!(c.drop_frame);
        set_rate(&mut c, Rate::F25);
        assert!(!c.drop_frame);
        set_rate(&mut c, Rate::F30);
        assert!(!c.drop_frame);
    }

    #[test]
    fn formatting() {
        assert_eq!(format_bytes(28_800_044), "27.5 MiB");
        assert_eq!(format_bytes(3 << 30), "3.00 GiB");
        assert_eq!(format_duration(300.0), "5 min 0 s");
        assert_eq!(format_duration(3725.4), "1 h 2 min 5 s");
        assert_eq!(group_thousands(9000), "9,000");
        assert_eq!(group_thousands(2_592_000), "2,592,000");
        assert_eq!(group_thousands(999), "999");
        assert_eq!(level_text(-6), "−6 dBFS");
        assert_eq!(level_text(0), "0 dBFS");
        assert_eq!(amplitude_text(-6), "Amplitude: 50%");
    }

    #[test]
    fn reading_lines_match_the_derived_labels() {
        let reading = Reading {
            rate: Rate::F29_97,
            drop_frame: true,
            first_tc: "01:00:58;00".into(),
            last_tc: "01:02:00;03".into(),
            total_frames: 1860,
            total_samples: 2_978_976,
            sample_rate: 48000,
            bit_depth: 16,
            level_db: -6.0001,
        };
        assert_eq!(
            reading_lines(&reading),
            [
                "Frame rate:     29.97 fps DF",
                "File starts at: 01:00:58;00",
                "Ends at:        01:02:00;03",
                "Length:         1 min 2 s · 1,860 frames",
                "Format:         48000 Hz · 16-bit",
                "Level:          −6.0 dBFS",
            ]
        );
        let line = |rate, drop_frame| reading_lines(&Reading { rate, drop_frame, ..reading.clone() }).remove(0);
        assert_eq!(line(Rate::F30, false), "Frame rate:     30 fps NDF");
        assert_eq!(line(Rate::F25, false), "Frame rate:     25 fps");

        let entries = [
            (PathBuf::from("/a/good.wav"), Some(Ok(Reading { rate: Rate::F25, drop_frame: false, ..reading }))),
            (PathBuf::from("/a/bad.wav"), Some(Err("Not a WAV file".into()))),
            (PathBuf::from("/a/slow.wav"), None),
        ];
        assert_eq!(
            read_log(&entries),
            "File:           /a/good.wav\n\
             Frame rate:     25 fps\n\
             File starts at: 01:00:58;00\n\
             Ends at:        01:02:00;03\n\
             Length:         1 min 2 s · 1,860 frames\n\
             Format:         48000 Hz · 16-bit\n\
             Level:          −6.0 dBFS\n\
             \n\
             File:           /a/bad.wav\n\
             Not a WAV file\n\
             \n\
             File:           /a/slow.wav\n\
             Reading…"
        );
        assert_eq!(read_log(&[]), "");
    }

    #[test]
    fn half_cells_follow_biphase_mark() {
        assert_eq!(half_cells(&[0, 1, 0]), vec![false, false, true, false, true, true]);
    }

    #[test]
    fn waveform_path_and_labels() {
        let w = waveform(&[0, 1], 0);
        assert_eq!(w.cells, 4);
        assert_eq!(w.commands, "M0 110 L1 110 L1 110 L2 110 L2 10 L3 10 L3 110 L4 110");
        assert_eq!(w.guides, [10.0, 60.0, 110.0]);
        assert!(w.level_label.is_none());
        let (text, y) = waveform(&[0], -6).level_label.unwrap();
        assert_eq!(text, "−6 dB");
        assert!((y - (60.0 - 50.0 * amplitude(-6) as f32)).abs() < 1e-4);
        // Near full scale the label moves down so it does not overlap "0 dB".
        assert_eq!(waveform(&[0], -1).level_label.unwrap().1, 21.0);
    }
}
