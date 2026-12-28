use super::*;

fn compound(items: &[(&str, Nbt)]) -> NbtCompound {
    items
        .iter()
        .fold(NbtCompound::new(), |c, (k, v)| c.with(*k, v.clone()))
}

fn string(value: &str) -> Nbt {
    Nbt::String(value.to_owned())
}

/// A file as vanilla 26.4.1 writes it.
fn vanilla(store: &AnvilScoreboard) {
    let kills = compound(&[
        ("Name", string("kills")),
        ("DisplayName", string("Kills")),
        ("CriteriaName", string("playerKillCount")),
        ("display_auto_update", byte(true)),
    ]);
    let vote = compound(&[
        ("Name", string("vote")),
        ("DisplayName", string("vote")),
        ("CriteriaName", string("trigger")),
    ]);
    let alex = compound(&[
        ("Name", string("Alex")),
        ("Objective", string("kills")),
        ("Score", Nbt::Int(5)),
        ("Locked", byte(true)),
        ("display", string("A")),
    ]);
    // An enabled trigger with no score says neither.
    let sam = compound(&[("Name", string("Sam")), ("Objective", string("vote"))]);
    let team = compound(&[("Name", string("red"))]);
    let values = vec![
        ("Objectives", list(vec![kills, vote]).unwrap()),
        ("PlayerScores", list(vec![alex, sam]).unwrap()),
        ("Teams", list(vec![team]).unwrap()),
        (
            "DisplaySlots",
            Nbt::Compound(compound(&[("sidebar.team.red", string("kills"))])),
        ),
    ];
    write_data(&store.path(), 1, values).unwrap();
}

#[test]
fn a_vanilla_file_is_read_and_what_orewyn_does_not_use_stays() {
    let dir = tempfile::tempdir().unwrap();
    let store = AnvilScoreboard {
        folder: dir.path().into(),
    };
    assert!(store.load().unwrap().is_none());
    vanilla(&store);
    let before = store.data().unwrap().unwrap();

    let mut board = store.load().unwrap().unwrap();
    assert!(!board.take_changed());
    assert_eq!(board.score("Alex", "kills").unwrap().value, 5);
    assert!(board.score("Sam", "vote").unwrap().enabled);
    let red = Slot::parse("sidebar.team.red").unwrap();
    assert_eq!(board.shown(red), Some("kills"));

    store.save(&board).unwrap();
    assert_eq!(
        store.load().unwrap().unwrap().score("Alex", "kills"),
        board.score("Alex", "kills")
    );
    let after = store.data().unwrap().unwrap();
    assert_eq!(after.get("Teams"), before.get("Teams"));
    let kills = compounds(&after, "Objectives").next().unwrap();
    assert_eq!(text(kills, "CriteriaName"), Some("playerKillCount"));
    assert_eq!(kills.get("display_auto_update"), Some(&byte(true)));
    let alex = compounds(&after, "PlayerScores").next().unwrap();
    assert_eq!(text(alex, "display"), Some("A"));
}
