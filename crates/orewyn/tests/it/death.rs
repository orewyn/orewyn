//! A player dies and respawns: what it drops and keeps, what everyone is told, and where it
//! comes back (issue #200).

use crate::common;
use crate::common::clock::ticks_pass;
use crate::common::recipes;
use crate::drops::carried;
use crate::statistics::Screen;
use common::beds::{died, kill, player};
use common::building::{item, joined, start, world};
use common::inventory::{Player, some};
use common::status::online;
use common::worlds::{fought_until, nothing_for, others_until, seen_until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Dropped, Fought, Other, Seen, TestClient};

struct Fight {
    instance: Instance,
    ann: TestClient,
    bob: TestClient,
    /// Bob as Ann's client numbers it.
    bob_seen: i32,
}

/// Ann with a netherite sword and Bob with five diamonds, a step apart.
async fn fight(rules: &[&str]) -> Fight {
    fight_in(&world("survival", 0.5, None), rules).await
}

async fn fight_in(config: &str, rules: &[&str]) -> Fight {
    let instance = start(config, "stone").await;
    for rule in rules {
        instance.command(&format!("gamerule {rule}"));
    }
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(2.0, 63.0, 0.5).await.unwrap();
    // Ann sees Bob before she has the sword, so that neither is read past.
    let got = others_until(&mut ann, |got| player(got).is_some()).await;
    let bob_seen = player(&got).unwrap_or_else(|| panic!("Ann does not see Bob: {got:?}"));
    instance.command("give Ann netherite_sword");
    instance.command("give Bob diamond 5");
    let armed = |got: &[Seen]| held(got, "netherite_sword") == Some(1);
    seen_until(&mut ann, |_, got| armed(got)).await;
    let rich = |got: &[Seen]| carried(got) == Some(5);
    seen_until(&mut bob, |_, got| rich(got)).await;
    Fight {
        instance,
        ann,
        bob,
        bob_seen,
    }
}

pub(crate) fn spawned(got: &[Other]) -> Option<i32> {
    got.iter().find_map(|o| match o {
        Other::Spawned { id, .. } => Some(*id),
        _ => None,
    })
}

/// How many of `name` the last inventory among `got` holds.
fn held(got: &[Seen], name: &str) -> Option<i32> {
    got.iter().rev().find_map(|s| match s {
        Seen::Screen(s) if s.window == 0 => Some(s.total(item(name))),
        _ => None,
    })
}

/// Whether `got` holds the respawn and the inventory that follows it.
fn back_with_inventory(got: &[Seen]) -> bool {
    let at = got.iter().position(|s| matches!(s, Seen::Respawn { .. }));
    at.is_some_and(|at| carried(&got[at..]).is_some())
}

/// Whether `s` shows a dropped item of `name`.
fn lies(s: &Seen, name: &str) -> bool {
    matches!(s, Seen::Dropped(Dropped::Item(_, of)) if of.item == item(name))
}

impl Fight {
    /// Blows of the sword until Bob's client has what `last` looks for.
    async fn kill(&mut self, last: impl Fn(&[Fought]) -> bool) -> Vec<Fought> {
        kill(&mut self.ann, &mut self.bob, self.bob_seen, last).await
    }
}

pub(crate) fn respawned(got: &[Seen]) -> Option<(f64, f64, f64)> {
    got.iter().find_map(|s| match s {
        Seen::Respawn { position, .. } => Some(*position),
        _ => None,
    })
}

const SLAIN: &str = "death.attack.player(Bob,Ann)";

#[tokio::test]
async fn a_slain_player_drops_its_things_and_respawns_at_the_spawn_point() {
    let mut f = fight(&[]).await;
    f.bob.move_to(2.0, 63.0, 1.5).await.unwrap();
    let want = [
        Fought::Health(0.0),
        Fought::Died(SLAIN.to_owned()),
        Fought::Translated(SLAIN.to_owned()),
        Fought::ImmediateRespawn(false),
    ];
    let got = f.kill(|got| want.iter().all(|w| got.contains(w))).await;
    assert!(got.contains(&Fought::Health(0.0)), "{got:?}");
    assert!(got.contains(&Fought::Died(SLAIN.to_owned())), "{got:?}");
    assert!(
        got.contains(&Fought::Translated(SLAIN.to_owned())),
        "{got:?}"
    );
    assert!(got.contains(&Fought::ImmediateRespawn(false)), "{got:?}");

    // The others are told, see it fall, and then see the body no more.
    let fell = Fought::Fell(f.bob_seen);
    let slain = Fought::Translated(SLAIN.to_owned());
    let shown = |got: &[Fought]| got.contains(&slain) && got.contains(&fell);
    let shown = fought_until(&mut f.ann, shown).await;
    assert!(
        shown.contains(&Fought::Translated(SLAIN.to_owned())),
        "{shown:?}"
    );
    assert!(shown.contains(&Fought::Fell(f.bob_seen)), "{shown:?}");

    // As vanilla, `@e` finds no dead player and `@a` does.
    f.instance
        .command("execute as @e[name=Bob] run give Ann gold_ingot");
    f.instance
        .command("execute as @a[name=Bob] run give Ann emerald");
    // The emerald comes after what the gold would.
    let emerald = |got: &[Seen]| held(got, "emerald") == Some(1);
    let got = seen_until(&mut f.ann, |_, got| emerald(got)).await;
    assert_eq!(held(&got, "emerald"), Some(1), "{got:?}");
    assert_eq!(held(&got, "gold_ingot"), Some(0), "{got:?}");

    f.bob.respawn().await.unwrap();
    let got = seen_until(&mut f.bob, |_, got| back_with_inventory(got)).await;
    assert_eq!(respawned(&got), Some((0.5, 63.0, 0.5)), "{got:?}");
    assert_eq!(carried(&got), Some(0), "{got:?}");

    // Ann sees Bob again, and Bob can be hurt again from full health.
    let back = others_until(&mut f.ann, |got| player(got).is_some()).await;
    let bob_seen = player(&back).unwrap_or_else(|| panic!("Bob did not come back: {back:?}"));
    f.bob.move_to(2.0, 63.0, 0.5).await.unwrap();
    // The sword recovers, and the move is in.
    ticks_pass(&f.instance, 14).await;
    f.ann.attack(bob_seen).await.unwrap();
    let hurt = |got: &[Fought]| got.contains(&Fought::Health(12.0));
    let got = fought_until(&mut f.bob, hurt).await;
    assert!(got.contains(&Fought::Health(12.0)), "{got:?}");

    // Read last: asking takes what else has arrived. The death screen asks for none.
    let ann = Screen::ask(&mut f.ann).await;
    assert_eq!(ann.custom("player_kills"), Some(1));
    assert_eq!(ann.of("killed", "minecraft:entity_type", "player"), Some(1));
    let bob = Screen::ask(&mut f.bob).await;
    assert_eq!(bob.custom("deaths"), Some(1));
    assert_eq!(
        bob.of("killed_by", "minecraft:entity_type", "player"),
        Some(1)
    );
    f.instance.shutdown().await;
}

