//! The `poi/` file form of one chunk:
//! `{DataVersion, Sections: {"<y>": {Valid, Records: [{pos, type, free_tickets}]}}}`.

use std::collections::{BTreeMap, BTreeSet};

use crate::protocol::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::BlockPos;
use orewyn_shared::world::poi::{Point, poi_type};

use crate::storage::anvil::compression::Compression;
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::Regions;

/// One point of interest.
#[derive(Debug, Clone, PartialEq)]
pub struct PoiRecord {
    /// The block.
    pub pos: BlockPos,
    /// The type ID, such as `minecraft:home`.
    pub kind: String,
    /// The claims that are still free.
    pub free_tickets: i32,
}

/// The points of one 16 block high section.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PoiSection {
    /// Whether vanilla trusts the records; if not, it scans the blocks again.
    pub valid: bool,
    /// The records, keyed by their position in the section.
    pub(super) records: BTreeMap<u16, PoiRecord>,
}

impl PoiSection {
    /// The records, ordered by x, then z, then y.
    pub fn records(&self) -> impl Iterator<Item = &PoiRecord> {
        self.records.values()
    }

    /// Adds `record`, replacing one at the same position.
    pub fn insert(&mut self, record: PoiRecord) {
        self.records.insert(relative(record.pos), record);
    }
}

/// The position inside a section, as vanilla packs it.
pub(super) fn relative(pos: BlockPos) -> u16 {
    let part = |v: i32| u16::try_from(v.rem_euclid(16)).unwrap_or(0);
    part(pos.x) << 8 | part(pos.z) << 4 | part(pos.y)
}

/// The point of interest sections of one chunk.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PoiChunk {
    /// The `DataVersion` of the game that wrote it.
    pub data_version: Option<i32>,
    /// The sections by section y.
    pub sections: BTreeMap<i32, PoiSection>,
}

impl PoiChunk {
    /// Reads the chunk at `(x, z)`, or `None` if none is stored.
    ///
    /// # Errors
    ///
    /// Fails if the chunk is corrupt or has another `DataVersion` than `data_version`.
    pub fn load(
        regions: &mut Regions,
        x: i32,
        z: i32,
        data_version: i32,
    ) -> Result<Option<Self>, AnvilError> {
        let Some(nbt) = regions.read_nbt(x, z)? else {
            return Ok(None);
        };
        let chunk = Self::decode(&nbt, &format!("poi chunk ({x}, {z})"))?;
        match chunk.data_version {
            Some(found) if found != data_version => Err(AnvilError::DataVersion {
                x,
                z,
                found,
                expected: data_version,
            }),
            _ => Ok(Some(chunk)),
        }
    }

    /// Writes the chunk at `(x, z)`.
    ///
    /// # Errors
    ///
    /// Fails if the region file cannot be written.
    pub fn save(
        &self,
        regions: &mut Regions,
        x: i32,
        z: i32,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        let mut bytes = Vec::new();
        self.encode().encode_named("", &mut bytes);
        regions.write_chunk(x, z, &bytes, Compression::Zlib, timestamp)
    }

    /// The points of a known type.
    pub fn points(&self) -> impl Iterator<Item = Point> {
        let records = self.sections.values().flat_map(PoiSection::records);
        records.filter_map(|r| {
            let kind = poi_type(&r.kind)?;
            Some(Point {
                pos: [r.pos.x, r.pos.y, r.pos.z],
                kind,
                free_tickets: r.free_tickets,
            })
        })
    }

    /// The tickets taken at the points that have any taken, as [`orewyn_shared::world::Chunk`]
    /// holds them.
    #[must_use]
    pub fn claims(&self) -> BTreeMap<BlockPos, i32> {
        self.points()
            .filter_map(|p| {
                let max = p.kind.max_tickets;
                let taken = max.saturating_sub(p.free_tickets).clamp(0, max);
                let [x, y, z] = p.pos;
                (taken > 0).then_some((BlockPos { x, y, z }, taken))
            })
            .collect()
    }

