//! Plays one case and compares the area that the client sees with vanilla's after each step.
//!
//! Scheduled ticks are frozen, as in the recorder. Every step ends with a barrier that the
//! instance acknowledges after what it changed, so nothing depends on timing.

use crate::common::clock;
use std::collections::BTreeMap;
use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::vanilla::worldgen::features::StateRegistry;
use orewyn_shared::world::behaviour::{BlockBehaviour, BlockView};
use orewyn_shared::world::ticks::TickRandom;

use super::case::{Blocks, Case, Pos, Seen, Step};
use super::player::{Player, Seeing};
use super::setup::{start, world_pos};
use crate::common::building::{dig, joined};

/// How the client's area differs from `want`.
fn differences(
    player: &Player,
    want: &BTreeMap<Pos, u32>,
    ignore: &[String],
    states: &StateRegistry,
) -> Vec<String> {
    let show = |s: Option<u32>| s.map_or_else(|| "nothing".to_owned(), |s| states.text(s));
    let kept = |s: u32| {
        ignore.iter().fold(s, |s, property| {
            let block = states.default_state(states.name(s));
            let value = block.and_then(|b| states.get(b, property));
            value.map_or(s, |v| states.with(s, property, v))
        })
    };
    want.iter()
        .filter(|(at, state)| player.sees(**at).map(kept) != Some(kept(**state)))
        .map(|(at, state)| {
            format!(
                "{at:?} is {}, vanilla {}",
                show(player.sees(*at)),
                show(Some(*state))
            )
        })
        .collect()
}

/// The outcomes of our random tick that vanilla never had.
fn strange(
    player: &Player,
    at: Pos,
    times: u64,
    allowed: &[Blocks],
    day_time: u64,
    behaviour: &dyn BlockBehaviour,
) -> Vec<String> {
    let view = Seeing { player, day_time };
    let Some(state) = view.state(at) else {
        return vec![format!("{at:?} is not loaded")];
    };
    let mut found = BTreeMap::new();
    for seed in 0..times {
        let mut source = TickRandom::new(&[seed]);
        let reaction = behaviour.random_tick(&view, at, state, &mut source);
        let changes = reaction.changes.into_iter().flat_map(|c| c.blocks);
        let mut got: Blocks = reaction.blocks.into_iter().chain(changes).collect();
        got.retain(|(p, s)| view.state(*p) != Some(*s));
        got.sort_by_key(|([x, y, z], _)| [*y, *z, *x]);
        if !allowed.contains(&got) {
            found.insert(got, seed);
        }
    }
    found
        .iter()
        .map(|(got, seed)| format!("random tick {seed} at {at:?} gives {got:?}, vanilla never"))
        .collect()
}

/// What differs from vanilla, at the first step where something does.
pub async fn play(case: &Case, states: &StateRegistry) -> Vec<String> {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    let behaviour = orewyn::vanilla::blocks::VanillaBlocks::load(&data).unwrap();
    let instance = start(case).await;
    let kernel = instance.kernel_stats();
    let pace = kernel.pace();
    pace.freeze_block_ticks();
    let mut player = Player {
        client: joined(&instance, "Ann").await,
        sequence: 0,
    };
    player.barrier().await;

    // What the recorder saw, starting from the setup.
    // Looked up once: each lookup by name reads the registry again, which takes long enough
    // over an area to time the client out.
    let [stone, air] = ["stone", "air"].map(|n| states.parse(&format!("minecraft:{n}")).unwrap());
    let ground = |at: &Pos| if at[1] < 0 { stone } else { air };
    let mut want: BTreeMap<Pos, u32> = case.area().iter().map(|p| (*p, ground(p))).collect();
    want.extend(case.setup.iter().copied());

    let mut wrong = differences(&player, &want, &case.ignore, states);
    let mut day_time = 0;
    for (number, (step, seen)) in case.steps.iter().enumerate() {
        if !wrong.is_empty() {
            break;
        }
        match step {
            Step::Use(u) => player.use_on(u).await,
            Step::Air { item, yaw, pitch } => player.use_air(item, (*yaw, *pitch)).await,
            Step::Break(at) => {
                player.sequence += 1;
                let start = PlayerActionKind::StartDestroyBlock;
                dig(&mut player.client, start, world_pos(*at), player.sequence).await;
            }
            Step::Burn(at) => player.burn(&instance, *at).await,
            Step::Command { run, .. } => {
                let [x, y, z] = world_pos([0; 3]);
                let line = format!("execute positioned {x} {y} {z} run {run}");
                player.client.command(&line).await.unwrap();
            }
            Step::Ticks(n) => {
                for _ in 0..*n {
                    pace.step_block_ticks();
                    // A step is taken only once its blocks have ticked, so what is sent after
                    // this wait finds them ticked. Taken any sooner, cases fail at random
                    // with water and lava a step behind (issue #4023).
                    while pace.has_block_steps() {
                        clock::sleep(Duration::from_millis(1)).await;
                    }
                }
            }
            // Only what a random tick does is asked of it, so only the view hears the time.
            Step::Time(at) => day_time = *at,
            Step::Random { .. } => {}
        }
        player.barrier().await;
        match (step, seen) {
            (Step::Random { at, times }, Seen::Outcomes(allowed)) => {
                wrong = strange(&player, *at, *times, allowed, day_time, &behaviour);
            }
            (_, Seen::Changes(changes)) => {
                want.extend(changes.iter().copied());
                wrong = differences(&player, &want, &case.ignore, states);
            }
            _ => wrong.push("the recording does not fit; record it again".to_owned()),
        }
        wrong = wrong
            .iter()
            .map(|w| format!("step {}: {w}", number + 1))
            .collect();
    }
    drop(player);
    instance.shutdown().await;
    wrong
}
