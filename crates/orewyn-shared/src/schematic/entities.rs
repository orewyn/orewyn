//! The `Entities` list of a schematic.

use crate::world::Vec3;
use alloc::string::String;
use alloc::vec::Vec;

use super::Error;
use super::write::compound;
use crate::nbt::{self, Tag};

/// An entity, such as a mob or an item frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    /// Where it is, from the schematic's origin.
    pub pos: Vec3,
    /// Its type, such as `minecraft:item_frame`.
    pub id: String,
    /// Its data without `id` and `Pos`, as network NBT: a compound tag with no name. The
    /// block that a hanging entity occupies is in `block_pos`, from the schematic's origin.
    pub data: Vec<u8>,
}

/// One entry of a version 3 file.
pub(super) fn write(e: &Entity) -> Result<Tag, Error> {
    Ok(compound([
        (
            "Pos",
            Tag::List(<[f64; 3]>::from(e.pos).map(Tag::Double).into()),
        ),
        ("Id", Tag::String(e.id.clone())),
        ("Data", nbt::read_unnamed(&e.data)?),
    ]))
}

/// The entities of a file. Version 2 puts the data of an entity beside its `Pos` and `Id`,
/// and version 3 in `Data`.
pub(super) fn read(list: &Tag) -> Result<Vec<Entity>, Error> {
    let Tag::List(items) = list else {
        return Err(Error::Missing("Entities"));
    };
    items.iter().map(one).collect()
}

fn one(item: &Tag) -> Result<Entity, Error> {
    let Some(Tag::List(pos)) = item.get("Pos") else {
        return Err(Error::Missing("Pos"));
    };
    let [Tag::Double(x), Tag::Double(y), Tag::Double(z)] = pos.as_slice() else {
        return Err(Error::Missing("Pos"));
    };
    let Some(Tag::String(id)) = item.get("Id") else {
        return Err(Error::Missing("Id"));
    };
    let data = match (item.get("Data"), item) {
        (Some(data @ Tag::Compound(_)), _) => data.clone(),
        (_, Tag::Compound(entries)) => {
            let kept = |(name, _): &&(String, Tag)| !["Pos", "Id"].contains(&name.as_str());
            Tag::Compound(entries.iter().filter(kept).cloned().collect())
        }
        _ => return Err(Error::Missing("Data")),
    };
    let mut bytes = alloc::vec![10];
    nbt::write_payload(&data, &mut bytes);
    Ok(Entity {
        pos: Vec3::new(*x, *y, *z),
        id: id.clone(),
        data: bytes,
    })
}
