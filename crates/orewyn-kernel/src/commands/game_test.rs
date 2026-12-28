//! `test`: runs, resets, stops and clears the game tests of data packs, with vanilla's
//! messages.
//!
//! `ponytail:` one test at a time, named in full. Upgrade path: a selector such as `acme:*`,
//! with the tests side by side, together with vanilla's other sub-commands.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::spawning::SpawnView;

use super::Source;
use crate::kernel::tick::State;
use crate::model::command::Invocation;
use crate::model::{TestDefinition, TestInstance};

/// How far `runclosest` and `resetclosest` look, in blocks.
const NEAR: i32 = 15;
/// How far `clearall` looks without a radius.
const CLEAR_RADIUS: i32 = 250;
const NOT_LOADED: &str = "That position is not loaded";

fn block_of(at: [f64; 3]) -> Pos {
    #[expect(clippy::cast_possible_truncation, reason = "a block of the world")]
    let block = at.map(|v| v.floor() as i32);
    block
}

/// The test of the block, if it has one with a structure.
fn test_of(st: &mut State, data: &TestInstance, pos: Pos) -> Result<TestDefinition, String> {
    let [x, y, z] = pos;
    match st.turned_test(data) {
        Some(test) if test.structure.is_some() => Ok(test),
        Some(_) => Err(format!(
            "Unable to run test instance at {x}, {y}, {z} since it has no test structure"
        )),
        None => Err(format!(
            "Unable to run test instance at {x}, {y}, {z} since it has an undefined test"
        )),
    }
}

/// Sets a test instance block for `id` three blocks south of the sender, on the ground,
/// and runs it.
fn run(st: &mut State, by: &Source, id: &str) -> Result<String, String> {
    let id = if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    };
    let test = st
        .test_definition(Some(&id))
        .ok_or_else(|| format!("Test {id} could not be found"))?;
    let size = test
        .structure
        .as_ref()
        .map(|s| s.size)
        .ok_or_else(|| format!("Test structure {} could not be found", test.structure_id))?;
    let [x, _, z] = block_of(by.position);
    let chunks = st.chunks.get(&by.world).ok_or(NOT_LOADED)?;
    let pos = [x, chunks.top(x, z).ok_or(NOT_LOADED)?, z.saturating_add(3)];
    let state = chunks
        .registry()
        .and_then(|r| r.state_id_or_default("minecraft:test_instance_block", &[]))
        .ok_or("This world has no test instance block")?;
    if !st.test_fits(&by.world, pos, test.rotation.size(size)) {
        return Err(NOT_LOADED.to_owned());
    }
    let format = st
        .container_format(&by.world)
        .ok_or("This world keeps no block entities")?;
    let data = TestInstance {
        test: Some(id),
        size,
        ..TestInstance::default()
    };
    st.write_blocks(&by.world, &[(pos, state)], true);
    st.write_block_entities(&by.world, vec![(pos, format.test_instance(&data))]);
    st.start_run(&by.world, pos, &data, test);
    Ok("Running 1 test(s)...".to_owned())
}

/// The nearest test instance block and its settings.
fn closest(st: &State, by: &Source) -> Option<(Pos, TestInstance)> {
    let found = st.tests_near(&by.world, block_of(by.position), NEAR);
    let pos = *found.first()?;
    Some((pos, st.test_instance_at(&by.world, pos)?))
}

fn run_closest(st: &mut State, by: &Source) -> Result<String, String> {
    let (pos, data) = closest(st, by).ok_or("No tests found")?;
    let test = test_of(st, &data, pos)?;
    st.start_run(&by.world, pos, &data, test);
    Ok("Running 1 test(s)...".to_owned())
}

fn reset_closest(st: &mut State, by: &Source) -> Result<String, String> {
    let (pos, data) = closest(st, by).ok_or("Could not find any tests to reset")?;
    let test = test_of(st, &data, pos)?;
    st.stop_tests();
    st.reload_test(&by.world, pos, &data, &test);
    Ok("Reset 1 structure(s)".to_owned())
}

fn clear_all(st: &mut State, by: &Source, radius: i32) -> Result<String, String> {
    st.stop_tests();
    let found = st.tests_near(&by.world, block_of(by.position), radius);
    if found.is_empty() {
        return Err("Could not find any tests to clear".to_owned());
    }
    for &pos in &found {
        st.clear_test(&by.world, pos);
    }
    Ok(format!("Cleared {} structure(s)", found.len()))
}

pub(super) fn test(st: &mut State, by: &Source, i: &Invocation) {
    // A setup or teardown that ran or stopped tests would undo the run that it belongs to.
    if st.functions.in_environment {
        return st.reply(by, "A test environment function cannot run or stop tests");
    }
    // The order of the syntaxes in the table.
    let outcome = match i.syntax {
        0 => run(st, by, i.arg("test")),
        1 => run_closest(st, by),
        2 => reset_closest(st, by),
        3 => {
            st.stop_tests();
            return;
        }
        _ => {
            let radius = i.args.get("radius").and_then(|r| r.parse().ok());
            clear_all(st, by, radius.unwrap_or(CLEAR_RADIUS))
        }
    };
    match outcome {
        Ok(message) => st.success(by, &message),
        Err(why) => st.reply(by, &why),
    }
}
