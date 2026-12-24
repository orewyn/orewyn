//! Property tests: a paletted container gives back what was written, and its palette kind
//! changes at the same entry counts as vanilla's.

use std::collections::BTreeSet;

use orewyn_shared::world::palette::{direct_from_words, from_wire};
use orewyn_shared::world::{PaletteKind, PalettedContainer, Strategy, WireView};
use proptest::prelude::*;

const BLOCKS: Strategy = Strategy::Blocks { global_bits: 15 };
const BIOMES: Strategy = Strategy::Biomes { global_bits: 6 };

fn writes(max_value: u32) -> impl proptest::strategy::Strategy<Value = Vec<(usize, u32)>> {
    prop::collection::vec((0usize..4096, 0..max_value), 0..600)
}

proptest! {
    #[test]
    fn blocks_give_back_what_was_written(ops in writes(32_000)) {
        let mut c = PalettedContainer::filled(BLOCKS, 0);
        let mut model = vec![0u32; 4096];
        for (i, v) in ops {
            prop_assert_eq!(c.set(i, v), model[i]);
            model[i] = v;
        }
        for (i, want) in model.iter().enumerate() {
            prop_assert_eq!(c.get(i), *want);
        }
    }

    #[test]
    fn biomes_give_back_what_was_written(ops in prop::collection::vec((0usize..4096, 0u32..64), 0..200)) {
        let mut c = PalettedContainer::filled(BIOMES, 0);
        let mut model = vec![0u32; 4096];
        for (i, v) in ops {
            c.set(i, v);
            model[i] = v;
        }
        for (i, want) in model.iter().enumerate() {
            prop_assert_eq!(c.get(i), *want);
        }
    }

    /// Packing keeps every value, and leaves a palette of exactly the values in use.
    #[test]
    fn a_packed_container_keeps_its_values_and_no_others(
        ops in prop::collection::vec((0usize..4096, 0u32..40), 0..300),
        fill in prop::option::of(0u32..40),
    ) {
        let mut c = PalettedContainer::filled(BLOCKS, 7);
        for (i, v) in ops {
            c.set(i, v);
        }
        // Writing one value everywhere leaves all the others in the palette.
        if let Some(v) = fill {
            (0..4096).for_each(|i| { c.set(i, v); });
        }
        let values: Vec<u32> = (0..4096).map(|i| c.get(i)).collect();
        let distinct: BTreeSet<u32> = values.iter().copied().collect();
        c.pack();
        prop_assert_eq!((0..4096).map(|i| c.get(i)).collect::<Vec<u32>>(), values);
        match c.wire() {
            WireView::Single(v) => prop_assert_eq!(distinct, BTreeSet::from([v])),
            WireView::Indirect { bits, palette, .. } => {
                prop_assert!(distinct.len() > 1);
                prop_assert_eq!(palette.len(), distinct.len());
                prop_assert_eq!(palette.iter().copied().collect::<BTreeSet<u32>>(), distinct);
                // 40 values at most: a linear palette of 4 bits, or a hash palette of 5 or 6.
                prop_assert_eq!(usize::from(bits), palette.len().next_power_of_two().ilog2().max(4) as usize);
            }
            WireView::Direct { .. } => prop_assert!(false, "40 values never need global IDs"),
        }
    }

    #[test]
    fn the_wire_parts_build_the_same_container(ops in writes(300)) {
        let mut c = PalettedContainer::filled(BLOCKS, 7);
        for (i, v) in ops {
            c.set(i, v);
        }
        let back = match c.wire() {
            WireView::Single(v) => from_wire(BLOCKS, 0, vec![v], vec![]),
            WireView::Indirect { bits, palette, words } => {
                from_wire(BLOCKS, bits, palette.to_vec(), words.to_vec())
            }
            WireView::Direct { words, .. } => direct_from_words(BLOCKS, words.to_vec()),
        };
        prop_assert_eq!(back.ok(), Some(c));
    }
}

/// The kind that vanilla uses after `n` distinct values were stored.
fn vanilla_kind(blocks: bool, n: usize) -> PaletteKind {
    match (blocks, n) {
        (_, 0 | 1) => PaletteKind::Single,
        (_, 2..=16) => PaletteKind::Linear,
        (_, 17..=256) => PaletteKind::Hash,
        _ => PaletteKind::Global,
    }
}

