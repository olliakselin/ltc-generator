use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rate {
    #[serde(rename = "23.976")]
    F23_976,
    #[serde(rename = "24")]
    F24,
    #[serde(rename = "25")]
    F25,
    #[serde(rename = "29.97")]
    F29_97,
    #[serde(rename = "30")]
    F30,
}

impl Rate {
    pub fn nominal(self) -> u32 {
        match self {
            Rate::F23_976 | Rate::F24 => 24,
            Rate::F25 => 25,
            Rate::F29_97 | Rate::F30 => 30,
        }
    }

    /// Exact frame rate as (numerator, denominator).
    pub fn exact(self) -> (u64, u64) {
        match self {
            Rate::F23_976 => (24000, 1001),
            Rate::F24 => (24, 1),
            Rate::F25 => (25, 1),
            Rate::F29_97 => (30000, 1001),
            Rate::F30 => (30, 1),
        }
    }

    pub fn allows_drop_frame(self) -> bool {
        self.nominal() == 30
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timecode {
    pub hh: u8,
    pub mm: u8,
    pub ss: u8,
    pub ff: u8,
}

impl Timecode {
    /// A length of whole minutes. Hours saturate at 255, which no length accepts.
    pub fn minutes(minutes: u32) -> Self {
        Self { hh: u8::try_from(minutes / 60).unwrap_or(u8::MAX), mm: (minutes % 60) as u8, ss: 0, ff: 0 }
    }

    /// `HH:MM:SS:FF`, with `:` or `;` between any of the fields. Whether the numbers exist is for the core to say.
    pub fn parse(text: &str) -> Result<Self, String> {
        let bad = || format!("expected HH:MM:SS:FF, got {text:?}");
        let parts: Vec<u8> = text.split([':', ';']).map(|part| part.parse().map_err(|_| bad())).collect::<Result<_, _>>()?;
        match parts[..] {
            [hh, mm, ss, ff] => Ok(Self { hh, mm, ss, ff }),
            _ => Err(bad()),
        }
    }

    /// A length typed as text, in any of three forms:
    /// - a plain number is minutes: `5`, `90`;
    /// - hours, minutes, seconds and frames with letters, each at most once and in that order: `1h2m30s`, `30s`, `1m25s`, `90m`,
    ///   `3m30s12f`. Hours, minutes and seconds carry over (`90s` is `00:01:30`); frames do not, since their limit is the rate's;
    /// - a timecode measure, `HH:MM:SS:FF`, taken as it is.
    ///
    /// Whether the length is allowed is for the core to say.
    pub fn parse_length(text: &str) -> Result<Self, String> {
        let bad = || format!("expected minutes, a length like 1h2m30s, or HH:MM:SS:FF, got {text:?}");
        let text = text.trim();
        if text.contains([':', ';']) {
            return Self::parse(text);
        }
        if let Ok(minutes) = text.parse::<u32>() {
            return Self::from_seconds(u64::from(minutes) * 60, 0).ok_or_else(bad);
        }
        let (mut seconds, mut frames, mut last, mut digits) = (0u64, 0u8, 0, String::new());
        for c in text.chars() {
            if c.is_ascii_digit() {
                digits.push(c);
                continue;
            }
            let (rank, unit) = match c.to_ascii_lowercase() {
                'h' => (1, 3600),
                'm' => (2, 60),
                's' => (3, 1),
                'f' => (4, 0),
                _ => return Err(bad()),
            };
            let n: u64 = digits.parse().map_err(|_| bad())?;
            digits.clear();
            if rank <= last {
                return Err(bad());
            }
            last = rank;
            if unit == 0 {
                frames = u8::try_from(n).map_err(|_| bad())?;
            } else {
                seconds = n.checked_mul(unit).and_then(|n| n.checked_add(seconds)).ok_or_else(bad)?;
            }
        }
        if last == 0 || !digits.is_empty() {
            return Err(bad());
        }
        Self::from_seconds(seconds, frames).ok_or_else(bad)
    }

    fn from_seconds(seconds: u64, ff: u8) -> Option<Self> {
        Some(Self { hh: u8::try_from(seconds / 3600).ok()?, mm: (seconds % 3600 / 60) as u8, ss: (seconds % 60) as u8, ff })
    }

    pub fn display(self, drop_frame: bool) -> String {
        let sep = if drop_frame { ';' } else { ':' };
        format!("{:02}:{:02}:{:02}{}{:02}", self.hh, self.mm, self.ss, sep, self.ff)
    }
}

/// Frame counting scheme: nominal frames per second plus drop-frame flag.
#[derive(Clone, Copy, Debug)]
pub struct Counting {
    nominal: u32,
    drop_frame: bool,
}

const DF_FRAMES_PER_10_MIN: u32 = 17982;
const DF_FRAMES_PER_MIN: u32 = 1798;

impl Counting {
    pub fn new(rate: Rate, drop_frame: bool) -> Result<Self, String> {
        if drop_frame && !rate.allows_drop_frame() {
            return Err("Drop frame is only valid at 29.97 and 30 fps".into());
        }
        Ok(Self { nominal: rate.nominal(), drop_frame })
    }

    pub fn frames_per_day(self) -> u32 {
        if self.drop_frame {
            144 * DF_FRAMES_PER_10_MIN
        } else {
            86400 * self.nominal
        }
    }

    pub fn validate(self, tc: Timecode) -> Result<(), String> {
        if tc.hh > 23 {
            return Err("Hours must be 0–23".into());
        }
        if tc.mm > 59 {
            return Err("Minutes must be 0–59".into());
        }
        if tc.ss > 59 {
            return Err("Seconds must be 0–59".into());
        }
        if u32::from(tc.ff) >= self.nominal {
            return Err(format!("Frames must be 0–{}", self.nominal - 1));
        }
        if self.drop_frame && tc.ss == 0 && tc.ff < 2 && tc.mm % 10 != 0 {
            return Err(format!("{} does not exist in drop-frame timecode", tc.display(true)));
        }
        Ok(())
    }

    /// `tc` must have passed `validate`.
    pub fn frame_number(self, tc: Timecode) -> u32 {
        let (h, m, s, f) = (u32::from(tc.hh), u32::from(tc.mm), u32::from(tc.ss), u32::from(tc.ff));
        let n = self.nominal * (3600 * h + 60 * m + s) + f;
        if self.drop_frame {
            let minutes = 60 * h + m;
            n - 2 * (minutes - minutes / 10)
        } else {
            n
        }
    }

    /// `n` must be below `frames_per_day`.
    pub fn timecode(self, n: u32) -> Timecode {
        assert!(n < self.frames_per_day(), "frame number out of range");
        let n = if self.drop_frame {
            let d = n / DF_FRAMES_PER_10_MIN;
            let r = n % DF_FRAMES_PER_10_MIN;
            n + 18 * d + if r >= 2 { 2 * ((r - 2) / DF_FRAMES_PER_MIN) } else { 0 }
        } else {
            n
        };
        let secs = n / self.nominal;
        Timecode {
            hh: (secs / 3600) as u8,
            mm: (secs / 60 % 60) as u8,
            ss: (secs % 60) as u8,
            ff: (n % self.nominal) as u8,
        }
    }

    /// Frame number `frames` before `n`, wrapping backwards through midnight.
    pub fn rewind(self, n: u32, frames: u32) -> u32 {
        let day = self.frames_per_day();
        (n + day - frames % day) % day
    }

    pub fn advance(self, n: u32, frames: u32) -> u32 {
        ((u64::from(n) + u64::from(frames)) % u64::from(self.frames_per_day())) as u32
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_lengths() {
        let tc = |hh, mm, ss, ff| Timecode { hh, mm, ss, ff };
        for (text, expected) in [
            ("5", tc(0, 5, 0, 0)),
            ("90", tc(1, 30, 0, 0)),
            ("1440", tc(24, 0, 0, 0)),
            ("30s", tc(0, 0, 30, 0)),
            ("1m25s", tc(0, 1, 25, 0)),
            ("1h2m30s", tc(1, 2, 30, 0)),
            ("90m", tc(1, 30, 0, 0)),
            ("90s", tc(0, 1, 30, 0)),
            ("3m30s12f", tc(0, 3, 30, 12)),
            ("12f", tc(0, 0, 0, 12)),
            (" 2H3M ", tc(2, 3, 0, 0)),
            ("00:03:30:12", tc(0, 3, 30, 12)),
            ("00;03;30;12", tc(0, 3, 30, 12)),
        ] {
            assert_eq!(Timecode::parse_length(text), Ok(expected), "{text}");
        }
        for text in ["", "m", "1x", "1h2", "30s1m", "1m1m", "1h 2m", "-5", "1.5m", "1:00", "300h", "99999999999s", "256f"] {
            assert!(Timecode::parse_length(text).is_err(), "{text:?}");
        }
    }

    use super::*;

    fn tc(hh: u8, mm: u8, ss: u8, ff: u8) -> Timecode {
        Timecode { hh, mm, ss, ff }
    }

    fn df() -> Counting {
        Counting::new(Rate::F29_97, true).unwrap()
    }

    #[test]
    fn round_trip_every_frame_number() {
        for (rate, drop) in [
            (Rate::F24, false),
            (Rate::F25, false),
            (Rate::F30, false),
            (Rate::F29_97, true),
        ] {
            let c = Counting::new(rate, drop).unwrap();
            for n in 0..c.frames_per_day() {
                let t = c.timecode(n);
                c.validate(t).unwrap();
                assert_eq!(c.frame_number(t), n);
            }
        }
    }

    #[test]
    fn df_minute_boundaries_over_a_day() {
        let c = df();
        for h in 0..24u8 {
            for m in 0..60u8 {
                let first = if m % 10 == 0 { tc(h, m, 0, 0) } else { tc(h, m, 0, 2) };
                let n = c.frame_number(first);
                assert_eq!(c.timecode(n), first);
                if n > 0 {
                    let prev = c.timecode(n - 1);
                    assert_eq!((prev.ss, prev.ff), (59, 29));
                }
            }
        }
        assert_eq!(c.frames_per_day(), 2_589_408);
    }

    #[test]
    fn increments() {
        let c = df();
        let next = |c: Counting, t| c.timecode(c.advance(c.frame_number(t), 1));
        assert_eq!(next(c, tc(1, 0, 59, 29)), tc(1, 1, 0, 2));
        assert_eq!(next(c, tc(0, 9, 59, 29)), tc(0, 10, 0, 0));
        assert_eq!(next(c, tc(23, 59, 59, 29)), tc(0, 0, 0, 0));
        let ndf = Counting::new(Rate::F30, false).unwrap();
        assert_eq!(next(ndf, tc(23, 59, 59, 29)), tc(0, 0, 0, 0));
        let pal = Counting::new(Rate::F25, false).unwrap();
        assert_eq!(next(pal, tc(23, 59, 59, 24)), tc(0, 0, 0, 0));
    }

    #[test]
    fn preroll_vectors() {
        let back = |rate, drop, t, secs: u32| {
            let c = Counting::new(rate, drop).unwrap();
            c.timecode(c.rewind(c.frame_number(t), secs * rate.nominal()))
        };
        assert_eq!(back(Rate::F30, false, tc(1, 0, 0, 0), 2), tc(0, 59, 58, 0));
        assert_eq!(back(Rate::F30, false, tc(0, 0, 1, 0), 2), tc(23, 59, 59, 0));
        assert_eq!(back(Rate::F29_97, true, tc(1, 1, 0, 2), 2), tc(1, 0, 58, 0));
        assert_eq!(back(Rate::F25, false, tc(1, 0, 0, 0), 2), tc(0, 59, 58, 0));
    }

    #[test]
    fn validation() {
        let c = df();
        assert!(c.validate(tc(1, 1, 0, 0)).is_err());
        assert!(c.validate(tc(1, 1, 0, 1)).is_err());
        assert!(c.validate(tc(1, 1, 0, 2)).is_ok());
        assert!(c.validate(tc(1, 10, 0, 0)).is_ok());
        assert!(Counting::new(Rate::F25, true).is_err());
        assert!(Counting::new(Rate::F30, true).is_ok());
        let film = Counting::new(Rate::F23_976, false).unwrap();
        assert!(film.validate(tc(0, 0, 0, 23)).is_ok());
        assert!(film.validate(tc(0, 0, 0, 24)).is_err());
        assert!(film.validate(tc(24, 0, 0, 0)).is_err());
    }
}
