//! `place`, with vanilla's messages
//! ([commands guide](../../../../docs/guides/commands.md)).

use std::sync::Arc;

use orewyn_shared::world::behaviour::{
    BlockView as _, Built, DataPacks, JigsawStart, Pos, StructureMirror, StructureRotation,
};
use orewyn_shared::world::ticks::TickRandom;

use super::Source;
use super::block_arg::full_id;
use crate::kernel::structure_blocks::Stamp;
use crate::kernel::tick::State;
use crate::model::command::Invocation;
use crate::model::structure_id;
use orewyn_shared::world::provider::{WorldCtx, WorldGenerator};

/// The place of `... <seed> strict` among the syntaxes: its word is no argument.
const STRICT_SYNTAX: usize = 12;

/// What keeps the random numbers of `place feature` apart from other uses of the tick.
const FEATURE_SALT: u64 = 0x91AC_E000;

/// What one placement of a structure is.
#[derive(Clone)]
pub(super) struct Order {
    pub generator: Arc<dyn WorldGenerator>,
    pub world: WorldCtx,
    pub structure: String,
    pub at: Pos,
}

pub(super) const UNLOADED: &str = "That position is not loaded";

/// The name that an argument gives, with its namespace.
fn name(i: &Invocation, arg: &str) -> Result<String, String> {
    let typed = i.arg(arg);
    structure_id(&full_id(typed)).ok_or_else(|| format!("Invalid ID: {typed}"))
}

pub(super) fn at_text([x, y, z]: Pos) -> String {
    format!("{x}, {y}, {z}")
}

