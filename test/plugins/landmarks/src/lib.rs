//! `test:landmarks`: a generator that can be searched, places its structure, adds an entity
//! and a block entity to a chunk, and reads the old chunks that it could blend with. A world of
//! seed [`MEADOW`] is grass that gets animals, one of seed [`HAMLET`] has a villager and a zombie
//! villager beside the first chunk.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use orewyn::blocks::Nearest;
use orewyn::chunks::Preset;
use orewyn::chunks::behaviour::Built;
use orewyn::chunks::codec::{
    decode_block_positions, decode_chunk, decode_chunks, decode_world, encode_area,
    encode_biome_ids, encode_built, encode_chunk, encode_found, encode_spawn,
};
use orewyn::chunks::provider::Found;
use orewyn::chunks::tag::{Compound, Tag};
use orewyn::chunks::{BlockEntity, BlockPos, ChunkPos, HeightmapKind, Status, StatusPlan};
use orewyn::nbt;
use orewyn::old_chunks;
use orewyn::prelude::*;
use orewyn::world::host::blocks::read;
use orewyn::world::host::types::handles::WorldHandle;

/// The top layer of the ground.
const FLOOR: i32 = 62;
/// Where the tower of the searches is.
const TOWER: [i32; 3] = [32, 63, 48];
const TOWER_ID: &str = "test:tower";
/// The only buried treasure, far from any chunk that a test generates.
const TREASURE: [i32; 3] = [1000, 60, 1000];
const TREASURE_MAPS: &str = "#minecraft:on_treasure_maps";
const MEADOW: i64 = 1;
const HAMLET: i64 = 4;
/// The heightmap value of the ground: blocks above the world's bottom, plus one.
const HEIGHT: u16 = 127;

#[orewyn::plugin]
#[derive(Default)]
struct Landmarks {
    /// Who asked for the search that runs.
    seeker: Option<PlayerHandle>,
}

#[orewyn::handlers]
impl Landmarks {
    #[orewyn::command("seek <structure:text>")]
    fn seek(&mut self, ctx: &mut Ctx, cmd: &Command, structure: &str) -> Result<(), Error> {
        let world = ctx.world(cmd.world())?;
        ctx.find_structure(world, structure, [0, 64, 0])?;
        self.seeker = Some(cmd.player()?);
        Ok(())
    }

    #[orewyn::located_nearest]
    fn found(&mut self, ctx: &mut Ctx, reply: &Answer<Option<Nearest>>) -> Result<(), Error> {
        let told = match &reply.result {
            Ok(Some(found)) => format!("found {} {} {}", found.id, found.at.x, found.at.z),
            Ok(None) => "found nothing".to_string(),
            Err(e) => e.message().to_string(),
        };
        if let Some(player) = self.seeker.take() {
            ctx.tell(player, &told)?;
        }
        Ok(())
    }
}

fn entry(key: &str, value: Tag) -> Compound {
    Compound::from([(key.to_string(), value)])
}

/// An entity of `id` that stands on the ground.
fn standing(id: &str, x: f64, z: f64) -> Compound {
    let mut entity = entry("id", Tag::String(id.into()));
    let pos = [x, f64::from(FLOOR + 1), z].map(Tag::Double);
    entity.insert("Pos".into(), Tag::List(pos.into()));
    entity
}

/// The profession of the villager, which a client is told of.
fn nitwit() -> Compound {
    let mut data = entry("profession", Tag::String("minecraft:nitwit".into()));
    data.insert("type".into(), Tag::String("minecraft:plains".into()));
    data.insert("level".into(), Tag::Int(1));
    data
}

