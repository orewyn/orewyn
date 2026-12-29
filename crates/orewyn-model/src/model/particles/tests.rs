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

fn read_batch(bytes: &[u8]) -> Result<ParticleBatch, String> {
    ParticleBatch::from_wire(bytes, &|_| Err("no items".to_owned()))
}

#[test]
fn reads_the_vibrations_and_refuses_an_item_that_does_not_read() {
    let style = |data: &[u8]| {
        let mut out = [0_u8; 24].to_vec();
        out.extend([1, 1, b'x', 0]);
        out.extend(data);
        read_batch(&out).map(|b| b.styles.into_iter().map(|s| s.data).collect::<Vec<_>>())
    };
    let mut block = vec![10];
    for n in [1_i32, -2, 3, 5] {
        block.extend(n.to_le_bytes());
    }
    let to = VibrationTarget::Block([1, -2, 3]);
    assert_eq!(
        style(&block),
        Ok(vec![ParticleData::Vibration { to, ticks: 5 }])
    );
    let mut entity = vec![11];
    entity.extend(7_u128.to_be_bytes());
    entity.extend(0.5_f32.to_le_bytes());
    entity.extend(5_u32.to_le_bytes());
    let to = VibrationTarget::Uuid {
        uuid: 7,
        y_offset: 0.5,
    };
    assert_eq!(
        style(&entity),
        Ok(vec![ParticleData::Vibration { to, ticks: 5 }])
    );
    assert_eq!(style(&[9, 1, 0, 0]), Err("no items".to_owned()));
}

#[test]
fn reads_a_batch_and_checks_its_limits() {
    let read = read_batch(&batch(1.0, MAX_DOTS)).map(|b| b.dots.len());
    assert_eq!(read, Ok(MAX_DOTS));
    assert!(read_batch(&batch(1.0, MAX_DOTS + 1)).is_err());
    assert!(read_batch(&batch(9.0, 1)).is_err());
    assert!(read_batch(&batch(f32::NAN, 1)).is_err());
    let short = batch(1.0, 1);
    assert!(read_batch(&short[..short.len() - 1]).is_err());
}

proptest! {
    #[test]
    fn any_bytes_give_a_batch_or_an_error(
        bytes in proptest::collection::vec(any::<u8>(), 0..512),
    ) {
        let _ = read_batch(&bytes);
    }
}
