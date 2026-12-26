use bytes::BytesMut;
use proptest::prelude::*;

use super::{MAX_FRAME, decode_within, encode};

/// Takes frames off `bytes` until it is empty, short or refused.
fn drain(bytes: &[u8], threshold: Option<usize>, max: usize) {
    let mut buf = BytesMut::from(bytes);
    while let Ok(Some(_)) = decode_within(&mut buf, threshold, max) {}
}

proptest! {
    #[test]
    fn any_bytes_are_frames_or_an_error(
        bytes in proptest::collection::vec(any::<u8>(), 0..512),
        threshold in proptest::option::of(0_usize..512),
        max in 0..=MAX_FRAME,
    ) {
        drain(&bytes, threshold, max);
    }

    #[test]
    fn a_damaged_compressed_frame_is_a_frame_or_an_error(
        payload in proptest::collection::vec(any::<u8>(), 0..512),
        at in any::<prop::sample::Index>(),
        byte in any::<u8>(),
    ) {
        let mut frame = encode(&payload, Some(64));
        let at = at.index(frame.len());
        if let Some(damaged) = frame.get_mut(at) {
            *damaged = byte;
        }
        drain(&frame, Some(64), MAX_FRAME);
    }
}
