//! A player uses a spawn egg on a block or on water (issue #1436), or on a mob (issue #2024).

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{
    BlockFace, DataComponent, EntityDataValue, InteractionHand,
};
use orewyn::protocol::{Nbt, TextComponent};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common::building::{HOTBAR, item, joined, mob_world, seen_until_ack, start};
use crate::common::holds::{given, until_holds};
use crate::common::mobs::shown;
use crate::common::worlds::{entity_kind, others_until, stays, until};
use crate::dispensers::data::named_bella;
use crate::saved_looks::described;

async fn arena(mode: &str) -> (Instance, TestClient) {
    let config = mob_world(mode);
    let instance = start(&config, "stone").await;
    instance.command("gamerule spawn_mobs false");
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    (instance, ann)
}

/// The ID and position of each entity of a type that appeared.
fn appeared(of: &[Other], name: &str) -> Vec<(i32, (f64, f64, f64))> {
    let wanted = entity_kind(name);
    let spawned = of.iter().filter_map(|o| match o {
        Other::Spawned {
            id, kind, position, ..
        } if *kind == wanted => Some((*id, *position)),
        _ => None,
    });
    spawned.collect()
}

/// Waits until the instance has handled all that Ann sent before: a use in the air, which
/// does nothing, is acknowledged after it.
async fn handled(ann: &mut TestClient, sequence: i32) {
    ann.use_item(InteractionHand::MainHand, (0.0, -90.0), sequence)
        .await
        .unwrap();
    seen_until_ack(ann, sequence).await;
}

/// What the client sees of others until a mob of `kind` has appeared and `done` holds.
async fn came(
    ann: &mut TestClient,
    kind: &str,
    done: impl Fn(&[Other], i32) -> bool,
) -> Vec<Other> {
    others_until(ann, |got| {
        let first = appeared(got, kind).first().map(|m| m.0);
        first.is_some_and(|id| done(got, id))
    })
    .await
}