#[orewyn::provides("orewyn:world-gen/api@0.2")]
impl Landmarks {
    fn statuses(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<Vec<u8>, String> {
        Ok(StatusPlan::single(Status::Features).encode())
    }

    fn generate(
        &mut self,
        world: WorldHandle,
        about: Vec<u8>,
        chunk: Vec<u8>,
        status: u8,
        _neighbours: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        let status = Status::from_u8(status).ok_or("unknown status")?;
        let mut chunk = decode_chunk(&chunk).map_err(|e| e.to_string())?;
        let seed = decode_world(&about).map_err(|e| e.to_string())?.seed;
        let ground = if seed == MEADOW {
            "minecraft:grass_block"
        } else {
            "minecraft:stone"
        };
        let ground = read::state_id(ground)?;
        let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
        // A new world has no old chunk; one that has would raise or lower the floor here.
        let old = old_chunks::old(world, chunk.pos.x - 1, chunk.pos.z)
            .map_err(|e| e.message().to_string())?;
        let floor = old.map_or(FLOOR, |old| old.min_section * 16);
        for z in 0..16 {
            for x in 0..16 {
                chunk.set_block(x0 + x, floor, z0 + z, ground);
            }
        }
        if seed == MEADOW {
            for kind in [
                HeightmapKind::WorldSurface,
                HeightmapKind::OceanFloor,
                HeightmapKind::MotionBlocking,
                HeightmapKind::MotionBlockingNoLeaves,
            ] {
                chunk.heightmaps.set_map(kind, [HEIGHT; 256]);
            }
        }
        if seed == HAMLET && (chunk.pos.x, chunk.pos.z) == (1, 0) {
            let mut villager = standing("minecraft:villager", 20.5, 8.5);
            villager.insert("VillagerData".into(), Tag::Compound(nitwit()));
            let zombie = standing("minecraft:zombie_villager", 28.5, 8.5);
            for mob in [villager, zombie] {
                chunk.add_entity(mob).map_err(|e| e.to_string())?;
            }
        }
        if (chunk.pos.x, chunk.pos.z) == (0, 0) {
            let chest = read::state_id("minecraft:chest")?;
            let pos = BlockPos {
                x: 8,
                y: FLOOR + 1,
                z: 12,
            };
            chunk.set_block(pos.x, pos.y, pos.z, chest);
            let data = entry("id", Tag::String("minecraft:chest".into()));
            let nbt = nbt::write_unnamed(&data);
            chunk.block_entities.make_mut().insert(pos, BlockEntity { pos, nbt });
            let stand = standing("minecraft:armor_stand", 8.5, 10.5);
            chunk.add_entity(stand).map_err(|e| e.to_string())?;
        }
        chunk.status = status;
        Ok(encode_chunk(&chunk))
    }

    fn dimension_types(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<String, String> {
        Ok("minecraft:overworld".to_string())
    }

    fn spawn(&mut self, _world: WorldHandle, about: Vec<u8>) -> Result<Vec<u8>, String> {
        let world = decode_world(&about).map_err(|e| e.to_string())?;
        // A world without structures, or of another preset, has its spawn point higher.
        let up = i32::from(!world.structures) + 2 * i32::from(world.preset != Preset::Normal);
        Ok(encode_spawn(Some(BlockPos::new(8, FLOOR + 1 + up, 8))))
    }
}

#[orewyn::provides("orewyn:world-gen/biomes@0.2")]
impl Landmarks {
    fn at(
        &mut self,
        _world: WorldHandle,
        _about: Vec<u8>,
        positions: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        let positions = decode_block_positions(&positions).ok_or("not positions")?;
        // Biome 1 west of the treasure and biome 2 from it to the east.
        let biome = |at: &BlockPos| if at.x < TREASURE[0] { 1 } else { 2 };
        Ok(encode_biome_ids(
            &positions.iter().map(biome).collect::<Vec<_>>(),
        ))
    }
}

#[orewyn::provides("orewyn:world-gen/structures@0.2")]
impl Landmarks {
    fn find(
        &mut self,
        _world: WorldHandle,
        _about: Vec<u8>,
        biome: bool,
        sought: String,
        _x: i32,
        _y: i32,
        _z: i32,
    ) -> Result<Vec<u8>, String> {
        if sought == TREASURE_MAPS {
            let found = Found {
                id: "minecraft:buried_treasure".to_string(),
                at: TREASURE.into(),
            };
            return Ok(encode_found(Some(&found)));
        }
        let known = if biome { "minecraft:plains" } else { TOWER_ID };
        if sought != known {
            return Ok(Vec::new());
        }
        let found = Found {
            id: sought,
            at: TOWER.into(),
        };
        Ok(encode_found(Some(&found)))
    }

    fn locate(
        &mut self,
        _world: WorldHandle,
        _about: Vec<u8>,
        structure: String,
        _x: i32,
        _y: i32,
        _z: i32,
        _radius: i32,
    ) -> Result<Vec<u8>, String> {
        if structure != TOWER_ID {
            return Err("no such structure".into());
        }
        Ok(encode_spawn(Some(TOWER.into())))
    }

    fn place_area(
        &mut self,
        _world: WorldHandle,
        _about: Vec<u8>,
        structure: String,
        x: i32,
        _y: i32,
        z: i32,
    ) -> Result<Vec<u8>, String> {
        if structure != TOWER_ID {
            return Ok(Vec::new());
        }
        let at = ChunkPos::of_block(x, z);
        Ok(encode_area(Some((at, at))))
    }

    fn place(
        &mut self,
        _world: WorldHandle,
        _about: Vec<u8>,
        structure: String,
        x: i32,
        y: i32,
        z: i32,
        around: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        if structure != TOWER_ID {
            return Ok(Vec::new());
        }
        // The chunk of the position is loaded and given: the tower stands on its ground.
        let around = decode_chunks(&around).map_err(|e| e.to_string())?;
        let ground = around
            .iter()
            .any(|c| c.pos == ChunkPos::of_block(x, z) && c.block(x, FLOOR, z) != Some(0));
        if !ground {
            return Err("the ground is not there".into());
        }
        let brick = read::state_id("minecraft:bricks")?;
        let built = Built {
            blocks: vec![([x, y, z], brick), ([x, y + 1, z], brick)],
            ..Built::default()
        };
        Ok(encode_built(Some(&built)))
    }

    fn animals(&mut self, _world: WorldHandle, about: Vec<u8>) -> Result<bool, String> {
        let world = decode_world(&about).map_err(|e| e.to_string())?;
        Ok(world.seed == MEADOW)
    }
}
