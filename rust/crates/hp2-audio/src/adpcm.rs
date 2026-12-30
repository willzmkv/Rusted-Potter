/// Xbox IMA ADPCM decoder matching `src/apu/apu_vp.c` and `tests/adpcm_decode`.
/// Each 36-byte block per channel emits 65 frames (initial header sample + 64 nibble samples).
/// Note: DirectSound playback (`hle_dsound.c`) advances 64 frames per block.
const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

const INDEX_TABLE: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

#[inline]
fn decode_nibble(nibble: u8, predictor: &mut i32, step_index: &mut i32) -> i16 {
    let step = STEP_TABLE[(*step_index).clamp(0, 88) as usize];
    let mut diff = step >> 3;
    if (nibble & 1) != 0 {
        diff += step >> 2;
    }
    if (nibble & 2) != 0 {
        diff += step >> 1;
    }
    if (nibble & 4) != 0 {
        diff += step;
    }
    if (nibble & 8) != 0 {
        *predictor -= diff;
    } else {
        *predictor += diff;
    }
    *predictor = (*predictor).clamp(-32768, 32767);
    *step_index = (*step_index + INDEX_TABLE[(nibble & 0x0f) as usize]).clamp(0, 88);
    *predictor as i16
}

/// Decodes one Xbox ADPCM block (36 bytes per channel) into 65 interleaved frames.
/// Reserved header byte `src[3]` is ignored; out-of-range `step_index` is clamped to `0..=88`.
/// Returns 0 if the input block is truncated.
pub fn decode_block(src: &[u8], channels: usize, out: &mut [i16]) -> usize {
    if channels == 0 || channels > 2 || src.len() < 36 * channels || out.len() < 65 * channels {
        return 0;
    }
    let mut predictor = [0i32; 2];
    let mut step_index = [0i32; 2];
    for ch in 0..channels {
        let base = ch * 4;
        predictor[ch] = i16::from_le_bytes([src[base], src[base + 1]]) as i32;
        step_index[ch] = (src[base + 2] as i32).clamp(0, 88);
        out[ch] = predictor[ch] as i16;
    }

    let data = &src[channels * 4..];
    for group in 0..8 {
        for byte_off in 0..4 {
            for ch in 0..channels {
                let b = data[group * 4 * channels + ch * 4 + byte_off];
                let s0 = decode_nibble(b & 0x0f, &mut predictor[ch], &mut step_index[ch]);
                let s1 = decode_nibble(b >> 4, &mut predictor[ch], &mut step_index[ch]);
                let frame0 = 1 + group * 8 + byte_off * 2;
                out[frame0 * channels + ch] = s0;
                out[(frame0 + 1) * channels + ch] = s1;
            }
        }
    }
    65
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_xbox_adpcm_parity_checks() {
        let mut blk = [0u8; 36];
        for (i, b) in blk.iter_mut().enumerate() {
            *b = (i * 37 + 11) as u8;
        }
        blk[0] = 0x34;
        blk[1] = 0x12;
        blk[2] = 20;
        blk[3] = 0;

        let mut a = [0i16; 65];
        let mut b = [0i16; 65];
        assert_eq!(decode_block(&blk, 1, &mut a), 65);
        assert_eq!(a[0], 0x1234);

        // Non-zero reserved byte decodes identically.
        let mut alt = blk;
        alt[3] = 0x08;
        assert_eq!(decode_block(&alt, 1, &mut b), 65);
        assert_eq!(a, b);

        // All-0x08 pad block decodes with header sample 0x0808.
        let pad = [0x08u8; 36];
        assert_eq!(decode_block(&pad, 1, &mut b), 65);
        assert_eq!(b[0], 0x0808);

        // Out-of-range step index (>127 and 100) clamps to 88.
        alt = blk;
        alt[2] = 200;
        assert_eq!(decode_block(&alt, 1, &mut b), 65);
        alt[2] = 100;
        assert_eq!(decode_block(&alt, 1, &mut a), 65);
        assert_eq!(a, b);

        // Short block is refused.
        assert_eq!(decode_block(&blk[..3], 1, &mut b), 0);
    }
}
