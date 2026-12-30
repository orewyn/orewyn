//! The tests that plugins run (`host:tests/run`), and the answer that each run gets
//! ([ADR-0822](../../../../docs/adr/ADR-0822-plugins-run-the-tests-of-data-packs.md)).

use orewyn_shared::world::behaviour::Pos;

use super::run::TestRun;
use crate::kernel::plugin::HostMessage;
use crate::kernel::tick::State;
use crate::kernel::worlds::IN_ENVIRONMENT;

/// The sender of the message that answers a tag.
const FROM: &str = "host:tests/run";
const NOT_LOADED: &str = "That position is not loaded";

/// What a plugin asks of the tests.
#[derive(Debug)]
pub enum TestAsk {
    /// Runs `test` at the block at `at`, or the test of the block there if `test` is empty.
    Run {
        /// The world ID.
        world: String,
        /// The test instance block.
        at: Pos,
        /// The ID of the test, or empty.
        test: String,
        /// The number of the answer; 0 asks for none.
        tag: u32,
    },
    /// Places the structure of the block at `at` anew.
    Reset {
        /// The world ID.
        world: String,
        /// The test instance block.
        at: Pos,
    },
    /// Takes the test of the block at `at` away.
    Clear {
        /// The world ID.
        world: String,
        /// The test instance block.
        at: Pos,
    },
    /// Stops the tests of every world.
    Stop,
}

/// Who waits for the result of a run.
#[derive(Debug, Clone)]
pub(crate) struct Asker {
    plugin: String,
    tag: u32,
}

/// How a run ended, as the byte that the plugin reads.
#[derive(Debug, Clone, Copy)]
pub(super) enum Outcome {
    Passed = 0,
    Failed = 1,
    Stopped = 2,
    NotRun = 3,
}

/// What the answer says.
struct Answer<'a> {
    outcome: Outcome,
    required: bool,
    tick: i32,
    test: &'a str,
    why: &'a str,
}

impl State {
    /// Does what a plugin asked. The plugin is the one whose op applies now.
    pub(crate) fn test_asked(&mut self, ask: TestAsk) {
        // A setup or teardown that ran or stopped tests would undo the run that it belongs to.
        let in_environment = self.functions.in_environment;
        match ask {
            TestAsk::Run {
                world,
                at,
                test,
                tag,
            } => {
                let asker = (tag != 0).then(|| Asker {
                    plugin: self.asked.by.clone(),
                    tag,
                });
                let outcome = if in_environment {
                    Err(IN_ENVIRONMENT.to_owned())
                } else {
                    self.run_asked_test(&world, at, &test, asker.clone())
                };
                if let Err(why) = outcome {
                    let answer = Answer {
                        outcome: Outcome::NotRun,
                        required: false,
                        tick: 0,
                        test: &test,
                        why: &why,
                    };
                    self.answer_test(asker.as_ref(), &answer);
                }
            }
            _ if in_environment => {}
            TestAsk::Reset { world, at } => {
                if let Some(data) = self.test_block_data(&world, at)
                    && let Some(test) = self.turned_test(&data)
                    && let Some(structure) = &test.structure
                    && self.test_fits(&world, at, test.rotation.size(structure.size))
                {
                    self.reload_test(&world, at, &data, &test);
                }
            }
            TestAsk::Clear { world, at } => {
                if self.test_block_data(&world, at).is_some() {
                    self.stop_test(&world, Some(at));
                    self.clear_test(&world, at);
                }
            }
            TestAsk::Stop => self.stop_tests(),
        }
    }

    /// The settings of the test instance block at `at`, if one is there.
    fn test_block_data(&self, world: &str, at: Pos) -> Option<crate::model::TestInstance> {
        let name = self.name_of_block(world, at)?;
        (name == "minecraft:test_instance_block")
            .then(|| self.test_instance_at(world, at))
            .flatten()
    }

    fn run_asked_test(
        &mut self,
        world: &str,
        at: Pos,
        test: &str,
        asker: Option<Asker>,
    ) -> Result<(), String> {
        if !self.test_fits(world, at, [0; 3]) {
            return Err(NOT_LOADED.to_owned());
        }
        if test.is_empty() {
            let data = self
                .test_block_data(world, at)
                .ok_or("No test instance block is there")?;
            let found = self
                .turned_test(&data)
                .ok_or("The test of the block is not defined")?;
            let size = found.world_size().ok_or("The test has no structure")?;
            if !self.test_fits(world, at, size) {
                return Err(NOT_LOADED.to_owned());
            }
            self.start_run(world, at, &data, found, asker);
            Ok(())
        } else {
            self.new_test(world, at, &crate::model::full_id(test), asker)
        }
    }

    /// Keeps the answer for the next tick. A call now could ask for another run while this
    /// one is being started or stopped.
    fn answer_test(&mut self, asker: Option<&Asker>, answer: &Answer<'_>) {
        let Some(asker) = asker else {
            return;
        };
        let mut payload = vec![answer.outcome as u8, u8::from(answer.required)];
        payload.extend_from_slice(&answer.tick.to_le_bytes());
        payload.extend_from_slice(format!("{}\n{}", answer.test, answer.why).as_bytes());
        let message = HostMessage {
            from: FROM.to_owned(),
            seq: u64::from(asker.tag),
            payload,
        };
        let inbox = self.inboxes.entry(asker.plugin.clone());
        inbox.or_default().push(message);
    }

    /// Answers the plugin that waits for `run`, which is over.
    pub(super) fn answer_ended(&mut self, run: &TestRun, outcome: Outcome, why: &str) {
        let answer = Answer {
            outcome,
            required: run.test.required,
            tick: run.tick,
            test: &run.test.id,
            why,
        };
        self.answer_test(run.asker.as_ref(), &answer);
    }
}
