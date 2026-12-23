use proptest::prelude::*;

use super::*;

/// A batch of one dust style and `dots` dots at the origin.
fn batch(scale: f32, dots: usize) -> Vec<u8> {
    let mut out = [0_u8; 24].to_vec();
    out.extend([1, 4]);
    out.extend(b"dust");
    out.extend([0, 1]);
    out.extend(0xff_u32.to_le_bytes());
    out.extend(scale.to_le_bytes());
    out.extend(std::iter::repeat_n(0, dots * 25));
    out
}

#[test]
fn reads_a_batch_and_checks_its_limits() {
    let read = ParticleBatch::from_wire(&batch(1.0, MAX_DOTS)).map(|b| b.dots.len());
    assert_eq!(read, Ok(MAX_DOTS));
    assert!(ParticleBatch::from_wire(&batch(1.0, MAX_DOTS + 1)).is_err());
    assert!(ParticleBatch::from_wire(&batch(9.0, 1)).is_err());
    assert!(ParticleBatch::from_wire(&batch(f32::NAN, 1)).is_err());
    let short = batch(1.0, 1);
    assert!(ParticleBatch::from_wire(&short[..short.len() - 1]).is_err());
}

proptest! {
    #[test]
    fn any_bytes_give_a_batch_or_an_error(
        bytes in proptest::collection::vec(any::<u8>(), 0..512),
    ) {
        let _ = ParticleBatch::from_wire(&bytes);
    }
}
