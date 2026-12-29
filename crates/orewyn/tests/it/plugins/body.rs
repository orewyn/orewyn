//! `host:players/state` and `host:players/change`: a plugin reads and changes a
//! player's health, food, experience, effects, attributes and velocity
//! (ADR-0340).

use crate::common::clock::{InGame, hurry};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, Fought, Seen, TestClient};

use crate::common;
use common::movement::{PATIENCE, teleport, walk};
use common::plugins::{self, Dir};
use common::worlds::{join, seen};

mod values;

const WINDOW: Duration = Duration::from_millis(700);

const SURVIVAL: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    [worlds]\ndefault = \"orewyn:world\"\nview-distance = 2\n\
    [worlds.\"orewyn:world\"]\nspawn = [0.5, 64.0, 0.5]\ngame-mode = \"survival\"\n\
    physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\n";

async fn start() -> (Instance, Dir, TestClient) {
    let dir = plugins::package_of("orewyn_test_vitals");
    // `op` writes this file; without the key it lands in the crate's folder.
    let ops = dir.path.join("ops.json").display().to_string();
    let settings = format!("ops-file = {ops:?}\n{SURVIVAL}");
    let instance = plugins::start(&dir, &settings).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert!(ann.wait_for_chunks(25, PATIENCE).await.unwrap());
    seen(&mut ann, 500).await;
    (instance, dir, ann)
}

/// Runs `/body what` and returns what the client was shown of effects.
async fn body(ann: &mut TestClient, what: &str) -> Vec<Effected> {
    ann.command(&format!("body {what}")).await.unwrap();
    ann.effected_in(WINDOW).await.unwrap()
}

/// The reply to `/body what`.
async fn ask(ann: &mut TestClient, what: &str) -> String {
    ann.command(&format!("body {what}")).await.unwrap();
    let got = seen(ann, 700).await;
    let said = got.iter().find_map(|s| match s {
        Seen::Message(m) => Some(m.clone()),
        _ => None,
    });
    said.unwrap_or_else(|| panic!("no reply to {what}: {got:?}"))
}

fn count(got: &[Effected], wanted: impl Fn(&Effected) -> bool) -> usize {
    got.iter().filter(|e| wanted(e)).count()
}

#[tokio::test]
async fn a_plugin_sets_health_food_and_experience() {
    hurry();
    let (instance, _dir, mut ann) = start().await;
    // An operator is not kicked for spam: the spam count decays in real time, and these
    // commands come faster than that on the tests' clock.
    instance.command("op Ann");
    seen(&mut ann, 500).await;

    let got = body(&mut ann, "hurt").await;
    assert!(got.contains(&Effected::Health(5.0)), "{got:?}");
    let report = ask(&mut ann, "report").await;
    assert!(
        report.starts_with("health 5/20 food 6 saturation 0 level 0"),
        "{report}"
    );

    let got = body(&mut ann, "mend").await;
    assert!(got.contains(&Effected::Health(20.0)), "{got:?}");
    let report = ask(&mut ann, "report").await;
    assert!(
        report.starts_with("health 20/20 food 20 saturation 7 "),
        "{report}"
    );

    ann.command("body levels").await.unwrap();
    let got = seen(&mut ann, 700).await;
    assert!(
        got.iter().any(|s| matches!(
            s,
            Seen::Experience {
                level: 5,
                total: 2,
                ..
            }
        )),
        "{got:?}"
    );
    let report = ask(&mut ann, "report").await;
    assert!(report.contains("level 5 progress 0.6176"), "{report}");

    for (what, left) in [
        ("add", "level 9 progress 0.6176"),
        ("take", "level 9 progress 0.537647 total 0 "),
        ("spend", "level 0 progress 0 total 0 "),
    ] {
        ann.command(&format!("body {what}")).await.unwrap();
        seen(&mut ann, 700).await;
        let report = ask(&mut ann, "report").await;
        assert!(report.contains(left), "{what}: {report}");
    }

    let refused = ask(&mut ann, "refused").await;
    for reason in [
        "`health=-1` cannot be set",
        "`food=21` cannot be set",
        "`progress=1` cannot be set",
        "no effect `flying`",
        "a duration is at least 1 tick",
        "`wings` is no attribute",
        "`gravity` is from -1 to 1",
        "`0 4 0` is not `x y z`",
        "a modifier ID is `namespace:path`",
        "an amount is finite",
    ] {
        assert!(refused.contains(reason), "{reason}: {refused}");
    }
}