impl State {
    /// The position of the command, or else of its sender, in a loaded chunk.
    fn place_pos(&self, by: &Source, i: &Invocation) -> Result<Pos, String> {
        if let Some(text) = i.args.get("pos") {
            return self.block_pos(by, &by.world, text);
        }
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a cast of floats saturates"
        )]
        let pos = by.position.map(|v| v.floor() as i32);
        let chunks = self.chunks.get(&by.world);
        chunks.and_then(|c| c.state(pos)).ok_or(UNLOADED)?;
        Ok(pos)
    }

    /// Writes what was built; false when nothing was.
    pub(super) fn put_built(&mut self, world: &str, built: Option<Built>) -> Result<bool, String> {
        let Some(built) = built else {
            return Ok(false);
        };
        if built.unloaded {
            return Err(UNLOADED.to_owned());
        }
        self.place_generated(world, &built);
        Ok(true)
    }

    fn place_feature(&mut self, by: &Source, i: &Invocation) -> Result<String, String> {
        let feature = name(i, "feature")?;
        let pos = self.place_pos(by, i)?;
        let chunks = self.chunks.get(&by.world).ok_or(UNLOADED)?;
        // As vanilla: the chunk of the position and the ones around it.
        let loaded = |dx: i32, dz: i32| {
            chunks
                .state([pos[0] + dx * 16, pos[1], pos[2] + dz * 16])
                .is_some()
        };
        if !(-1..=1).all(|x| (-1..=1).all(|z| loaded(x, z))) {
            return Err(UNLOADED.to_owned());
        }
        // The position too, so that two features of one tick differ.
        let [x, y, z] = pos.map(|v| u64::from(v.cast_unsigned()));
        let seed = TickRandom::new(&[self.tick, FEATURE_SALT, x, y, z])
            .next_u64()
            .cast_signed();
        let mut built = None;
        for provider in &chunks.providers.blocks {
            built = provider.feature(chunks, &feature, pos, seed)?;
            if built.is_some() {
                break;
            }
        }
        // A feature drops what it cannot write, so the loaded chunks are all that it asks.
        let built = built.map(|b| Built {
            unloaded: false,
            ..b
        });
        if !self.put_built(&by.world, built)? {
            return Err("Failed to place feature".to_owned());
        }
        Ok(format!("Placed \"{feature}\" at {}", at_text(pos)))
    }

    fn place_jigsaw(&mut self, by: &Source, i: &Invocation) -> Result<String, String> {
        let failed = || "Failed to generate jigsaw".to_owned();
        let (pool, target) = (name(i, "pool")?, name(i, "target")?);
        let levels = i.arg("max-depth").parse().map_err(|_| failed())?;
        let pos = self.place_pos(by, i)?;
        let tests = self.player_settings.tests.clone();
        let packs = tests.map(|t| -> Arc<dyn DataPacks> { t });
        let chunks = self.chunks.get(&by.world).ok_or(UNLOADED)?;
        let start = JigsawStart {
            at: pos,
            pool: &pool,
            target: &target,
            levels,
            keep_jigsaws: false,
            seed: chunks.seed(),
            packs: packs.as_ref(),
        };
        let providers = &chunks.providers.blocks;
        // An unknown pool and a pool without the target give nothing.
        let built = providers
            .iter()
            .find_map(|p| p.jigsaw(chunks, &start))
            .filter(|b| b.unloaded || !b.blocks.is_empty() || !b.entities.is_empty());
        if !self.put_built(&by.world, built)? {
            return Err(failed());
        }
        Ok(format!("Generated jigsaw at {}", at_text(pos)))
    }

    fn place_structure(&mut self, by: &Source, i: &Invocation) -> Result<(), String> {
        let structure = name(i, "structure")?;
        let pos = self.place_pos(by, i)?;
        let chunks = self.chunks.get(&by.world).ok_or(UNLOADED)?;
        let (generator, world) = chunks
            .generator()
            .ok_or("The generator of this world has no structures")?;
        let order = Order {
            generator,
            world,
            structure,
            at: pos,
        };
        if order.generator.slow() {
            return if self.may_answer_later(by.player.is_some()) {
                self.place_beside(by, order)
            } else {
                self.place_now(by, &order)
            };
        }
        // ponytail: a native layout is worked out on the tick, which one command can afford.
        let built =
            order
                .generator
                .place_structure(&order.world, &order.structure, order.at, chunks)?;
        self.placed(by, &order, built)
    }

    fn place_template(&mut self, by: &Source, i: &Invocation) -> Result<String, String> {
        let template = name(i, "template")?;
        let pos = self.place_pos(by, i)?;
        let structure = self
            .player_settings
            .tests
            .as_ref()
            .and_then(|t| t.structure(&template))
            .ok_or_else(|| format!("There is no template with ID \"{template}\""))?;
        let word = |arg| i.args.get(arg).map(String::as_str);
        let rotation = StructureRotation::ALL
            .into_iter()
            .find(|r| Some(r.name()) == word("rotation"))
            .unwrap_or_default();
        let mirror = match word("mirror") {
            Some("left_right") => StructureMirror::LeftRight,
            Some("front_back") => StructureMirror::FrontBack,
            _ => StructureMirror::None,
        };
        let integrity = word("integrity")
            .and_then(|w| w.parse().ok())
            .unwrap_or(1.0);
        let seed = match word("seed").and_then(|w| w.parse().ok()).unwrap_or(0) {
            // Vanilla takes the clock for a seed of 0.
            0 => self.tick.cast_signed(),
            seed => seed,
        };
        let chunks = self.chunks.get(&by.world).ok_or(UNLOADED)?;
        let far = rotation.apply(mirror.apply(structure.size.map(|v| (v - 1).max(0))));
        let span = |a: usize| {
            let (from, to) = (pos[a], pos[a] + far[a]);
            (from.min(to) >> 4)..=(from.max(to) >> 4)
        };
        let loaded = |x: i32, z: i32| chunks.state([x * 16, pos[1], z * 16]).is_some();
        if !span(0).all(|x| span(2).all(|z| loaded(x, z))) {
            return Err(UNLOADED.to_owned());
        }
        if structure.blocks.is_empty() && structure.entities.is_empty() {
            return Err("Failed to place template".to_owned());
        }
        let how = Stamp {
            mirror,
            rotation,
            integrity,
            seed,
            strict: i.syntax == STRICT_SYNTAX,
            entities: true,
        };
        self.stamp_structure(&by.world, pos, &structure, &how);
        Ok(format!(
            "Loaded template \"{template}\" at {}",
            at_text(pos)
        ))
    }
}

pub(super) fn place(st: &mut State, by: &Source, i: &Invocation) {
    let done = if i.args.contains_key("feature") {
        st.place_feature(by, i)
    } else if i.args.contains_key("pool") {
        st.place_jigsaw(by, i)
    } else if i.args.contains_key("structure") {
        // It tells the sender itself, when it is done.
        match st.place_structure(by, i) {
            Ok(()) => return,
            Err(why) => Err(why),
        }
    } else {
        st.place_template(by, i)
    };
    match done {
        Ok(said) => st.success(by, &said),
        Err(why) => st.reply(by, &why),
    }
}