#[tokio::test]
async fn an_egg_on_a_block_puts_its_named_mob_beside_it_and_survival_takes_the_egg() {
    let (instance, mut ann) = arena("creative").await;
    let value = TextComponent::from_nbt(Nbt::String("Bella".into())).unwrap();
    let named = vec![DataComponent::CustomName { value }];
    ann.set_creative_stack(HOTBAR, item("pig_spawn_egg"), 1, named)
        .await
        .unwrap();
    handled(&mut ann, 1).await;
    instance.command("gamemode survival Ann");
    let survival = |s: &Seen| matches!(s, Seen::GameMode(0));
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let heard = until(&mut ann, read, |got| got.iter().any(survival)).await;
    assert!(heard.iter().any(survival), "{heard:?}");
    ann.use_item_on([2, 62, 0], BlockFace::Up, 2).await.unwrap();
    let bella = |got: &[Other], id| described(got, id).iter().any(named_bella);
    let seen = came(&mut ann, "pig", bella).await;
    let pigs = appeared(&seen, "pig");
    assert_eq!(pigs.len(), 1, "{seen:#?}");
    let (id, position) = pigs[0];
    assert_eq!(position, (2.5, 63.0, 0.5));
    let data = described(&seen, id);
    assert!(data.iter().any(named_bella), "{data:?}");
    ann.use_item_on([2, 62, 0], BlockFace::Up, 3).await.unwrap();
    seen_until_ack(&mut ann, 3).await;
    // The egg is gone.
    stays(&mut ann, 1_000, |c| shown(c, "pig") == 1).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_egg_used_on_a_side_or_on_water_puts_its_mob_there() {
    let (instance, mut ann) = arena("creative").await;
    instance.command("setblock 3 63 0 stone");
    given(&instance, &mut ann, "Ann", "cow_spawn_egg").await;
    ann.use_item_on([3, 63, 0], BlockFace::West, 1)
        .await
        .unwrap();
    let seen = came(&mut ann, "cow", |_, _| true).await;
    let cows = appeared(&seen, "cow");
    assert_eq!(cows.len(), 1, "{seen:#?}");
    assert_eq!(cows[0].1, (2.5, 63.0, 0.5));
    stays(&mut ann, 1_000, |c| shown(c, "cow") == 1).await;
    instance.command("clear Ann");
    instance.command("setblock 0 63 2 water");
    given(&instance, &mut ann, "Ann", "cod_spawn_egg").await;
    ann.use_item(InteractionHand::MainHand, (0.0, 22.0), 2)
        .await
        .unwrap();
    let seen = came(&mut ann, "cod", |_, _| true).await;
    let cod = appeared(&seen, "cod");
    assert_eq!(cod.len(), 1, "{seen:#?}");
    // It swims from the tick it appears in.
    let (x, y, z) = cod[0].1;
    let near = |at: f64, spot: f64| (at - spot).abs() < 0.1;
    assert!(near(x, 0.5) && near(y, 63.0) && near(z, 2.5), "{x} {y} {z}");
    stays(&mut ann, 1_000, |c| shown(c, "cod") == 1).await;
    instance.shutdown().await;
}

/// Summons one mob of `kind` beside Ann and gives its ID.
async fn summoned(instance: &Instance, ann: &mut TestClient, kind: &str) -> i32 {
    instance.command(&format!("summon {kind} 2.5 63 0.5"));
    let seen = came(ann, kind, |_, _| true).await;
    appeared(&seen, kind)[0].0
}

/// Uses the one mob of `kind`, brought back beside Ann first, as it may have wandered off.
async fn use_on(instance: &Instance, ann: &mut TestClient, kind: &str, entity: i32) {
    instance.command(&format!("tp @e[type={kind},limit=1] 2.5 63 0.5"));
    let kind = entity_kind(kind);
    let beside = |p: (f64, f64, f64)| (p.0 - 2.5).hypot(p.2 - 0.5) < 2.0;
    until_holds(ann, |c| {
        c.entities().any(|e| e.kind == kind && beside(e.position))
    })
    .await;
    ann.use_entity(entity, InteractionHand::MainHand)
        .await
        .unwrap();
}

fn baby(seen: &[Other], id: i32) -> bool {
    let young = (16, EntityDataValue::Boolean { value: true });
    described(seen, id).contains(&young)
}

#[tokio::test]
async fn an_egg_on_a_cow_makes_a_calf_where_it_stands_and_survival_takes_the_egg() {
    let (instance, mut ann) = arena("survival").await;
    let cow = summoned(&instance, &mut ann, "cow").await;
    given(&instance, &mut ann, "Ann", "cow_spawn_egg").await;
    use_on(&instance, &mut ann, "cow", cow).await;
    let seen = came(&mut ann, "cow", baby).await;
    let calves = appeared(&seen, "cow");
    assert_eq!(calves.len(), 1, "{seen:#?}");
    let (calf, (x, y, z)) = calves[0];
    assert!(baby(&seen, calf), "{seen:#?}");
    // The cow may have taken some steps since it was put there.
    assert!(
        (x - 2.5).hypot(z - 0.5) < 3.0 && (y - 63.0).abs() < 0.1,
        "{x} {y} {z}"
    );
    // The calf is a cow too, so the mother is not fetched again.
    ann.use_entity(cow, InteractionHand::MainHand)
        .await
        .unwrap();
    handled(&mut ann, 1).await;
    // The egg is gone.
    stays(&mut ann, 1_000, |c| shown(c, "cow") == 2).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_egg_of_another_type_and_one_for_a_mob_without_babies_do_nothing() {
    let (instance, mut ann) = arena("creative").await;
    // Daylight would burn the zombie.
    instance.command("time set midnight");
    let zombie = summoned(&instance, &mut ann, "zombie").await;
    let creeper = summoned(&instance, &mut ann, "creeper").await;
    given(&instance, &mut ann, "Ann", "creeper_spawn_egg").await;
    let one_of_each = |c: &TestClient| shown(c, "creeper") == 1 && shown(c, "zombie") == 1;
    use_on(&instance, &mut ann, "creeper", creeper).await;
    handled(&mut ann, 1).await;
    stays(&mut ann, 1_000, one_of_each).await;
    use_on(&instance, &mut ann, "zombie", zombie).await;
    handled(&mut ann, 2).await;
    stays(&mut ann, 1_000, one_of_each).await;
    instance.command("clear Ann");
    given(&instance, &mut ann, "Ann", "zombie_spawn_egg").await;
    use_on(&instance, &mut ann, "zombie", zombie).await;
    let seen = came(&mut ann, "zombie", baby).await;
    let young = appeared(&seen, "zombie");
    assert_eq!(young.len(), 1, "{seen:#?}");
    assert!(baby(&seen, young[0].0), "{seen:#?}");
    stays(&mut ann, 1_000, |c| shown(c, "zombie") == 2).await;
    instance.shutdown().await;
}
