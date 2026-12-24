use super::*;

fn fake(state: u32) -> Fake {
    Fake { state, sign: None }
}

/// What the client is told, as if its queue took it.
fn told(fakes: &mut Fakes, viewer: EntityId) -> FakeBlocks {
    let news = fakes.news(viewer);
    fakes.untold.remove(&viewer);
    news
}

#[test]
fn the_last_plugin_shows_until_it_takes_its_fake_away() {
    let (viewer, at) = (EntityId(1), [1, 2, 3]);
    let mut fakes = Fakes::default();
    fakes.apply(viewer, "a", FakeChange::Set(vec![(at, fake(1))]));
    fakes.apply(viewer, "b", FakeChange::Set(vec![(at, fake(2))]));
    fakes.apply(viewer, "b", FakeChange::ClearAll);
    assert_eq!(told(&mut fakes, viewer).shown, [(at, fake(1))]);
    fakes.apply(viewer, "a", FakeChange::Clear(vec![at, [0, 0, 0]]));
    assert_eq!(told(&mut fakes, viewer).cleared, [at]);
    assert!(fakes.players.is_empty());
}

#[test]
fn what_a_client_was_not_told_is_kept() {
    let (viewer, at) = (EntityId(1), [1, 2, 3]);
    let mut fakes = Fakes::default();
    fakes.apply(viewer, "a", FakeChange::Set(vec![(at, fake(1))]));
    fakes.apply(viewer, "a", FakeChange::ClearAll);
    assert_eq!(fakes.news(viewer).cleared, [at]);
    assert_eq!(fakes.news(viewer).cleared, [at]);
}

#[test]
fn a_player_is_shown_a_bounded_number_of_positions() {
    let viewer = EntityId(1);
    let mut fakes = Fakes::default();
    let limit = i32::try_from(MAX_PER_PLAYER).unwrap();
    let many = (0..=limit).map(|x| ([x, 0, 0], fake(1))).collect();
    fakes.apply(viewer, "a", FakeChange::Set(many));
    assert_eq!(told(&mut fakes, viewer).shown.len(), MAX_PER_PLAYER);
}