    /// Makes `points` the points of the known types, with their free tickets, and keeps every
    /// record of an unknown type. Returns whether anything changed. A section made here is not
    /// `valid`: vanilla then looks at its blocks itself.
    pub fn set_points(&mut self, points: &[Point]) -> bool {
        let before = self.clone();
        let wanted: BTreeSet<([i32; 3], &str)> =
            points.iter().map(|p| (p.pos, p.kind.id)).collect();
        for section in self.sections.values_mut() {
            section.records.retain(|_, r| {
                poi_type(&r.kind).is_none()
                    || wanted.contains(&([r.pos.x, r.pos.y, r.pos.z], r.kind.as_str()))
            });
        }
        for &Point {
            pos: [x, y, z],
            kind,
            free_tickets,
        } in points
        {
            let section = self.sections.entry(y.div_euclid(16)).or_default();
            section.insert(PoiRecord {
                pos: BlockPos { x, y, z },
                kind: kind.id.to_owned(),
                free_tickets,
            });
        }
        *self != before
    }

    /// Reads the NBT of a POI chunk. `what` names it in errors.
    ///
    /// # Errors
    ///
    /// Fails on anything that vanilla does not write, so that nothing is dropped unseen.
    pub fn decode(nbt: &NbtCompound, what: &str) -> Result<Self, AnvilError> {
        let bad = |reason: &str| AnvilError::corrupt(what, reason);
        let mut out = Self::default();
        for (name, value) in nbt.iter() {
            match (name, value) {
                ("DataVersion", Nbt::Int(v)) => out.data_version = Some(*v),
                ("Sections", Nbt::Compound(sections)) => {
                    for (key, section) in sections.iter() {
                        let y = key
                            .parse()
                            .map_err(|_| bad("a section key is not a number"))?;
                        let section = section
                            .as_compound()
                            .ok_or_else(|| bad("a section is not a compound"))?;
                        out.sections.insert(y, decode_section(section, what)?);
                    }
                }
                _ => return Err(bad("an unknown key")),
            }
        }
        Ok(out)
    }

    /// The NBT, with the defaults left out as vanilla leaves them out.
    #[must_use]
    pub fn encode(&self) -> NbtCompound {
        let mut sections = NbtCompound::new();
        for (y, section) in &self.sections {
            sections.insert(y.to_string(), Nbt::Compound(encode_section(section)));
        }
        let mut out = NbtCompound::new().with("Sections", Nbt::Compound(sections));
        if let Some(version) = self.data_version {
            out.insert("DataVersion", Nbt::Int(version));
        }
        out
    }
}

fn decode_section(nbt: &NbtCompound, what: &str) -> Result<PoiSection, AnvilError> {
    let bad = |reason: &str| AnvilError::corrupt(what, reason);
    let mut out = PoiSection::default();
    for (name, value) in nbt.iter() {
        match (name, value) {
            ("Valid", Nbt::Byte(v)) => out.valid = *v != 0,
            ("Records", Nbt::List(list)) => {
                for record in list.items() {
                    let record = record
                        .as_compound()
                        .and_then(decode_record)
                        .ok_or_else(|| bad("a record needs `pos` and `type`"))?;
                    out.insert(record);
                }
            }
            _ => return Err(bad("an unknown key in a section")),
        }
    }
    Ok(out)
}

fn decode_record(nbt: &NbtCompound) -> Option<PoiRecord> {
    let Nbt::IntArray(pos) = nbt.get("pos")? else {
        return None;
    };
    let &[x, y, z] = pos.as_slice() else {
        return None;
    };
    let free_tickets = match nbt.get("free_tickets") {
        None => 0,
        Some(Nbt::Int(v)) => *v,
        Some(_) => return None,
    };
    Some(PoiRecord {
        pos: BlockPos { x, y, z },
        kind: nbt.get("type")?.as_str()?.to_owned(),
        free_tickets,
    })
}

fn encode_section(section: &PoiSection) -> NbtCompound {
    let records = section.records().map(|r| {
        let mut out = NbtCompound::new()
            .with("pos", Nbt::IntArray(vec![r.pos.x, r.pos.y, r.pos.z]))
            .with("type", Nbt::String(r.kind.clone()));
        if r.free_tickets != 0 {
            out.insert("free_tickets", Nbt::Int(r.free_tickets));
        }
        Nbt::Compound(out)
    });
    // Every item is a compound, so the list cannot be mixed.
    let records = NbtList::new(records.collect()).unwrap_or_default();
    let mut out = NbtCompound::new().with("Records", Nbt::List(records));
    if section.valid {
        out.insert("Valid", Nbt::Byte(1));
    }
    out
}
