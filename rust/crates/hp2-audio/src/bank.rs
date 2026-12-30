//! The game's sound banks (`EASound/*.sdt`, EA's "BNKl"): one sample of one as mono floats.

use crate::adpcm;

/// Sample `n` of the bank and its rate. None for a file that is not such a bank, or a codec other than Xbox ADPCM.
pub fn sample(bank: &[u8], n: usize) -> Option<(Vec<f32>, u32)> {
    let word = |at: usize| Some(u32::from_le_bytes(bank.get(at..at + 4)?.try_into().ok()?) as usize);
    if bank.get(..4)? != b"BNKl" || n >= word(6)? & 0xFFFF {
        return None;
    }
    // Each entry of the table counts from its own place
    let entry = 0x14 + 4 * n;
    let mut at = entry + word(entry).filter(|o| *o != 0)?;
    if bank.get(at..at + 2)? != b"PT" {
        return None;
    }
    at += 4;
    let (mut frames, mut rate, mut data, mut codec, mut channels) = (0, 22_050, 0, 0, 1);
    loop {
        let tag = *bank.get(at)?;
        at += 1;
        match tag {
            0xFF => break,
            0xFC..=0xFE => continue,
            _ => {}
        }
        let size = *bank.get(at)? as usize;
        let value = bank.get(at + 1..at + 1 + size)?.iter().fold(0usize, |v, b| v << 8 | *b as usize);
        at += 1 + size;
        match tag {
            0x82 => channels = value,
            0x84 => rate = value,
            0x85 => frames = value,
            0x88 => data = value,
            0xA0 => codec = value,
            _ => {}
        }
    }
    if codec != 0x14 || channels != 1 || !(8_000..=48_000).contains(&rate) {
        return None;
    }
    let mut out = Vec::new();
    let mut block = [0i16; 65];
    for b in bank.get(data..)?.as_chunks::<36>().0.iter().take(frames.div_ceil(64)) {
        adpcm::decode_block(b, 1, &mut block);
        // As the console plays them: 64 of the 65
        out.extend(block[1..].iter().map(|s| *s as f32 / 32768.0));
    }
    out.truncate(frames);
    Some((out, rate as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bank_gives_its_samples_and_nothing_else_does() {
        let mut bank = b"BNKl\x05\x00\x01\x00".to_vec();
        bank.resize(0x14, 0);
        bank.extend(4u32.to_le_bytes());
        bank.extend(b"PT\x07\x00\xFD\x85\x01\x40\xA0\x01\x14\x84\x02\x56\x22\x88\x01\x40\xFF");
        bank.resize(0x40 + 36, 0);
        let (s, rate) = sample(&bank, 0).unwrap();
        assert_eq!((s.len(), rate), (64, 22_050));
        assert!(sample(&bank, 1).is_none());
        assert!(sample(&bank[..0x20], 0).is_none());
        assert!(sample(b"RIFF", 0).is_none());
    }
}
