use super::*;
use crate::model::board::{TeamRules, Who};
use crate::model::scoreboard::TeamChange;

mod looks;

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
    let players = NbtList::new(vec![string("Alex"), string("Sam")]).unwrap();
    // Vanilla leaves out what is as usual.
    let red = compound(&[
        ("Name", string("red")),
        ("DisplayName", string("Red team")),
        ("TeamColor", string("red")),
        ("AllowFriendlyFire", byte(false)),
        ("MemberNamePrefix", string("[R] ")),
        ("NameTagVisibility", string("hideForOtherTeams")),
        ("CollisionRule", string("pushOwnTeam")),
        ("DeathMessageVisibility", string("never")),
        ("Players", Nbt::List(players)),
    ]);
    let plain = compound(&[("Name", string("plain"))]);
    let values = vec![
        ("Objectives", list(vec![kills, vote]).unwrap()),
        ("PlayerScores", list(vec![alex, sam]).unwrap()),
        ("Teams", list(vec![red, plain]).unwrap()),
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
    // Teams are written by name, which is not the order of this file.
    for then in compounds(&before, "Teams") {
        let now = compounds(&after, "Teams")
            .find(|t| t.get("Name") == then.get("Name"))
            .unwrap();
        for (key, value) in then.iter() {
            assert_eq!(now.get(key), Some(value), "{key}");
        }
    }
    assert_eq!(
        board.looks("Alex", "kills").unwrap().name,
        Some(Text::plain("A"))
    );
    assert_eq!(
        board.objective("kills").unwrap().criterion,
        "playerKillCount"
    );
    assert!(board.objective("kills").unwrap().auto_update);
    let kills = compounds(&after, "Objectives").next().unwrap();
    assert_eq!(text(kills, "CriteriaName"), Some("playerKillCount"));
    assert_eq!(kills.get("display_auto_update"), Some(&byte(true)));
    let alex = compounds(&after, "PlayerScores").next().unwrap();
    assert_eq!(text(alex, "display"), Some("A"));
}

#[test]
fn the_teams_of_a_vanilla_file_are_read_and_changes_are_written() {
    let dir = tempfile::tempdir().unwrap();
    let store = AnvilScoreboard {
        folder: dir.path().into(),
    };
    vanilla(&store);
    let mut board = store.load().unwrap().unwrap();
    let teams = board.teams();
    assert_eq!(teams.of("Alex"), Some("red"));
    let (_, red) = teams.all().find(|(name, _)| *name == "red").unwrap();
    assert_eq!(red.title.to_plain(), "Red team");
    assert_eq!(red.prefix.to_plain(), "[R] ");
    assert_eq!(red.color, "red");
    assert!(!red.friendly_fire);
    assert!(red.rules.see_invisible);
    assert_eq!(red.rules.name_tags, Who::OwnTeam);
    assert_eq!(red.rules.collision, Who::OwnTeam);
    assert_eq!(red.death_messages, Who::Nobody);
    let (_, plain) = teams.all().find(|(name, _)| *name == "plain").unwrap();
    assert!(plain.friendly_fire);
    assert_eq!(
        plain.rules,
        TeamRules {
            see_invisible: true,
            ..TeamRules::default()
        }
    );

    let mut changed = red.clone();
    changed.color = String::new();
    changed.friendly_fire = true;
    changed.suffix = Text::plain("!");
    changed.rules.name_tags = Who::Nobody;
    changed.rules.collision = Who::OtherTeams;
    changed.rules.see_invisible = false;
    changed.death_messages = Who::OtherTeams;
    for change in [
        TeamChange::Set("red".to_owned(), Box::new(changed.clone())),
        TeamChange::DeathMessages("red".to_owned(), changed.death_messages),
        TeamChange::Remove("plain".to_owned()),
        TeamChange::Leave("Sam".to_owned()),
    ] {
        board.apply(ScoreChange::Team(change)).unwrap();
    }
    store.save(&board).unwrap();

    let again = store.load().unwrap().unwrap();
    let teams: Vec<_> = again.teams().all().collect();
    assert_eq!(teams, [(&"red".to_owned(), &changed)]);
    assert_eq!(again.teams().of("Alex"), Some("red"));
    assert_eq!(again.teams().of("Sam"), None);
}

#[test]
fn a_team_over_the_limits_refuses_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let store = AnvilScoreboard {
        folder: dir.path().into(),
    };
    let team = compound(&[("Name", string("two words"))]);
    let values = vec![("Teams", list(vec![team]).unwrap())];
    write_data(&store.path(), 1, values).unwrap();
    assert!(store.load().is_err());
}
