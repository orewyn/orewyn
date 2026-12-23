//! Deterministic noise for jitter and random shapes: `SplitMix64`.

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A number from 0 (included) to 1 (excluded) that depends on the three keys.
pub(crate) fn unit(seed: u64, index: u64, lane: u64) -> f64 {
    let bits = mix(mix(mix(seed) ^ index) ^ lane) >> 11;
    #[allow(clippy::cast_precision_loss, reason = "53 bits fit exactly")]
    {
        bits as f64 / (1_u64 << 53) as f64
    }
}
