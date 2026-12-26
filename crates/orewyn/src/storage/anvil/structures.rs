//! The `structures` key of a chunk, as vanilla writes it.

use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::structures::{
    ChunkStructures, CodedPiece, JigsawPiece, PieceJunction, SavedPiece, StructureStart,
};
use serde_json::Value;

use super::tag::compound;

/// The compound `{structures: {starts, References}}` as the opaque part of a chunk, so that
/// [`crate::storage::anvil::ChunkCodec`] writes it. Empty when there is nothing to say.
#[must_use]
pub fn structures_opaque(data: &ChunkStructures) -> Vec<u8> {
    if data.starts.is_empty() && data.references.is_empty() {
        return Vec::new();
    }
    let mut starts = NbtCompound::new();
    for start in &data.starts {
        starts.insert(start.id.as_str(), Nbt::Compound(start_nbt(start)));
    }
    let mut references = NbtCompound::new();
    for (id, chunks) in &data.references {
        let packed = chunks.iter().map(|&(x, z)| packed(x, z)).collect();
        references.insert(id.as_str(), Nbt::LongArray(packed));
    }
    let structures = NbtCompound::new()
        .with("starts", Nbt::Compound(starts))
        .with("References", Nbt::Compound(references));
    encode_to_vec(&NbtCompound::new().with("structures", Nbt::Compound(structures)))
}

/// A chunk position as one `long`.
fn packed(x: i32, z: i32) -> i64 {
    i64::from(x.cast_unsigned()) | (i64::from(z) << 32)
}

fn list(items: Vec<Nbt>) -> Nbt {
    // Every caller builds items of one type.
    Nbt::List(NbtList::new(items).unwrap_or_default())
}

fn start_nbt(start: &StructureStart) -> NbtCompound {
    let pieces = start
        .pieces
        .iter()
        .map(|p| {
            Nbt::Compound(match p {
                SavedPiece::Jigsaw(jigsaw) => piece_nbt(jigsaw),
                SavedPiece::Coded(coded) => coded_nbt(coded),
            })
        })
        .collect();
    NbtCompound::new()
        .with("ChunkX", Nbt::Int(start.chunk.0))
        .with("ChunkZ", Nbt::Int(start.chunk.1))
        .with("references", Nbt::Int(0))
        .with("Children", list(pieces))
}

fn piece_nbt(piece: &JigsawPiece) -> NbtCompound {
    let element = serde_json::from_str(&piece.element).unwrap_or(Value::Null);
    let junctions = piece.junctions.iter().map(junction_nbt).collect();
    let [x, y, z] = piece.position;
    NbtCompound::new()
        .with("id", Nbt::String("minecraft:jigsaw".to_owned()))
        .with("BB", Nbt::IntArray(piece.bounding_box.to_vec()))
        .with("O", Nbt::Int(-1))
        .with("GD", Nbt::Int(0))
        .with("PosX", Nbt::Int(x))
        .with("PosY", Nbt::Int(y))
        .with("PosZ", Nbt::Int(z))
        .with("rotation", Nbt::String(piece.rotation.to_owned()))
        .with("ground_level_delta", Nbt::Int(piece.ground_level_delta))
        .with("pool_element", json_nbt(&element))
        .with("junctions", list(junctions))
}

fn coded_nbt(piece: &CodedPiece) -> NbtCompound {
    let mut out = compound(&piece.data);
    out.insert("id", Nbt::String(piece.id.to_owned()));
    out.insert("BB", Nbt::IntArray(piece.bounding_box.to_vec()));
    out.insert("O", Nbt::Int(piece.orientation));
    out.insert("GD", Nbt::Int(piece.depth));
    out
}

fn junction_nbt(junction: &PieceJunction) -> Nbt {
    let [x, ground_y, z] = junction.source;
    let projection = if junction.rigid {
        "rigid"
    } else {
        "terrain_matching"
    };
    Nbt::Compound(
        NbtCompound::new()
            .with("source_x", Nbt::Int(x))
            .with("source_ground_y", Nbt::Int(ground_y))
            .with("source_z", Nbt::Int(z))
            .with("delta_y", Nbt::Int(junction.delta_y))
            .with("dest_proj", Nbt::String(projection.to_owned())),
    )
}

/// A pool element's JSON as NBT: it holds objects, lists, strings and whole numbers.
fn json_nbt(value: &Value) -> Nbt {
    match value {
        Value::Object(map) => {
            let mut out = NbtCompound::new();
            for (key, v) in map {
                out.insert(key.as_str(), json_nbt(v));
            }
            Nbt::Compound(out)
        }
        Value::Array(items) => list(items.iter().map(json_nbt).collect()),
        Value::String(s) => Nbt::String(s.clone()),
        Value::Bool(b) => Nbt::Byte(i8::from(*b)),
        Value::Number(n) => n
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .map_or_else(|| Nbt::Double(n.as_f64().unwrap_or_default()), Nbt::Int),
        Value::Null => Nbt::Compound(NbtCompound::new()),
    }
}
