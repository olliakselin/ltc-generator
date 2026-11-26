//! Display strings for the values the macOS app shows (through `ffi`).

use crate::timecode::Rate;

pub fn rate_label(rate: Rate) -> &'static str {
    match rate {
        Rate::F23_976 => "23.976 fps",
        Rate::F24 => "24 fps",
        Rate::F25 => "25 fps",
        Rate::F29_97 => "29.97 fps",
        Rate::F30 => "30 fps",
    }
}

/// The frame rate, with NDF or DF where the rate allows drop frame.
pub fn rate_text(rate: Rate, drop_frame: bool) -> String {
    let counting = match (rate.allows_drop_frame(), drop_frame) {
        (false, _) => "",
        (true, false) => " NDF",
        (true, true) => " DF",
    };
    format!("{}{counting}", rate_label(rate))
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

/// Wall-clock duration and frame count.
pub fn length_text(total_samples: u64, sample_rate: u32, total_frames: u32) -> String {
    format!(
        "{} · {} frames",
        format_duration(total_samples as f64 / f64::from(sample_rate)),
        group_thousands(total_frames)
    )
}

pub fn format_text(sample_rate: u32, bit_depth: u8) -> String {
    format!("{sample_rate} Hz · {bit_depth}-bit")
}

/// Peak level read from a file, with a typographic minus.
pub fn peak_text(level_db: f64) -> String {
    format!("{level_db:.1} dBFS").replace('-', "−")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting() {
        assert_eq!(format_bytes(28_800_044), "27.5 MiB");
        assert_eq!(format_bytes(3 << 30), "3.00 GiB");
        assert_eq!(format_duration(300.0), "5 min 0 s");
        assert_eq!(format_duration(3725.4), "1 h 2 min 5 s");
        assert_eq!(group_thousands(9000), "9,000");
        assert_eq!(group_thousands(2_592_000), "2,592,000");
        assert_eq!(group_thousands(999), "999");
        assert_eq!(length_text(2_978_976, 48000, 1860), "1 min 2 s · 1,860 frames");
        assert_eq!(format_text(44100, 8), "44100 Hz · 8-bit");
        assert_eq!(peak_text(-6.0001), "−6.0 dBFS");
        assert_eq!(peak_text(0.0), "0.0 dBFS");
    }

    #[test]
    fn rates() {
        assert_eq!(rate_label(Rate::F23_976), "23.976 fps");
        assert_eq!(rate_text(Rate::F29_97, true), "29.97 fps DF");
        assert_eq!(rate_text(Rate::F30, false), "30 fps NDF");
        assert_eq!(rate_text(Rate::F25, false), "25 fps");
    }

    #[test]
    fn half_cells_follow_biphase_mark() {
        assert_eq!(half_cells(&[0, 1, 0]), vec![false, false, true, false, true, true]);
    }
}
