use std::io::{self, Write};

pub const SOFTWARE: &str = "LTC Generator";
pub const COMMENT: &str = "SMPTE 12M Linear Timecode";

const HEADER_BYTES: u64 = 44;

fn bytes_per_sample(bit_depth: u8) -> u64 {
    u64::from(bit_depth / 8)
}

fn info_entry(id: &[u8; 4], text: &str) -> Vec<u8> {
    let size = text.len() + 1;
    let mut out = Vec::from(id);
    out.extend((size as u32).to_le_bytes());
    out.extend(text.as_bytes());
    out.push(0);
    if size % 2 == 1 {
        out.push(0);
    }
    out
}

fn list_chunk() -> Vec<u8> {
    let mut body = Vec::from(b"INFO");
    body.extend(info_entry(b"ISFT", SOFTWARE));
    body.extend(info_entry(b"ICMT", COMMENT));
    let mut out = Vec::from(b"LIST");
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

pub fn data_bytes(total_samples: u64, bit_depth: u8) -> u64 {
    total_samples * bytes_per_sample(bit_depth)
}

pub fn file_bytes(total_samples: u64, bit_depth: u8) -> u64 {
    let data = data_bytes(total_samples, bit_depth);
    HEADER_BYTES + data + data % 2 + list_chunk().len() as u64
}

/// The two sample values of the square wave, packed little-endian.
pub struct Levels {
    high: [u8; 3],
    low: [u8; 3],
    width: usize,
}

impl Levels {
    pub fn new(bit_depth: u8, level_db: i8) -> Self {
        let amplitude = 10f64.powf(f64::from(level_db) / 20.0);
        let pack = |v: i32| {
            let b = v.to_le_bytes();
            [b[0], b[1], b[2]]
        };
        let (high, low) = match bit_depth {
            8 => {
                let a = (127.0 * amplitude).round() as i32;
                (pack(128 + a), pack(128 - a))
            }
            16 => {
                let a = (32767.0 * amplitude).round() as i32;
                (pack(a), pack(-a))
            }
            24 => {
                let a = (8_388_607.0 * amplitude).round() as i32;
                (pack(a), pack(-a))
            }
            _ => panic!("unsupported bit depth {bit_depth}"),
        };
        Self { high, low, width: usize::from(bit_depth / 8) }
    }

    pub fn bytes(&self, high: bool) -> &[u8] {
        if high {
            &self.high[..self.width]
        } else {
            &self.low[..self.width]
        }
    }
}

pub fn write_header(w: &mut impl Write, sample_rate: u32, bit_depth: u8, total_samples: u64) -> io::Result<()> {
    let riff_size = u32::try_from(file_bytes(total_samples, bit_depth) - 8)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "file exceeds the 4 GiB WAV limit"))?;
    let block_align = bit_depth / 8;
    w.write_all(b"RIFF")?;
    w.write_all(&riff_size.to_le_bytes())?;
    w.write_all(b"WAVE")?;
    w.write_all(b"fmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?; // PCM
    w.write_all(&1u16.to_le_bytes())?; // mono
    w.write_all(&sample_rate.to_le_bytes())?;
    w.write_all(&(sample_rate * u32::from(block_align)).to_le_bytes())?;
    w.write_all(&u16::from(block_align).to_le_bytes())?;
    w.write_all(&u16::from(bit_depth).to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&(data_bytes(total_samples, bit_depth) as u32).to_le_bytes())
}

/// Pads the data chunk to even length and appends LIST/INFO.
pub fn write_trailer(w: &mut impl Write, total_samples: u64, bit_depth: u8) -> io::Result<()> {
    if data_bytes(total_samples, bit_depth) % 2 == 1 {
        w.write_all(&[0])?;
    }
    w.write_all(&list_chunk())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels() {
        let l = Levels::new(16, -6);
        assert_eq!(l.bytes(true), 16422i16.to_le_bytes());
        assert_eq!(l.bytes(false), (-16422i16).to_le_bytes());
        let l = Levels::new(16, -3);
        assert_eq!(l.bytes(true), 23197i16.to_le_bytes());
        let l = Levels::new(24, 0);
        assert_eq!(l.bytes(true), [0xff, 0xff, 0x7f]);
        assert_eq!(l.bytes(false), [0x01, 0x00, 0x80]);
        let l = Levels::new(8, 0);
        assert_eq!((l.bytes(true), l.bytes(false)), (&[255u8][..], &[1u8][..]));
        let l = Levels::new(8, -18);
        assert_eq!((l.bytes(true), l.bytes(false)), (&[144u8][..], &[112u8][..]));
    }

    #[test]
    fn list_chunk_layout() {
        let c = list_chunk();
        assert_eq!(c.len() % 2, 0);
        assert_eq!(&c[..4], b"LIST");
        assert_eq!(u32::from_le_bytes(c[4..8].try_into().unwrap()) as usize, c.len() - 8);
        assert_eq!(&c[8..16], b"INFOISFT");
        assert_eq!(u32::from_le_bytes(c[16..20].try_into().unwrap()), 14);
        assert_eq!(&c[20..34], b"LTC Generator\0");
        assert_eq!(&c[34..38], b"ICMT");
        assert_eq!(u32::from_le_bytes(c[38..42].try_into().unwrap()), 26);
        assert_eq!(&c[42..], b"SMPTE 12M Linear Timecode\0");
    }
}
