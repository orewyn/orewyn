//! The run of a test, as vanilla's `GameTestInfo` and `BlockBasedTestInstance`.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::environment::Undo;
use super::mode_of;
use super::place::around;
use super::plugins::{Asker, Outcome};
use crate::kernel::blocks::write::Editor;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{
    Message, PlayerCommand, Span, TestBlockMode, TestDefinition, TestInstance, TestProgress, Text,
};

/// The test that runs. Vanilla runs one at a time from a screen.
#[derive(Debug, Clone)]
pub(crate) struct TestRun {
    pub(super) at: Pos,
    /// The tick of the test; below 0 while it is set up.
    pub(super) tick: i32,
    pub(super) test: Arc<TestDefinition>,
    /// What ends its environment.
    pub(super) restore: Vec<Undo>,
    /// The plugin that waits for the result.
    pub(super) asker: Option<Asker>,
}

/// How a test ended.
enum End {
    Passed,
    Failed(String),
}

pub(crate) fn translated(key: &str, params: Vec<String>) -> PlayerCommand {
    PlayerCommand::SystemMessage {
        message: Message {
            translatable_params: params,
            ..Message::key(key)
        },
        overlay: false,
    }
}

pub(super) fn colored(text: String, color: &str) -> Text {
    Text {
        spans: vec![Span {
            text,
            color: Some(color.to_owned()),
            ..Span::default()
        }],
    }
}

/// Vanilla's English of a block that a structure lacks, on the tick it was looked for.
fn missing(mode: &str, tick: i32) -> End {
    End::Failed(format!(
        "Test structure missing {mode} block on tick {tick}"
    ))
}

impl State {
    pub(super) fn write_test_instance(&mut self, world: &str, pos: Pos, data: &TestInstance) {
        if let Some(format) = self.container_format(world) {
            let nbt = format.test_instance(data);
            self.write_block_entities(world, vec![(pos, nbt)]);
        }
    }

    /// One tick of the test that runs.
    pub(crate) fn tick_game_tests(&mut self) {
        let mut due = Vec::new();
        for (world, chunks) in &mut self.chunks {
            // A test waits while its chunks are not loaded.
            let loaded = chunks.live.test_run.as_ref().is_some_and(|run| {
                let size = run.test.world_size().unwrap_or([1; 3]);
                around(run.at, size, false).all(|p| chunks.state(p).is_some())
            });
            if let Some(run) = chunks.live.test_run.as_mut().filter(|_| loaded) {
                run.tick += 1;
                if run.tick >= 0 {
                    due.push((world.clone(), run.clone()));
                }
            }
        }
        for (world, run) in due {
            let end = if run.test.function.is_some() {
                // `always_pass`, which succeeds at once.
                Some(End::Passed)
            } else {
                self.watch_test(&world, &run)
            };
            if let Some(end) = end {
                self.take_test(&world, None);
                self.end_test(&world, &run, end);
            }
        }
    }

    /// The test blocks of `mode` in the structure.
    fn test_blocks(&self, world: &str, run: &TestRun, mode: TestBlockMode) -> Vec<Pos> {
        let Some(size) = run.test.world_size() else {
            return Vec::new();
        };
        let Some(chunks) = self.chunks.get(world) else {
            return Vec::new();
        };
        let is = |at: &Pos| {
            let registry = chunks.registry()?;
            let state = chunks.state(*at)?;
            let name = registry.block_name(state)?;
            let found = mode_of(registry.state(state)?)?;
            Some(name == "minecraft:test_block" && found == mode)
        };
        around(run.at, size, false)
            .filter(|p| is(p) == Some(true))
            .collect()
    }

