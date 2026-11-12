use crate::timecode::{Rate, Timecode};

pub const FRAME_BITS: usize = 80;

const SYNC: [u8; 16] = [0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1];

fn put_bcd(bits: &mut [u8; FRAME_BITS], value: u8, units_at: usize, tens_at: usize, tens_width: usize) {
    let (units, tens) = (value % 10, value / 10);
    for i in 0..4 {
        bits[units_at + i] = (units >> i) & 1;
    }
    for i in 0..tens_width {
        bits[tens_at + i] = (tens >> i) & 1;
    }
}

fn get_bcd(bits: &[u8; FRAME_BITS], units_at: usize, tens_at: usize, tens_width: usize) -> Result<u8, &'static str> {
    let field = |at: usize, width: usize| (0..width).fold(0u8, |v, i| v | bits[at + i] << i);
    let units = field(units_at, 4);
    if units > 9 {
        return Err("invalid BCD digit");
    }
    Ok(units + 10 * field(tens_at, tens_width))
}

/// Timecode and drop-frame flag of one frame. Range checks are left to `Counting::validate`.
pub fn parse_frame(bits: &[u8; FRAME_BITS]) -> Result<(Timecode, bool), &'static str> {
    if bits[64..] != SYNC {
        return Err("no sync word");
    }
    let tc = Timecode {
        hh: get_bcd(bits, 48, 56, 2)?,
        mm: get_bcd(bits, 32, 40, 3)?,
        ss: get_bcd(bits, 16, 24, 3)?,
        ff: get_bcd(bits, 0, 8, 2)?,
    };
    Ok((tc, bits[10] == 1))
}

/// One 80-bit LTC frame, user bits zero, polarity-correction bit set for an even count of ones.
pub fn frame_bits(tc: Timecode, drop_frame: bool, rate: Rate) -> [u8; FRAME_BITS] {
    let mut bits = [0u8; FRAME_BITS];
    put_bcd(&mut bits, tc.ff, 0, 8, 2);
    bits[10] = u8::from(drop_frame);
    put_bcd(&mut bits, tc.ss, 16, 24, 3);
    put_bcd(&mut bits, tc.mm, 32, 40, 3);
    put_bcd(&mut bits, tc.hh, 48, 56, 2);
    bits[64..].copy_from_slice(&SYNC);

    let polarity_bit = if rate == Rate::F25 { 59 } else { 27 };
    let ones: u32 = bits.iter().map(|&b| u32::from(b)).sum();
    bits[polarity_bit] = (ones % 2) as u8;
    bits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timecode::Counting;

    fn tc(hh: u8, mm: u8, ss: u8, ff: u8) -> Timecode {
        Timecode { hh, mm, ss, ff }
    }

    fn set_bits(bits: &[u8; FRAME_BITS]) -> Vec<usize> {
        (0..FRAME_BITS).filter(|&i| bits[i] == 1).collect()
    }

    const SYNC_ONES: [usize; 13] = [66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 79];

    #[test]
    fn one_hour() {
        let bits = frame_bits(tc(1, 0, 0, 0), false, Rate::F30);
        let mut expected = vec![48];
        expected.extend(SYNC_ONES);
        assert_eq!(set_bits(&bits), expected);
    }

    #[test]
    fn polarity_bit_position() {
        let bits = frame_bits(tc(1, 0, 0, 1), false, Rate::F30);
        let mut expected = vec![0, 27, 48];
        expected.extend(SYNC_ONES);
        assert_eq!(set_bits(&bits), expected);

        let bits = frame_bits(tc(1, 0, 0, 1), false, Rate::F25);
        let mut expected = vec![0, 48, 59];
        expected.extend(SYNC_ONES);
        assert_eq!(set_bits(&bits), expected);
    }

    #[test]
    fn fields() {
        // 23:59:58;29 DF
        let bits = frame_bits(tc(23, 59, 58, 29), true, Rate::F29_97);
        let field = |at: usize, width: usize| (0..width).fold(0u8, |v, i| v | bits[at + i] << i);
        assert_eq!((field(0, 4), field(8, 2)), (9, 2));
        assert_eq!(bits[10], 1);
        assert_eq!((field(16, 4), field(24, 3)), (8, 5));
        assert_eq!((field(32, 4), field(40, 3)), (9, 5));
        assert_eq!((field(48, 4), field(56, 2)), (3, 2));
        for i in [4, 5, 6, 7, 11, 12, 13, 14, 15, 20, 21, 22, 23, 28, 29, 30, 31, 36, 37, 38, 39, 43, 44, 45, 46, 47, 52, 53, 54, 55, 58, 59, 60, 61, 62, 63] {
            assert_eq!(bits[i], 0, "bit {i}");
        }
    }

    #[test]
    fn parse_inverts_frame_bits() {
        for (rate, drop) in [(Rate::F24, false), (Rate::F25, false), (Rate::F29_97, true), (Rate::F30, false)] {
            let c = Counting::new(rate, drop).unwrap();
            let start = c.frame_number(tc(23, 59, 30, 0));
            for i in 0..60 * rate.nominal() {
                let timecode = c.timecode(c.advance(start, i));
                assert_eq!(parse_frame(&frame_bits(timecode, drop, rate)), Ok((timecode, drop)));
            }
        }

        let mut bits = frame_bits(tc(1, 0, 0, 0), false, Rate::F30);
        bits[79] = 0;
        assert_eq!(parse_frame(&bits), Err("no sync word"));

        let mut bits = frame_bits(tc(1, 0, 0, 8), false, Rate::F30);
        bits[1] = 1;
        assert_eq!(parse_frame(&bits), Err("invalid BCD digit"));
    }

    #[test]
    fn even_parity_for_a_minute() {
        for (rate, drop) in [(Rate::F23_976, false), (Rate::F25, false), (Rate::F29_97, true), (Rate::F30, false)] {
            let c = Counting::new(rate, drop).unwrap();
            let start = c.frame_number(tc(1, 0, 59, 0));
            for i in 0..60 * rate.nominal() {
                let bits = frame_bits(c.timecode(c.advance(start, i)), drop, rate);
                assert_eq!(bits.iter().map(|&b| u32::from(b)).sum::<u32>() % 2, 0);
            }
        }
    }
}
