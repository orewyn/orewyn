use super::*;
use crate::region::Compression;

const DEFLATED: [(Compression, Wrapper); 2] = [
    (Compression::Zlib, Wrapper::Zlib),
    (Compression::Gzip, Wrapper::Gzip),
];

fn bytes(length: usize) -> Vec<u8> {
    (0..=250).cycle().take(length).collect()
}

#[test]
fn the_buffer_grows_for_a_chunk_and_serves_the_next_one() {
    for (compression, _) in DEFLATED {
        for length in [FIRST * 5, 10, 0, KEPT + 1, FIRST + 1] {
            let data = bytes(length);
            let packed = compression.compress(&data);
            assert_eq!(compression.decompress(&packed, "t").unwrap(), data);
        }
    }
}

#[test]
fn a_chunk_over_the_limit_is_refused() {
    for (compression, wrapper) in DEFLATED {
        let packed = compression.compress(&bytes(1000));
        assert_eq!(inflate(wrapper, &packed, 1000).unwrap(), bytes(1000));
        let error = inflate(wrapper, &packed, 999).unwrap_err();
        assert!(error.contains("size limit"), "{error}");
    }
}

#[test]
fn a_chunk_cut_short_or_with_a_wrong_checksum_is_an_error_that_names_it() {
    for (compression, _) in DEFLATED {
        let packed = compression.compress(&bytes(100_000));
        let cut = &packed[..packed.len() / 2];
        let mut wrong = packed.clone();
        // The last bytes hold the checksum of zlib, and those before the length of gzip.
        let from_end = if compression == Compression::Gzip {
            5
        } else {
            1
        };
        let at = wrong.len() - from_end;
        wrong[at] ^= 1;
        for bad in [cut, &wrong] {
            let error = compression.decompress(bad, "chunk (1, 2)").unwrap_err();
            assert!(error.to_string().starts_with("chunk (1, 2): "), "{error}");
        }
    }
}

/// The end of a gzip stream states the size of what it holds.
#[test]
fn a_size_that_a_small_file_states_is_not_believed() {
    let mut packed = Compression::Gzip.compress(&bytes(100));
    let at = packed.len() - 4;
    packed[at..].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Compression::Gzip.decompress(&packed, "t").is_err());
}
