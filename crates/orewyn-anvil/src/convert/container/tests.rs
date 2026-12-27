use orewyn_shared::world::{PaletteKind, Strategy, pack};
use proptest::prelude::*;

use super::{bits_for, build};

const BLOCKS: Strategy = Strategy::Blocks { global_bits: 15 };

proptest! {
    /// Whatever the length of the palette on disk, every entry reads back as its palette says.
    /// The largest ID, 699 times 46, fits the 15 bits of a global ID.
    #[test]
    fn every_palette_length_reads_back(len in 2u32..700, step in 1u32..47) {
        let ids: Vec<u32> = (0..len).map(|i| i * step).collect();
        let entries: Vec<u32> = (0..4096).map(|i| (i * 7) % len).collect();
        let bits = bits_for(BLOCKS, ids.len());

        let container = build(BLOCKS, ids.clone(), pack(bits, &entries)).unwrap();

        prop_assert_eq!(container.kind() == PaletteKind::Global, len > 256);
        for (i, entry) in entries.iter().enumerate() {
            prop_assert_eq!(container.get(i), ids[*entry as usize]);
        }
    }

    /// An index past the palette is refused, not read as something else.
    #[test]
    fn an_index_outside_the_palette_is_refused(len in 3u32..15) {
        let ids: Vec<u32> = (0..len).collect();
        let entries = vec![15; 4096];

        prop_assert!(build(BLOCKS, ids, pack(4, &entries)).is_err());
    }
}
