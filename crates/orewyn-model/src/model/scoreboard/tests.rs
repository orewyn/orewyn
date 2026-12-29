use super::*;
use crate::model::board::TeamRules;
use crate::model::selector::Range;

fn objective(trigger: bool) -> Objective {
    Objective {
        title: Text::plain("Kills"),
        hearts: false,
        trigger,
    }
}

fn board(trigger: bool) -> Scoreboard {
    let mut board = Scoreboard::default();
    let added = board.apply(ScoreChange::SetObjective(
        "kills".into(),
        objective(trigger),
    ));
    assert_eq!(added, Ok(Vec::new()));
    board
}

fn score(value: i32, add: bool) -> ScoreChange {
    ScoreChange::Score {
        holder: "Ann".into(),
        objective: "kills".into(),
        value,
        add,
    }
}

#[test]
fn a_client_is_told_only_of_what_a_slot_shows() {
    let mut board = board(false);
    assert_eq!(board.apply(score(2, false)), Ok(Vec::new()));
    let shown = board.apply(ScoreChange::Display(Slot::SIDEBAR, Some("kills".into())));
    assert_eq!(shown.as_ref().map(Vec::len), Ok(3));
    assert_eq!(shown, Ok(board.snapshot()));
    let added = board.apply(score(3, true));
    let five = ScoreboardUpdate::Score {
        holder: "Ann".into(),
        objective: "kills".into(),
        value: Some(5),
    };
    assert_eq!(added, Ok(vec![five]));
    let hidden = board.apply(ScoreChange::Display(Slot::SIDEBAR, None));
    let end = vec![
        ScoreboardUpdate::Display(Slot::SIDEBAR, None),
        ScoreboardUpdate::Remove("kills".into()),
    ];
    assert_eq!(hidden, Ok(end));
}

#[test]
fn a_trigger_is_used_once_for_each_time_it_is_enabled() {
    let take = || ScoreChange::TakeTrigger {
        holder: "Ann".into(),
        objective: "kills".into(),
        value: 1,
        add: true,
    };
    let mut board = board(true);
    assert!(board.apply(take()).is_err());
    let enable = ScoreChange::SetTrigger {
        holder: "Ann".into(),
        objective: "kills".into(),
        enabled: true,
    };
    assert!(board.apply(enable).is_ok());
    assert!(board.apply(take()).is_ok());
    assert!(board.apply(take()).is_err());
    assert_eq!(board.score("Ann", "kills").map(|s| s.value), Some(1));
}

#[test]
fn selector_ranges_need_every_score_and_removal_ends_them() {
    let mut board = board(false);
    let ranges = |min, max| vec![("kills".to_owned(), Range { min, max })];
    assert!(!board.matches("Ann", &ranges(None, Some(9.0))));
    assert!(board.apply(score(4, false)).is_ok());
    assert!(board.matches("Ann", &ranges(Some(4.0), Some(4.0))));
    assert!(!board.matches("Ann", &ranges(Some(5.0), None)));
    assert!(
        board
            .apply(ScoreChange::RemoveObjective("kills".into()))
            .is_ok()
    );
    assert!(!board.matches("Ann", &ranges(None, Some(9.0))));
    assert!(board.apply(score(1, false)).is_err());
}

#[test]
fn names_of_slots_and_objectives() {
    assert_eq!(Slot::parse("sidebar.team.black").map(Slot::number), Ok(3));
    assert_eq!(Slot::parse("sidebar.team.white").map(Slot::number), Ok(18));
    assert!(Slot::parse("sidebar.team.pink").is_err());
    for bad in ["", "two words", "orewyn_list"] {
        assert!(objective_name(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_holder_is_on_one_team_and_leaves_it_with_the_team() {
    let team = Box::new(Team {
        title: Text::plain("Red"),
        prefix: Text::plain(""),
        suffix: Text::plain(""),
        color: "red".into(),
        friendly_fire: false,
        rules: TeamRules::default(),
    });
    let mut board = Scoreboard::default();
    let set = |name: &str| ScoreChange::Team(TeamChange::Set(name.into(), team.clone()));
    let join = |name: &str| {
        ScoreChange::Team(TeamChange::Join {
            team: name.into(),
            holder: "Ann".into(),
        })
    };
    assert!(board.apply(join("red")).is_err());
    board.apply(set("red")).unwrap();
    board.apply(set("blue")).unwrap();
    board.apply(join("red")).unwrap();
    assert!(board.teams().spares("Ann", "Ann"));
    let moved = board.apply(join("blue")).unwrap();
    assert_eq!(
        moved,
        [
            ScoreboardUpdate::Team(TeamUpdate::Leave("red".into(), "Ann".into())),
            ScoreboardUpdate::Team(TeamUpdate::Join("blue".into(), vec!["Ann".into()])),
        ]
    );
    let gone = ScoreChange::Team(TeamChange::Remove("blue".into()));
    board.apply(gone).unwrap();
    assert_eq!(board.teams().of("Ann"), None);
}
