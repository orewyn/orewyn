//! `locate structure` and `locate biome`. A player's search runs on a thread of its own, so the
//! tick goes on; standard input and RCON wait for the answer, which they collect at once.

use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

use orewyn_model::command::Invocation;
use orewyn_model::{PlayerCommand, Text};
use orewyn_world::provider::{Found, Sought};

use super::Source;
use super::block_arg::full_id;
use crate::store::EntityId;
use crate::tick::State;

/// A search of a player that runs.
#[derive(Debug)]
pub(crate) struct Locating {
    player: EntityId,
    asked: Asked,
    answer: Receiver<Result<Option<Found>, String>>,
}

/// What the answer repeats.
#[derive(Debug, Clone)]
struct Asked {
    name: String,
    biome: bool,
    from: [i32; 3],
}

impl Asked {
    /// What the sender is told, in vanilla's words.
    fn say(&self, answer: Result<Option<Found>, String>) -> String {
        let Self { name, biome, from } = self;
        let found = match answer {
            Err(why) => return why,
            Ok(None) if *biome => {
                return format!(
                    "Could not find a biome of type \"{name}\" within a reasonable distance"
                );
            }
            Ok(None) => return format!("Could not find a structure of type \"{name}\" nearby"),
            Ok(Some(found)) => found,
        };
        let [x, y, z] = found.at;
        let gap = |a: usize| (f64::from(found.at[a]) - f64::from(from[a])).powi(2);
        // A structure has no height of its own.
        let (height, squared) = if *biome {
            (y.to_string(), gap(0) + gap(1) + gap(2))
        } else {
            ("~".to_owned(), gap(0) + gap(2))
        };
        let name = if name.starts_with('#') {
            format!("{name} ({})", found.id)
        } else {
            name.clone()
        };
        format!(
            "The nearest {name} is at [{x}, {height}, {z}] ({} blocks away)",
            squared.sqrt().floor()
        )
    }
}

pub(super) fn locate(st: &mut State, by: Source, i: &Invocation) {
    if let Err(why) = st.start_locating(by, i) {
        st.reply(by, &why);
    }
}

impl State {
    fn start_locating(&mut self, by: Source, i: &Invocation) -> Result<(), String> {
        let biome = i.args.contains_key("biome");
        let name = full_id(i.arg(if biome { "biome" } else { "structure" }));
        let here = self.position_of(by).block();
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a cast of floats saturates"
        )]
        let from = here.map(|v| v.floor() as i32);
        let world = self.world_of_source(by);
        let chunks = self.chunks.get(&world);
        let (generator, ctx) = chunks
            .and_then(|c| c.generator())
            .ok_or("The generator of this world cannot be searched")?;
        let asked = Asked {
            name: name.clone(),
            biome,
            from,
        };
        let search = move || {
            let sought = if biome {
                Sought::Biome(&name)
            } else {
                Sought::Structure(&name)
            };
            generator.find(&ctx, sought, from)
        };
        let Some(player) = by.player else {
            let answer = search();
            self.reply(by, &asked.say(answer));
            return Ok(());
        };
        // One search at a time: a search can take seconds of a core.
        if self.locating.is_some() {
            return Err("Another search is running".to_owned());
        }
        let (tx, answer) = sync_channel(1);
        std::thread::Builder::new()
            .name("orewyn-locate".to_owned())
            .spawn(move || {
                // The instance may have stopped waiting.
                let _ = tx.send(search());
            })
            .map_err(|e| format!("The search did not start: {e}"))?;
        self.locating = Some(Locating {
            player,
            asked,
            answer,
        });
        Ok(())
    }

    /// Tells the player of a finished search what it found.
    pub(crate) fn poll_locate(&mut self) {
        let Some(search) = self.locating.take() else {
            return;
        };
        let answer = match search.answer.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => {
                self.locating = Some(search);
                return;
            }
            Err(TryRecvError::Disconnected) => Err("The search failed".to_owned()),
        };
        let said = Text::plain(&search.asked.say(answer));
        // When the search ends depends on the machine, so no replay records it.
        self.send_unrecorded(search.player, PlayerCommand::Message(said));
    }
}