fn check_kinds(strategy: Strategy, blocks: bool, order: &[u32]) {
    let size = strategy.size();
    let mut c = PalettedContainer::filled(strategy, 1_000_000);
    let mut seen = BTreeSet::from([1_000_000u32]);
    for (n, v) in order.iter().enumerate() {
        c.set(n % size, *v);
        seen.insert(*v);
        assert_eq!(
            c.kind(),
            vanilla_kind(blocks, seen.len()),
            "after {} values",
            seen.len()
        );
    }
}

#[test]
fn block_palette_kind_changes_at_the_vanilla_counts() {
    let order: Vec<u32> = (0..300).collect();
    let mut c = PalettedContainer::filled(BLOCKS, 999);
    let mut seen = BTreeSet::from([999u32]);
    for (n, v) in order.iter().enumerate() {
        c.set(n % 4096, *v);
        seen.insert(*v);
        assert_eq!(
            c.kind(),
            vanilla_kind(true, seen.len()),
            "after {} values",
            seen.len()
        );
    }
}

#[test]
fn biome_palette_kind_changes_at_the_vanilla_counts() {
    let order: Vec<u32> = (0..40).collect();
    check_kinds(BIOMES, false, &order);
}

#[test]
fn a_repeated_value_does_not_change_the_kind() {
    let mut c = PalettedContainer::filled(BLOCKS, 5);
    c.set(3, 5);
    assert_eq!(c.kind(), PaletteKind::Single);
    c.set(3, 6);
    assert_eq!(c.kind(), PaletteKind::Linear);
    c.set(3, 5);
    assert_eq!(
        c.kind(),
        PaletteKind::Linear,
        "vanilla never shrinks a palette"
    );
}

#[test]
fn a_block_palette_has_at_least_four_bits() {
    let mut c = PalettedContainer::filled(BLOCKS, 0);
    c.set(1, 1);
    match c.wire() {
        WireView::Indirect {
            bits,
            palette,
            words,
        } => {
            assert_eq!((bits, palette), (4, &[0, 1][..]));
            assert_eq!(words.len(), 4096 / 16);
        }
        other => panic!("{other:?}"),
    }
}

proptest! {
    /// Counting a word at a time agrees with reading each entry, whatever palette the
    /// container has and whichever values are wanted.
    #[test]
    fn counting_agrees_with_reading_each_entry(
        writes in proptest::collection::vec((0usize..4096, 0u32..600), 0..900),
        modulus in 1u32..7,
    ) {
        let mut c = PalettedContainer::filled(Strategy::Blocks { global_bits: 15 }, 0);
        for (i, v) in writes {
            c.set(i, v);
        }
        let wanted = |v: u32| v.is_multiple_of(modulus);
        let read = (0..c.len()).filter(|i| wanted(c.get(*i))).count();
        prop_assert_eq!(c.count(wanted), read);
    }

    /// `set_all` is `set` for every entry in order: the same palette, kind and storage.
    #[test]
    fn writing_all_entries_at_once_is_writing_each(
        first in 0u32..40,
        distinct in 1u32..700,
        runs in prop::collection::vec((0u32..700, 1usize..40), 1..500),
        biomes in any::<bool>(),
    ) {
        let strategy = if biomes { BIOMES } else { BLOCKS };
        let mut values = Vec::with_capacity(4096);
        for (value, length) in runs.iter().cycle() {
            let value = if biomes { value % distinct % 64 } else { value % distinct };
            values.extend(std::iter::repeat_n(value, *length));
            if values.len() >= 4096 {
                break;
            }
        }
        values.truncate(4096);
        let mut each = PalettedContainer::filled(strategy, first);
        for (i, v) in values.iter().enumerate() {
            each.set(i, *v);
        }
        let mut all = PalettedContainer::filled(strategy, first);
        all.set_all(&values);
        prop_assert_eq!(&all, &each);
        // A container that already has a palette takes the same path as `set`.
        let mut again = each.clone();
        again.set_all(&values);
        prop_assert_eq!(&again, &each);
    }
}