    /// Those of `blocks` that triggered since the last look, which forgets that.
    fn triggered(&mut self, world: &str, blocks: &[Pos]) -> Vec<Pos> {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return Vec::new();
        };
        let seen = &mut chunks.live.test_blocks;
        blocks
            .iter()
            .filter(|p| {
                seen.get_mut(*p)
                    .is_some_and(|b| std::mem::take(&mut b.triggered))
            })
            .copied()
            .collect()
    }

    fn test_message(&self, world: &str, at: Pos) -> String {
        let nbt = self.chunks.get(world).and_then(|c| c.block_entity(at));
        match (self.container_format(world), nbt) {
            (Some(format), Some(nbt)) => format.read_test_message(nbt),
            _ => String::new(),
        }
    }

    fn log_test_block(&self, world: &str, run: &TestRun, at: Pos, mode: TestBlockMode) {
        let message = self.test_message(world, at);
        if !message.trim().is_empty() {
            let (test, mode) = (&run.test.id, mode.name());
            tracing::info!("Test {mode} (at {at:?}): {message} [{test}]");
        }
    }

    /// Triggers the one start block of the structure.
    fn start_test(&mut self, world: &str, run: &TestRun) -> Option<End> {
        let starts = self.test_blocks(world, run, TestBlockMode::Start);
        let &[start] = starts.as_slice() else {
            return Some(if starts.is_empty() {
                missing("Start", run.tick)
            } else {
                End::Failed(format!("Too many Start blocks on tick {}", run.tick))
            });
        };
        self.log_test_block(world, run, start, TestBlockMode::Start);
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        if let Some(chunks) = self.chunks.get_mut(world)
            && let Some(state) = chunks.state(start)
        {
            chunks.live.test_blocks.entry(start).or_default().source = true;
            Editor::new(chunks, changed).tell_neighbours(start, state);
        }
        None
    }

    /// One tick of a block based test: whether an accept or a fail block triggered, or the
    /// time is up.
    fn watch_test(&mut self, world: &str, run: &TestRun) -> Option<End> {
        if run.tick == 0
            && let Some(end) = self.start_test(world, run)
        {
            return Some(end);
        }
        let max = run.test.max_ticks;
        if run.tick > max {
            return Some(End::Failed(format!(
                "Didn't succeed or fail within {max} ticks"
            )));
        }
        let accept = self.test_blocks(world, run, TestBlockMode::Accept);
        if accept.is_empty() {
            return Some(missing("Accept", run.tick));
        }
        if !self.triggered(world, &accept).is_empty() {
            return Some(End::Passed);
        }
        let fails = self.test_blocks(world, run, TestBlockMode::Fail);
        if let Some(&at) = self.triggered(world, &fails).first() {
            let message = self.test_message(world, at);
            return Some(End::Failed(format!("{message} on tick {}", run.tick)));
        }
        let logs = self.test_blocks(world, run, TestBlockMode::Log);
        for at in self.triggered(world, &logs) {
            self.log_test_block(world, run, at, TestBlockMode::Log);
        }
        None
    }

    /// Marks the block's test as done and tells every player of the server, as vanilla does.
    fn end_test(&mut self, world: &str, run: &TestRun, end: End) {
        match &end {
            End::Passed => self.answer_ended(run, Outcome::Passed, ""),
            End::Failed(why) => self.answer_ended(run, Outcome::Failed, why),
        }
        let found = self.chunks.get(world).and_then(|c| c.block_entity(run.at));
        let (Some(format), Some(nbt)) = (self.container_format(world), found.map(<[u8]>::to_vec))
        else {
            return;
        };
        let status = TestProgress::Finished;
        let data = format.read_test_instance(&nbt);
        self.write_test_instance(world, run.at, &TestInstance { status, ..data });
        let id = &run.test.id;
        let message = match end {
            End::Passed => {
                if let Some(size) = run.test.world_size() {
                    self.remove_barriers(world, run.at, size);
                }
                // `ponytail:` the time is not measured, so it reads 0.
                let tick = run.tick;
                colored(format!("{id} passed! (0ms / {tick}gameticks)"), "green")
            }
            End::Failed(error) if run.test.required => {
                colored(format!("{id} failed! {error}"), "red")
            }
            End::Failed(error) => colored(format!("(optional) {id} failed! {error}"), "yellow"),
        };
        // Standard input and RCON hear no chat.
        tracing::info!(target: "orewyn::console", "{}", message.to_plain());
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for p in players {
            self.send_command(p, PlayerCommand::Message(message.clone()));
        }
    }
}
