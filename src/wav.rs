use std::io::{self, Read, Write};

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

/// Largest sample magnitude used at 0 dBFS.
pub fn full_scale(bit_depth: u8) -> f64 {
    match bit_depth {
        8 => 127.0,
        16 => 32767.0,
        24 => 8_388_607.0,
        _ => panic!("unsupported bit depth {bit_depth}"),
    }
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
        let a = (full_scale(bit_depth) * amplitude).round() as i32;
        let (high, low) = if bit_depth == 8 { (pack(128 + a), pack(128 - a)) } else { (pack(a), pack(-a)) };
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

pub struct Format {
    pub sample_rate: u32,
    pub bit_depth: u8,
    pub total_samples: u64,
}

fn skip(r: &mut impl Read, bytes: u64) -> Result<(), String> {
    match io::copy(&mut r.take(bytes), &mut io::sink()) {
        Ok(skipped) if skipped == bytes => Ok(()),
        _ => Err("WAV file is truncated".into()),
    }
}

/// Reads up to the first sample. Accepts mono PCM at 8, 16 or 24 bits only.
pub fn read_header(r: &mut impl Read) -> Result<Format, String> {
    let mut riff = [0u8; 12];
    if r.read_exact(&mut riff).is_err() || &riff[..4] != b"RIFF" || &riff[8..] != b"WAVE" {
        return Err("Not a WAV file".into());
    }
    let mut format = None;
    loop {
        let mut head = [0u8; 8];
        r.read_exact(&mut head).map_err(|_| "WAV file has no data chunk")?;
        let size = u64::from(u32::from_le_bytes(head[4..].try_into().unwrap()));
        match &head[..4] {
            b"fmt " => {
                let mut body = [0u8; 16];
                if size < 16 || r.read_exact(&mut body).is_err() {
                    return Err("WAV fmt chunk is too short".into());
                }
                skip(r, size - 16 + size % 2)?;
                let u16_at = |at: usize| u16::from_le_bytes([body[at], body[at + 1]]);
                let (tag, channels, bits) = (u16_at(0), u16_at(2), u16_at(14));
                if tag != 1 {
                    return Err(format!("Only PCM WAV files can be read (this one has format tag {tag})"));
                }
                if channels != 1 {
                    return Err(format!("Only mono files can be read (this one has {channels} channels)"));
                }
                if ![8, 16, 24].contains(&bits) {
                    return Err(format!("Only 8, 16 and 24-bit files can be read (this one is {bits}-bit)"));
                }
                format = Some((u32::from_le_bytes(body[4..8].try_into().unwrap()), bits as u8));
            }
            b"data" => {
                let (sample_rate, bit_depth) = format.ok_or("WAV file has no fmt chunk before the data")?;
                let width = bytes_per_sample(bit_depth);
                if size % width != 0 {
                    return Err("WAV data chunk ends inside a sample".into());
                }
                return Ok(Format { sample_rate, bit_depth, total_samples: size / width });
            }
            _ => skip(r, size + size % 2)?,
        }
    }
}

/// Signed value of one little-endian sample of 1, 2 or 3 bytes, centred on zero.
pub fn sample(bytes: &[u8]) -> i32 {
    match *bytes {
        [a] => i32::from(a) - 128,
        [a, b] => i32::from(i16::from_le_bytes([a, b])),
        [a, b, c] => i32::from_le_bytes([0, a, b, c]) >> 8,
        _ => panic!("unsupported sample width {}", bytes.len()),
    }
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

    #[test]
    fn samples() {
        assert_eq!((sample(&[0]), sample(&[128]), sample(&[255])), (-128, 0, 127));
        assert_eq!(sample(&(-16422i16).to_le_bytes()), -16422);
        assert_eq!((sample(&[0xff, 0xff, 0x7f]), sample(&[0x01, 0x00, 0x80])), (8_388_607, -8_388_607));
    }

    fn header(tag: u16, channels: u16, bits: u16, extra: &[u8], data_bytes: u32) -> Vec<u8> {
        let mut out = Vec::from(b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0");
        out.extend(tag.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(48000u32.to_le_bytes());
        out.extend([0; 6]);
        out.extend(bits.to_le_bytes());
        out.extend(extra);
        out.extend(b"data");
        out.extend(data_bytes.to_le_bytes());
        out
    }

    #[test]
    fn reads_own_header() {
        let mut file = Vec::new();
        write_header(&mut file, 44100, 24, 1000).unwrap();
        let mut r = &file[..];
        let f = read_header(&mut r).unwrap();
        assert_eq!((f.sample_rate, f.bit_depth, f.total_samples), (44100, 24, 1000));
        assert!(r.is_empty());
    }

    #[test]
    fn skips_other_chunks() {
        // An odd-sized chunk is followed by a pad byte.
        let file = header(1, 1, 16, b"bext\x03\0\0\0abc\0", 200);
        let f = read_header(&mut &file[..]).unwrap();
        assert_eq!((f.sample_rate, f.bit_depth, f.total_samples), (48000, 16, 100));
    }

    #[test]
    fn rejects_unsupported_files() {
        let error = |file: &[u8]| read_header(&mut &file[..]).err().unwrap();
        assert_eq!(error(b"RIFF\0\0\0\0AVI "), "Not a WAV file");
        assert_eq!(error(b""), "Not a WAV file");
        assert!(error(&header(3, 1, 16, b"", 0)).contains("PCM"));
        assert!(error(&header(1, 2, 16, b"", 0)).contains("mono"));
        assert!(error(&header(1, 1, 32, b"", 0)).contains("32-bit"));
        assert!(error(&header(1, 1, 16, b"", 3)).contains("inside a sample"));
        assert!(error(&header(1, 1, 16, b"", 0)[..36]).contains("no data chunk"));
        assert!(error(b"RIFF\0\0\0\0WAVEdata\0\0\0\0").contains("no fmt chunk"));
    }
}
