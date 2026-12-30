//! The finished chunks that every storage keeps, and how two of them are compared.

use orewyn_model::wire::{Decode as _, Nbt, NbtCompound, encode_to_vec};
use orewyn_shared::world::{
    BlockEntity, BlockPos, Chunk, ChunkPos, Dimension, HeightmapKind, SectionLight, Status,
};

use crate::Subject;

/// Negative positions, two regions and the far corners of the world border.
pub(crate) const POSITIONS: [ChunkPos; 5] = [
    ChunkPos { x: 0, z: 0 },
    ChunkPos { x: -1, z: 3 },
    ChunkPos { x: 40, z: -33 },
    ChunkPos {
        x: 1_874_999,
        z: -1_875_000,
    },
    ChunkPos {
        x: -1_875_000,
        z: 1_874_999,
    },
];

/// A finished, lit chunk with blocks at the bottom and the top of the world.
pub(crate) fn chunk(subject: &Subject<'_>, pos: ChunkPos) -> Chunk {
    let mut c = Chunk::empty(
        pos,
        Dimension::OVERWORLD,
        subject.formats,
        0,
        subject.biomes[0],
    );
    c.status = Status::Full;
    let (x, z) = (pos.x * 16, pos.z * 16);
    let [first, second] = subject.blocks;
    c.set_block(x, -64, z, first);
    c.set_block(x + 15, 319, z + 15, second);
    c.set_biome(x, 0, z, subject.biomes[1]);
    c.heightmaps
        .set_map(HeightmapKind::WorldSurface, [384; 256]);
    c.heightmaps
        .set_map(HeightmapKind::MotionBlocking, [1; 256]);
    let light = c.light.make_mut();
    light.sky.fill(SectionLight::Uniform(15));
    light.block.fill(SectionLight::Uniform(0));
    if let Some(layer) = light.block.get_mut(3) {
        layer.set(1, 2, 3, 9);
    }
    let at = BlockPos {
        x: x + 1,
        y: -5,
        z: z + 2,
    };
    let nbt = encode_to_vec(&NbtCompound::new().with("id", Nbt::String("minecraft:chest".into())));
    c.block_entities
        .make_mut()
        .insert(at, BlockEntity { pos: at, nbt });
    c
}

/// Fails unless `got` holds the blocks, biomes, light, heightmaps and block entities of
/// `want`. Its palettes and the form of a light layer may differ.
pub(crate) fn assert_same(want: &Chunk, got: &Chunk) {
    let at = want.pos;
    assert_eq!(got.pos, at, "a chunk comes back at its position");
    assert_eq!(got.status, want.status, "the status of {at:?}");
    assert_eq!(
        got.sections.len(),
        want.sections.len(),
        "the height of {at:?}"
    );
    for (i, (w, g)) in want.sections.iter().zip(&got.sections).enumerate() {
        for cell in 0..4096 {
            assert_eq!(
                g.blocks.get(cell),
                w.blocks.get(cell),
                "a block of {at:?}, section {i}"
            );
            assert_eq!(
                g.biomes.get(cell),
                w.biomes.get(cell),
                "a biome of {at:?}, section {i}"
            );
        }
    }
    // Not the layers below and above the build height: they are `Part::EdgeLight`.
    let inner = want.sections.len();
    for (name, w, g) in [
        ("sky", &want.light.sky, &got.light.sky),
        ("block", &want.light.block, &got.light.block),
    ] {
        for i in 1..=inner {
            assert_eq!(
                levels(g.get(i)),
                levels(w.get(i)),
                "{name} light of {at:?}, layer {i}"
            );
        }
    }
    for kind in HeightmapKind::ALL {
        let height = want.dimension.height;
        let (w, g) = (&want.heightmaps, &got.heightmaps);
        if let Some(words) = w.pack(kind, height) {
            assert_eq!(
                g.pack(kind, height),
                Some(words),
                "heightmap {kind:?} of {at:?}"
            );
        }
    }
    assert_eq!(
        block_entities(got),
        block_entities(want),
        "block entities of {at:?}"
    );
}

/// The level of each block of a layer, or `None` for one that is not lit.
fn levels(layer: Option<&SectionLight>) -> Option<Vec<u8>> {
    match layer? {
        SectionLight::Unlit => None,
        SectionLight::Uniform(level) => Some(vec![level * 0x11; 2048]),
        SectionLight::Data(data) => Some(data.to_vec()),
    }
}

/// Block entities by their keys, whose order a format need not keep.
fn block_entities(chunk: &Chunk) -> Vec<(BlockPos, Vec<(String, Nbt)>)> {
    let sorted = |nbt: &[u8]| {
        let data = NbtCompound::decode(&mut &*nbt).unwrap();
        let mut entries: Vec<(String, Nbt)> = data.into_entries().collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries
    };
    let all = chunk.block_entities.iter();
    all.map(|(at, e)| (*at, sorted(&e.nbt))).collect()
}
