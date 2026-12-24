//! `difficulty`: asks and sets the difficulty of the sender's world, with vanilla's messages.

use crate::model::Difficulty;
use crate::model::command::Invocation;

use super::Source;
use crate::kernel::tick::State;

/// How vanilla writes a difficulty in a message.
fn title(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Peaceful => "Peaceful",
        Difficulty::Easy => "Easy",
        Difficulty::Normal => "Normal",
        Difficulty::Hard => "Hard",
    }
}

pub(super) fn difficulty(st: &mut State, by: Source, i: &Invocation) {
    let world = st.world_of_source(by);
    let name = i.arg("difficulty");
    let now = st.difficulty_of(&world);
    if name.is_empty() {
        let message = format!("The difficulty is {}", title(now));
        return st.answer(by, &message);
    }
    let Some(difficulty) = Difficulty::parse(name) else {
        return st.reply(by, &format!("Unknown difficulty: {name}"));
    };
    if difficulty == now {
        let message = format!("The difficulty did not change; it is already set to {name}");
        return st.reply(by, &message);
    }
    st.set_difficulty(&world, difficulty);
    let message = format!("The difficulty has been set to {}", title(difficulty));
    st.success(by, &message);
}
