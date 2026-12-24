//! The buttons of a test instance block and the run of its test, as vanilla's
//! `TestInstanceBlockEntity` and `GameTestInfo`.

use orewyn_shared::world::behaviour::Pos;

use super::{Known, known};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Message, PlayerCommand, Span, TestAction, TestInstance, TestProgress, Text};

/// Where the structure starts, from its test instance block.
const OFFSET: Pos = [0, 1, 1];

/// The test that waits for its setup ticks. Vanilla runs one at a time from a screen.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TestRun {
    at: Pos,
    ticks: u8,
}

fn translated(key: &str, params: Vec<String>) -> PlayerCommand {
    PlayerCommand::SystemMessage {
        message: Message {
            literal: None,
            translatable: Some(key.to_owned()),
            translatable_params: params,
        },
        overlay: false,
    }
}

fn colored(text: String, color: &str) -> Text {
    Text {
        spans: vec![Span {
            text,
            color: Some(color.to_owned()),
            ..Span::default()
        }],
    }
}

/// The blocks of the structure of the block at `at`, and with `shell` those around it.
fn around(at: Pos, size: [i32; 3], shell: bool) -> impl Iterator<Item = Pos> {
    let low = [0, 1, 2].map(|i| at[i] + OFFSET[i] - i32::from(shell));
    let high = [0, 1, 2].map(|i| at[i] + OFFSET[i] + size[i] - 1 + i32::from(shell));
    (low[0]..=high[0]).flat_map(move |x| {
        (low[1]..=high[1]).flat_map(move |y| (low[2]..=high[2]).map(move |z| [x, y, z]))
    })
}

fn inside(at: Pos, size: [i32; 3], p: Pos) -> bool {
    (0..3).all(|i| (0..size[i]).contains(&(p[i] - at[i] - OFFSET[i])))
}

impl State {
    pub(super) fn test_instance_action(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
        action: TestAction,
        data: &TestInstance,
    ) {
        if matches!(action, TestAction::Init | TestAction::Query) {
            let test = data.test.as_deref();
            let size = known(test).map(|k| k.size);
            let status = PlayerCommand::TestStatus {
                test: Self::describe_test(test),
                // Vanilla tells the size only of a test that is typed in.
                size: size.filter(|_| action == TestAction::Query),
            };
            self.send_command(player, status);
            return;
        }
        self.write_test_instance(world, pos, data);
        match action {
            TestAction::Reset => self.reset_test(player, world, pos, data),
            TestAction::Run => self.run_test(player, world, pos, data),
            // `ponytail:` no structure is saved, as for structure blocks (#419).
            TestAction::Save | TestAction::Export => {
                let [x, y, z] = pos.map(|v| v.to_string());
                let key = "test_instance_block.error.unable_to_save";
                self.send_command(player, translated(key, vec![x, y, z]));
            }
            _ => {}
        }
    }

    fn write_test_instance(&mut self, world: &str, pos: Pos, data: &TestInstance) {
        if let Some(format) = self.test_format(world) {
            let nbt = format.test_instance(data);
            self.write_block_entities(world, vec![(pos, nbt)]);
        }
    }

    fn set_blocks_to(&mut self, world: &str, at: &[Pos], name: &str) {
        let registry = self.chunks.get(world).and_then(|c| c.registry());
        if let Some(state) = registry.and_then(|r| r.state_id(name, &[])) {
            let blocks: Vec<(Pos, u32)> = at.iter().map(|p| (*p, state)).collect();
            self.write_blocks(world, &blocks, true);
        }
    }

    fn remove_barriers(&mut self, world: &str, pos: Pos, test: &Known) {
        let barriers: Vec<Pos> = around(pos, test.size, true)
            .filter(|p| self.name_of_block(world, *p) == Some("minecraft:barrier"))
            .collect();
        self.set_blocks_to(world, &barriers, "minecraft:air");
    }

    /// Takes the barriers away and places the structure anew.
    fn place_test(&mut self, world: &str, pos: Pos, test: &Known) {
        self.remove_barriers(world, pos, test);
        let structure: Vec<Pos> = around(pos, test.size, false).collect();
        self.set_blocks_to(world, &structure, "minecraft:air");
    }

    fn reset_test(&mut self, player: EntityId, world: &str, pos: Pos, data: &TestInstance) {
        let Some(test) = known(data.test.as_deref()) else {
            return;
        };
        self.place_test(world, pos, test);
        // `ponytail:` not green, since a translated message carries no colour here.
        let key = "test_instance_block.reset_success";
        self.send_command(player, translated(key, vec![test.id.to_owned()]));
        self.write_test_instance(
            world,
            pos,
            &TestInstance {
                status: TestProgress::Cleared,
                ..data.clone()
            },
        );
    }

    fn run_test(&mut self, player: EntityId, world: &str, pos: Pos, data: &TestInstance) {
        let [x, y, z] = pos.map(|v| v.to_string());
        let Some(test) = known(data.test.as_deref()) else {
            let key = "test_instance_block.error.no_test";
            self.send_command(player, translated(key, vec![x, y, z]));
            return;
        };
        // A new run stops every other one, as vanilla's ticker is cleared.
        self.chunks
            .values_mut()
            .for_each(|c| c.live.test_run = None);
        self.place_test(world, pos, test);
        // Barriers close the structure in: the test has no view of the sky. No test instance
        // block gives way to them.
        let shell: Vec<Pos> = around(pos, test.size, true)
            .filter(|p| !inside(pos, test.size, *p))
            .filter(|p| self.name_of_block(world, *p) != Some("minecraft:test_instance_block"))
            .collect();
        self.set_blocks_to(world, &shell, "minecraft:barrier");
        let key = "test_instance_block.starting";
        self.send_command(player, translated(key, vec![test.id.to_owned()]));
        let status = TestProgress::Running;
        self.write_test_instance(
            world,
            pos,
            &TestInstance {
                status,
                ..data.clone()
            },
        );
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.live.test_run = Some(TestRun {
                at: pos,
                ticks: test.setup_ticks + 1,
            });
        }
    }

    /// One tick of the test that runs.
    pub(crate) fn tick_game_tests(&mut self) {
        let mut due = Vec::new();
        for (world, chunks) in &mut self.chunks {
            if let Some(run) = &mut chunks.live.test_run {
                run.ticks = run.ticks.saturating_sub(1);
                if run.ticks == 0 {
                    due.push((world.clone(), run.at));
                    chunks.live.test_run = None;
                }
            }
        }
        for (world, pos) in due {
            self.pass_test(&world, pos);
        }
    }

    /// Runs `always_pass`, which succeeds at once, and tells the world.
    fn pass_test(&mut self, world: &str, pos: Pos) {
        let found = self.chunks.get(world).and_then(|c| c.block_entity(pos));
        let (Some(format), Some(nbt)) = (self.test_format(world), found.map(<[u8]>::to_vec)) else {
            return;
        };
        let data = format.read_test_instance(&nbt);
        let Some(test) = known(data.test.as_deref()) else {
            return;
        };
        let status = TestProgress::Finished;
        self.write_test_instance(world, pos, &TestInstance { status, ..data });
        self.remove_barriers(world, pos, test);
        let message = colored(format!("{} passed! (0ms / 0gameticks)", test.id), "green");
        let players: Vec<EntityId> = self.players.values().copied().collect();
        // Vanilla tells every player of the server.
        for p in players {
            self.send_command(p, PlayerCommand::Message(message.clone()));
        }
    }
}
