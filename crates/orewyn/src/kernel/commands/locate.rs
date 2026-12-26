//! `locate structure`, `locate biome` and `locate poi`. A player's search runs on a thread of
//! its own, so the tick goes on; standard input and RCON wait for the answer, which they collect
//! at once.

use crate::kernel::commands::Heard;
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

use crate::model::command::Invocation;
use crate::model::{Click, Extra, Hover, PlayerCommand, Span, Text};
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::provider::{Found, Sought};

use super::Source;
use super::block_arg::full_id;
use crate::kernel::tick::State;

mod poi;

/// A search of a player that runs.
#[derive(Debug)]
pub(crate) struct Locating {
    by: Source,
    pub(super) reply: super::Reply,
    asked: Asked,
    answer: Receiver<Result<Option<Found>, String>>,
}

/// What `locate` looks for, by the name of its argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Structure,
    Biome,
    Poi,
}

/// The work of one search, which may run on another thread.
type Search = Box<dyn FnOnce() -> Result<Option<Found>, String> + Send>;

/// What the answer repeats.
#[derive(Debug, Clone)]
struct Asked {
    name: String,
    what: What,
    from: [i32; 3],
}

impl Asked {
    /// What the sender is told, in vanilla's words, with the position to click as vanilla has it.
    fn say(&self, answer: Result<Option<Found>, String>) -> Text {
        let Self { name, what, from } = self;
        let found = match answer {
            Err(why) => return Text::plain(why),
            Ok(None) => return Text::plain(self.nothing()),
            Ok(Some(found)) => found,
        };
        let [x, y, z] = found.at;
        let gap = |a: usize| (f64::from(found.at[a]) - f64::from(from[a])).powi(2);
        // Only a biome is found at a height: vanilla shows `~` for the others.
        let (height, squared) = if *what == What::Biome {
            (y.to_string(), gap(0) + gap(1) + gap(2))
        } else {
            ("~".to_owned(), gap(0) + gap(2))
        };
        let name = if name.starts_with('#') {
            format!("{name} ({})", found.id)
        } else {
            name.clone()
        };
        let position = Span {
            text: format!("[{x}, {height}, {z}]"),
            color: Some("green".to_owned()),
            extra: Some(Box::new(Extra {
                click: Some(Click::Suggest(format!("/tp @s {x} {height} {z}"))),
                hover: Some(Hover::Text(Text::translated("chat.coordinates.tooltip"))),
                ..Extra::default()
            })),
            ..Span::default()
        };
        let mut said = Text::plain(format!("The nearest {name} is at "));
        said.spans.push(position);
        let away = squared.sqrt().floor();
        said.spans
            .extend(Text::plain(format!(" ({away} blocks away)")).spans);
        said
    }

    fn nothing(&self) -> String {
        let name = &self.name;
        match self.what {
            What::Structure => format!("Could not find a structure of type \"{name}\" nearby"),
            What::Biome => {
                format!("Could not find a biome of type \"{name}\" within a reasonable distance")
            }
            What::Poi => format!(
                "Could not find a point of interest of type \"{name}\" within a reasonable distance"
            ),
        }
    }
}

pub(super) fn locate(st: &mut State, by: &Source, i: &Invocation) {
    if let Err(why) = st.start_locating(by, i) {
        st.reply(by, &why);
    }
}

impl State {
    fn start_locating(&mut self, by: &Source, i: &Invocation) -> Result<(), String> {
        // It only tells what it found.
        if by.heard == Heard::Nothing {
            return Ok(());
        }
        let (what, arg) = [
            (What::Structure, "structure"),
            (What::Biome, "biome"),
            (What::Poi, "poi"),
        ]
        .into_iter()
        .find(|(_, arg)| i.args.contains_key(*arg))
        .ok_or("Unknown search")?;
        let name = full_id(i.arg(arg));
        let here = by.position;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a cast of floats saturates"
        )]
        let from = here.map(|v| v.floor() as i32);
        let search = match what {
            What::Poi => self.poi_search(by, &name, from)?,
            What::Structure | What::Biome => self.generator_search(by, what, name.clone(), from)?,
        };
        let asked = Asked { name, what, from };
        let slow = what != What::Poi
            && self
                .chunks
                .get(&by.world)
                .and_then(crate::kernel::chunks::WorldChunks::generator)
                .is_some_and(|(g, _)| g.slow());
        let later = by.player.is_some() || (slow && self.may_answer_later(false));
        if !later {
            // The console and RCON read the words; only a player can click.
            let answer = search();
            self.say_to(by, &asked.say(answer).to_plain());
            return Ok(());
        }
        // One search at a time: a search can take seconds of a core.
        if self.locating.is_some() {
            return Err("Another search is running".to_owned());
        }
        let (tx, answer) = sync_channel(1);
        crate::kernel::tick::pool::spawn_thread("orewyn-locate", move || {
            // The instance may have stopped waiting.
            let _ = tx.send(search());
        })
        .map_err(|e| format!("The search did not start: {e}"))?;
        self.locating = Some(Locating {
            by: by.clone(),
            reply: None,
            asked,
            answer,
        });
        self.held = Some(super::Held::Locate);
        Ok(())
    }

    /// A search that asks the generator of the sender's world.
    fn generator_search(
        &self,
        by: &Source,
        what: What,
        name: String,
        from: Pos,
    ) -> Result<Search, String> {
        let chunks = self.chunks.get(&by.world);
        let (generator, ctx) = chunks
            .and_then(crate::kernel::chunks::WorldChunks::generator)
            .ok_or("The generator of this world cannot be searched")?;
        Ok(Box::new(move || {
            let sought = if what == What::Biome {
                Sought::Biome(&name)
            } else {
                Sought::Structure(&name)
            };
            generator.find(&ctx, sought, from)
        }))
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
        let Some(player) = search.by.player else {
            self.answer_later(search.reply, |st| {
                st.say_to(&search.by, &search.asked.say(answer).to_plain());
            });
            return;
        };
        // As vanilla, the rule hides what was found, and no failure.
        let by = self.source(Some(player));
        if matches!(answer, Ok(Some(_))) && !self.feedback_on(&by) {
            return;
        }
        let said = search.asked.say(answer);
        // When the search ends depends on the machine, so no replay records it.
        self.send_unrecorded(player, PlayerCommand::Message(said));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_biome_is_clicked_with_its_height_and_a_structure_without() {
        let found = || {
            Ok(Some(Found {
                id: "minecraft:x".to_owned(),
                at: [3, 70, 4],
            }))
        };
        for (what, command) in [
            (What::Biome, "/tp @s 3 70 4"),
            (What::Structure, "/tp @s 3 ~ 4"),
        ] {
            let asked = Asked {
                name: "minecraft:x".to_owned(),
                what,
                from: [0, 70, 0],
            };
            let said = asked.say(found());
            let suggested: Vec<_> = said
                .spans
                .iter()
                .filter_map(|s| s.extra.as_ref()?.click.as_ref())
                .collect();
            assert_eq!(suggested, [&Click::Suggest(command.to_owned())]);
        }
    }
}
