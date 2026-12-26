//! Any bytes as a Polar file.

use proptest::prelude::*;

use super::tests::{overworld, polar_at};
use crate::storage::whole::WorldFile as _;

proptest! {
    #[test]
    fn any_file_is_a_polar_world_or_an_error(
        bytes in proptest::collection::vec(any::<u8>(), 0..256),
    ) {
        let polar = polar_at(5000);
        let _ = polar.decode(&bytes, &overworld());
        // The body of an uncompressed version 8 file, past the header.
        let mut file = b"Polr\x00\x08\x95\x28\x00".to_vec();
        crate::protocol::write_len(&mut file, bytes.len());
        file.extend_from_slice(&bytes);
        let _ = polar.decode(&file, &overworld());
    }
}