#[tokio::test]
async fn keep_inventory_immediate_respawn_and_silent_deaths_follow_the_rules() {
    let rules = [
        "keep_inventory true",
        "immediate_respawn true",
        "show_death_messages false",
    ];
    let mut f = fight(&rules).await;
    let immediate = Fought::ImmediateRespawn(true);
    let mut got = f.kill(|got| died(got) && got.contains(&immediate)).await;
    // What this says comes after anything that the death had to say.
    f.instance.command("tellraw Bob {translate:\"test.done\"}");
    let done = Fought::Translated("test.done()".to_owned());
    got.extend(fought_until(&mut f.bob, |got| got.contains(&done)).await);
    assert!(got.contains(&done), "{got:?}");
    assert!(got.contains(&Fought::ImmediateRespawn(true)), "{got:?}");
    assert!(got.contains(&Fought::Died(String::new())), "{got:?}");
    let told = |f: &Fought| matches!(f, Fought::Translated(_)) && *f != done;
    assert!(!got.iter().any(told), "{got:?}");

    f.bob.respawn().await.unwrap();
    let held_again = |got: &[Seen]| back_with_inventory(got) && got.contains(&Seen::HeldSlot(0));
    let got = seen_until(&mut f.bob, |_, got| held_again(got)).await;
    assert_eq!(respawned(&got), Some((0.5, 63.0, 0.5)), "{got:?}");
    assert_eq!(carried(&got), Some(5), "{got:?}");
    assert!(got.contains(&Seen::HeldSlot(0)), "{got:?}");
    f.instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_leaves_while_dead_comes_back_at_the_spawn_point() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = fight_in(
        &world("survival", 0.5, Some(&dir.path().join("world"))),
        &[],
    )
    .await;
    f.bob.move_to(2.0, 63.0, 1.5).await.unwrap();
    let slain = Fought::Died(SLAIN.to_owned());
    let got = f.kill(|got| got.contains(&slain)).await;
    assert!(got.contains(&Fought::Died(SLAIN.to_owned())), "{got:?}");
    drop(f.bob);
    online(&f.instance, 1).await;

    let mut bob = joined(&f.instance, "Bob").await;
    // Where Bob now is, and that it is alive, show in a blow that lands.
    let got = others_until(&mut f.ann, |got| player(got).is_some()).await;
    let id = player(&got);
    let at = got.iter().find_map(|o| match o {
        Other::Spawned {
            id: of, position, ..
        } if Some(*of) == id => Some((*of, *position)),
        _ => None,
    });
    let (bob_seen, position) = at.unwrap_or_else(|| panic!("Bob did not come back: {got:?}"));
    assert_eq!(position, (0.5, 63.0, 0.5));
    ticks_pass(&f.instance, 14).await;
    f.ann.attack(bob_seen).await.unwrap();
    let hurt = |got: &[Fought]| got.contains(&Fought::Health(12.0));
    let got = fought_until(&mut bob, hurt).await;
    assert!(got.contains(&Fought::Health(12.0)), "{got:?}");
    f.instance.shutdown().await;
}

#[tokio::test]
async fn a_death_with_a_full_crafting_grid_drops_no_result() {
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let mut f = fight_in(&config, &[]).await;
    f.instance.command("clear Bob");
    f.instance.command("give Bob oak_log");
    let mut bob = Player::new(f.bob);
    bob.until(|p| p.own.at(36) == some("oak_log", 1)).await;
    // The log goes from the hotbar into the grid, which shows four planks.
    bob.pick(36).await;
    bob.pick(1).await;
    bob.until(|p| p.own.total(item("oak_planks")) == 4).await;
    assert_eq!(bob.own.total(item("oak_planks")), 4, "{:?}", bob.own);
    f.bob = bob.client;
    f.kill(died).await;
    let log = |got: &[Seen]| got.iter().any(|s| lies(s, "oak_log"));
    let got = seen_until(&mut f.ann, |_, got| log(got)).await;
    assert!(!got.iter().any(|s| lies(s, "oak_planks")), "{got:?}");
    nothing_for(&mut f.ann, 500, |s| lies(s, "oak_planks")).await;
    f.instance.shutdown().await;
}