#[tokio::test]
async fn a_plugin_gives_effects_and_changes_attributes_that_outlast_a_death() {
    hurry();
    let (_instance, _dir, mut ann) = start().await;

    let got = body(&mut ann, "boost").await;
    let started = count(&got, |e| matches!(e, Effected::Started { .. }));
    assert_eq!(started, 2, "{got:?}");
    let speed = got.iter().any(|e| {
        matches!(e, Effected::Attribute { amounts, .. }
            if amounts.iter().any(|a| (a - 0.4).abs() < 1e-6))
    });
    assert!(speed, "{got:?}");
    let report = ask(&mut ann, "report").await;
    assert!(
        // Food may already have healed some of the new maximum.
        report.contains("/30 ") && report.contains("effects [speed 1,night_vision 0] speed 0.25"),
        "{report}"
    );

    let got = body(&mut ann, "calm").await;
    let ended = count(&got, |e| matches!(e, Effected::Ended(_)));
    assert_eq!(ended, 2, "{got:?}");
    let report = ask(&mut ann, "report").await;
    assert!(
        report.contains("health 20/20 ") && report.contains("effects [] speed 0.1"),
        "{report}"
    );

    body(&mut ann, "boost").await;
    ann.command("body kill").await.unwrap();
    let fought = ann.fought_in(WINDOW).await.unwrap();
    assert!(
        fought.iter().any(|f| matches!(f, Fought::Died(_))),
        "{fought:?}"
    );
    ann.respawn().await.unwrap();
    let got = seen(&mut ann, 1500).await;
    assert!(
        got.iter().any(|s| matches!(s, Seen::Attributes(_))),
        "{got:?}"
    );
    let report = ask(&mut ann, "report").await;
    assert!(
        report.contains("health 30/30 ") && report.contains("effects [] speed 0.25"),
        "{report}"
    );
}

#[tokio::test]
async fn a_plugin_adds_reads_and_removes_attribute_modifiers() {
    hurry();
    let (_instance, _dir, mut ann) = start().await;

    let got = body(&mut ann, "modify").await;
    // The client is told the amounts: 0.1 added and 1 of the total.
    let told = got.iter().any(|e| {
        matches!(e, Effected::Attribute { amounts, .. }
            if amounts.len() == 2 && (amounts[0] - 0.1).abs() < 1e-6)
    });
    assert!(told, "{got:?}");
    let report = ask(&mut ann, "modifiers").await;
    assert!(
        report.starts_with("max 30 speed 0.1")
            && report.ends_with("[test:more 0.1 AddValue, test:twice 1 AddMultipliedTotal]"),
        "{report}"
    );

    body(&mut ann, "unmodify").await;
    let report = ask(&mut ann, "modifiers").await;
    assert!(
        report.starts_with("max 20 speed 0.1") && report.ends_with("[]"),
        "{report}"
    );
}

#[tokio::test]
async fn a_launch_is_heard_as_a_push_before_the_next_move() {
    hurry();
    let (_instance, _dir, mut ann) = start().await;
    let said = async |ann: &mut TestClient| -> Vec<String> {
        let got = seen(ann, 700).await.into_iter();
        got.filter_map(|s| match s {
            Seen::Message(m) if m.starts_with("push ") || m == "move" => Some(m),
            _ => None,
        })
        .collect()
    };

    ann.command("body launch").await.unwrap();
    assert_eq!(said(&mut ann).await, ["push set 0.50 1.50 0.00"]);
    ann.move_to(0.95, 65.5, 0.5).await.unwrap();
    assert_eq!(said(&mut ann).await, ["move"]);
}

#[tokio::test]
async fn a_launch_is_not_set_back() {
    hurry();
    let (_instance, _dir, mut ann) = start().await;

    ann.command("body launch").await.unwrap();
    let fought = ann.fought_in(WINDOW).await.unwrap();
    let pushed = fought.iter().any(|f| {
        matches!(f, Fought::Velocity { velocity: (x, y, _), .. }
            if (x - 0.5).abs() < 0.01 && (y - 1.5).abs() < 0.01)
    });
    assert!(pushed, "{fought:?}");

    // The arc that the client flies with that velocity.
    let (mut at, mut up) = ([0.5, 64.0, 0.5], 1.5);
    let mut path = Vec::new();
    for _ in 0..8 {
        at = [at[0] + 0.45, at[1] + up, at[2]];
        up = (up - 0.08) * 0.98;
        path.push(at);
    }
    let got = walk(&mut ann, &path).await;
    assert!(!got.iter().any(teleport), "{got:?}");
}
