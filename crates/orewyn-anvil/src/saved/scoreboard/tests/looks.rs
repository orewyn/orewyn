//! Criteria, number formats and display names in the file.

use super::*;
use crate::model::scoreboard::{DUMMY, NumberFormat};

/// The formats as vanilla 26.4.1 writes them.
#[test]
fn number_formats_and_looks_keep_vanilla_s_form() {
    let dir = tempfile::tempdir().unwrap();
    let store = AnvilScoreboard {
        folder: dir.path().into(),
    };
    let styled = compound(&[
        ("type", string("minecraft:styled")),
        ("color", string("red")),
        ("bold", byte(true)),
    ]);
    let value = compound(&[("color", string("gold")), ("text", string("f"))]);
    let fixed = compound(&[
        ("type", string("minecraft:fixed")),
        ("value", Nbt::Compound(value)),
    ]);
    let kills = compound(&[
        ("Name", string("kills")),
        ("DisplayName", string("Kills")),
        ("CriteriaName", string("playerKillCount")),
        ("format", Nbt::Compound(styled)),
        ("display_auto_update", byte(true)),
    ]);
    let unknown = compound(&[("type", string("mod:other"))]);
    let odd = compound(&[
        ("Name", string("odd")),
        ("DisplayName", string("odd")),
        ("format", Nbt::Compound(unknown)),
    ]);
    let alex = compound(&[
        ("Name", string("Alex")),
        ("Objective", string("kills")),
        ("Locked", byte(true)),
        ("Score", Nbt::Int(3)),
        ("display", string("The A")),
        ("format", Nbt::Compound(fixed)),
    ]);
    let values = vec![
        (
            "Objectives",
            list(vec![kills.clone(), odd.clone()]).unwrap(),
        ),
        ("PlayerScores", list(vec![alex.clone()]).unwrap()),
    ];
    write_data(&store.path(), 1, values).unwrap();

    let mut board = store.load().unwrap().unwrap();
    assert_eq!(board.objective("odd").unwrap().criterion, DUMMY);
    assert_eq!(board.objective("odd").unwrap().number_format, None);
    store.save(&board).unwrap();
    let data = store.data().unwrap().unwrap();
    let written: Vec<_> = compounds(&data, "Objectives").collect();
    assert_eq!(written, [&kills, &odd]);
    assert_eq!(compounds(&data, "PlayerScores").next(), Some(&alex));

    // What a plugin changes is written, and read again.
    let option = |o| ScoreChange::ObjectiveOption("kills".into(), o);
    let look = |look| ScoreChange::ScoreLook {
        holder: "Alex".into(),
        objective: "kills".into(),
        look,
    };
    for change in [
        option(ObjectiveOption::Criterion(DUMMY.into())),
        option(ObjectiveOption::NumberFormat(Some(NumberFormat::Blank))),
        option(ObjectiveOption::AutoUpdate(false)),
        look(ScoreLook::Name(None)),
        look(ScoreLook::NumberFormat(Some(NumberFormat::styled(
            Text::from_component(&string("x"), &|_| true).unwrap(),
        )))),
    ] {
        board.apply(change).unwrap();
    }
    store.save(&board).unwrap();
    let again = store.load().unwrap().unwrap();
    assert_eq!(again.objective("kills"), board.objective("kills"));
    assert_eq!(again.looks("Alex", "kills"), board.looks("Alex", "kills"));
    let data = store.data().unwrap().unwrap();
    let kills = compounds(&data, "Objectives").next().unwrap();
    assert_eq!(kills.get("CriteriaName"), None);
    assert_eq!(kills.get("display_auto_update"), None);
}
