//! The bytes of a frame: the format of the Java protocol, readable by another
//! zlib, and strict about what a peer claims.

#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use std::io::{Read as _, Write as _};

use bytes::BytesMut;
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use orewyn::net::{NetError, frame};

fn decode(bytes: &[u8], threshold: Option<usize>) -> Result<Option<Vec<u8>>, NetError> {
    frame::decode(&mut BytesMut::from(bytes), threshold)
}

#[test]
fn plain_and_short_frames_are_length_then_payload() {
    assert_eq!(frame::encode(&[7, 8, 9], None), [3, 7, 8, 9]);
    assert_eq!(frame::encode(&[7, 8, 9], Some(64)), [4, 0, 7, 8, 9]);
    // A length prefix of two bytes and of three.
    let long = vec![1; 300];
    assert_eq!(frame::encode(&long, None).get(..2), Some(&[0xac, 0x02][..]));
    let longer = vec![1; 20_000];
    let framed = frame::encode(&longer, None);
    assert_eq!(framed.get(..3), Some(&[0xa0, 0x9c, 0x01][..]));
    assert_eq!(framed.len(), 20_003);
}

#[test]
fn frames_append_to_a_buffer_that_holds_frames() {
    let mut out = vec![0xee];
    for len in [0, 1, 63, 64, 127, 128, 5_000, 70_000] {
        let payload: Vec<u8> = (0..len).map(|i| u8::try_from(i % 251).unwrap()).collect();
        for threshold in [None, Some(64)] {
            let before = out.len();
            frame::encode_into(&mut out, &payload, threshold);
            assert_eq!(
                out.get(before..),
                Some(&*frame::encode(&payload, threshold))
            );
            assert_eq!(
                decode(&out[before..], threshold).unwrap(),
                Some(payload.clone())
            );
        }
    }
    assert_eq!(out.first(), Some(&0xee));
}

#[test]
fn another_zlib_reads_a_compressed_frame_and_writes_one() {
    let payload: Vec<u8> = (0..9_000u32)
        .map(|i| u8::try_from(i / 40 % 7).unwrap())
        .collect();
    let framed = frame::encode(&payload, Some(256));
    assert!(framed.len() < payload.len() / 4, "{} bytes", framed.len());
    // Frame length (2 bytes), data length 9000 (2 bytes), then the stream.
    assert_eq!(framed.get(2..4), Some(&[0xa8, 0x46][..]));
    let mut plain = Vec::new();
    ZlibDecoder::new(&framed[4..])
        .read_to_end(&mut plain)
        .unwrap();
    assert_eq!(plain, payload);

    let mut z = ZlibEncoder::new(vec![0xa8, 0x46], Compression::default());
    z.write_all(&payload).unwrap();
    let inner = z.finish().unwrap();
    let mut theirs = Vec::new();
    theirs.extend([
        u8::try_from(inner.len() & 0x7f).unwrap() | 0x80,
        u8::try_from(inner.len() >> 7).unwrap(),
    ]);
    theirs.extend(&inner);
    assert_eq!(decode(&theirs, Some(256)).unwrap(), Some(payload));
}

/// A frame whose data length is `claimed` around the stream of `payload`.
fn lying(payload: &[u8], claimed: u8) -> Vec<u8> {
    let mut bytes = frame::encode(payload, Some(64));
    bytes[1] = claimed;
    bytes
}

#[test]
fn a_data_length_that_lies_is_refused() {
    let payload = [5; 100];
    for claimed in [99, 101, 64, 127] {
        let err = decode(&lying(&payload, claimed), Some(64)).unwrap_err();
        assert!(
            matches!(err, NetError::BadCompression(_)),
            "{claimed}: {err}"
        );
    }
    // Below the threshold, and a length that the few bytes cannot reach.
    assert!(matches!(
        decode(&lying(&payload, 10), Some(64)),
        Err(NetError::BadCompression(_))
    ));
    let huge = [8, 0x80, 0x80, 0x80, 0x03, 0x78, 0x9c, 0x03, 0x00];
    assert!(matches!(
        decode(&huge, Some(64)),
        Err(NetError::BadCompression(_))
    ));
    let garbage = [6, 100, 1, 2, 3, 4, 5];
    assert!(matches!(
        decode(&garbage, Some(64)),
        Err(NetError::BadCompression(_))
    ));
}

#[test]
fn a_length_alone_does_not_reserve_the_frame() {
    // Three bytes that announce the longest frame, and nothing after them.
    let mut buf = BytesMut::from(&[0xff, 0xff, 0x7f][..]);
    assert!(matches!(frame::decode(&mut buf, None), Ok(None)));
    assert!(buf.capacity() < 64 * 1024, "{} bytes", buf.capacity());
}

#[test]
fn a_frame_over_the_limit_of_the_state_is_refused_by_its_length() {
    let mut buf = BytesMut::from(&[0x81, 0x08][..]);
    let err = frame::decode_within(&mut buf, None, 1024).unwrap_err();
    assert!(
        matches!(
            err,
            NetError::FrameTooLong {
                len: 1025,
                max: 1024
            }
        ),
        "{err}"
    );
    let mut buf = BytesMut::from(&[0x80, 0x08][..]);
    assert!(matches!(
        frame::decode_within(&mut buf, None, 1024),
        Ok(None)
    ));
}
