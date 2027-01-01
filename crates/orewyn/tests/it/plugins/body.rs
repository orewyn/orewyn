//! `host:players/state` and `host:players/change`: a plugin reads and changes a
//! player's health, food, experience, effects, attributes and velocity
//! (ADR-0340).

use crate::common::clock::hurry;
use crate::common::scene;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, Fought, Seen, TestClient};

use crate::common;
use common::answers::{command_seen, seen_until};
use common::fights::effects_until;
use common::movement::PATIENCE;
use common::plugins::{self, Dir};
use common::worlds::{fought_until, join, round_trip};

mod push;
mod values;

const SURVIVAL: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    [worlds]\ndefault = \"orewyn:world\"\nview-distance = 2\n\
    [worlds.\"orewyn:world\"]\nspawn = [0.5, 64.0, 0.5]\ngame-mode = \"survival\"\n\
    physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\n";

async fn start() -> (Instance, Dir, TestClient) {
    let dir = scene::add(plugins::package_of("orewyn_test_vitals"));
    // `op` writes this file; without the key it lands in the crate's folder.
    let ops = dir.path.join("ops.json").display().to_string();
    let settings = format!("ops-file = {ops:?}\n{SURVIVAL}");
    let instance = plugins::start(&dir, &settings).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert!(ann.wait_for_chunks(25, PATIENCE).await.unwrap());
    // What the join brought is read, so that no test takes it for the answer to a command.
    round_trip(&mut ann, "Ann").await;
    (instance, dir, ann)
}

/// Runs `/body what` and returns what the client was shown of effects, until `done` holds.
async fn body(
    ann: &mut TestClient,
    what: &str,
    done: impl Fn(&[Effected]) -> bool,
) -> Vec<Effected> {
    ann.command(&format!("body {what}")).await.unwrap();
    effects_until(ann, done).await
}

/// Runs `/body what` and waits until the plugin says that it has done it.
async fn done(ann: &mut TestClient, what: &str) {
    ann.command(&format!("body {what}")).await.unwrap();
    let said = Seen::Message(format!("done {what}"));
    seen_until(ann, |got| got.contains(&said)).await;
}

/// The reply to `/body what`, which is not what [`body`] left unread of an earlier command.
async fn ask(ann: &mut TestClient, what: &str) -> String {
    ann.command(&format!("body {what}")).await.unwrap();
    let reply = |s: &Seen| match s {
        Seen::Message(m) if !m.starts_with("done ") => Some(m.clone()),
        _ => None,
    };
    let got = seen_until(ann, |got| got.iter().any(|s| reply(s).is_some())).await;
    got.iter().find_map(reply).expect("a reply")
}

/// The attribute that the speed effect of `/body boost` changes.
fn faster(e: &Effected) -> bool {
    matches!(e, Effected::Attribute { amounts, .. }
        if amounts.iter().any(|a| (a - 0.4).abs() < 1e-6))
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
    command_seen(&instance, &mut ann, "op Ann").await;

    let health = |wanted| move |got: &[Effected]| got.contains(&Effected::Health(wanted));
    let got = body(&mut ann, "hurt", health(5.0)).await;
    assert!(got.contains(&Effected::Health(5.0)), "{got:?}");
    let report = ask(&mut ann, "report").await;
    assert!(
        report.starts_with("health 5/20 food 6 saturation 0 level 0"),
        "{report}"
    );

    let got = body(&mut ann, "mend", health(20.0)).await;
    assert!(got.contains(&Effected::Health(20.0)), "{got:?}");
    let report = ask(&mut ann, "report").await;
    assert!(
        report.starts_with("health 20/20 food 20 saturation 7 "),
        "{report}"
    );

    ann.command("body levels").await.unwrap();
    let level = |s: &Seen| {
        matches!(
            s,
            Seen::Experience {
                level: 5,
                total: 2,
                ..
            }
        )
    };
    let got = seen_until(&mut ann, |got| got.iter().any(level)).await;
    assert!(got.iter().any(level), "{got:?}");
    let report = ask(&mut ann, "report").await;
    assert!(report.contains("level 5 progress 0.6176"), "{report}");

    for (what, left) in [
        ("add", "level 9 progress 0.6176"),
        ("take", "level 9 progress 0.537647 total 0 "),
        ("spend", "level 0 progress 0 total 0 "),
    ] {
        done(&mut ann, what).await;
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

    let boosted = |got: &[Effected]| {
        count(got, |e| matches!(e, Effected::Started { .. })) >= 2 && got.iter().any(faster)
    };
    let got = body(&mut ann, "boost", boosted).await;
    let started = count(&got, |e| matches!(e, Effected::Started { .. }));
    assert_eq!(started, 2, "{got:?}");
    assert!(got.iter().any(faster), "{got:?}");
    let report = ask(&mut ann, "report").await;
    assert!(
        // Food may already have healed some of the new maximum.
        report.contains("/30 ") && report.contains("effects [speed 1,night_vision 0] speed 0.25"),
        "{report}"
    );

    let calmed = |got: &[Effected]| count(got, |e| matches!(e, Effected::Ended(_))) >= 2;
    let got = body(&mut ann, "calm", calmed).await;
    let ended = count(&got, |e| matches!(e, Effected::Ended(_)));
    assert_eq!(ended, 2, "{got:?}");
    let report = ask(&mut ann, "report").await;
    assert!(
        report.contains("health 20/20 ") && report.contains("effects [] speed 0.1"),
        "{report}"
    );

    body(&mut ann, "boost", boosted).await;
    ann.command("body kill").await.unwrap();
    let died = |f: &Fought| matches!(f, Fought::Died(_));
    let fought = fought_until(&mut ann, |got| got.iter().any(died)).await;
    assert!(fought.iter().any(died), "{fought:?}");
    ann.respawn().await.unwrap();
    let attributes = |s: &Seen| matches!(s, Seen::Attributes(_));
    let got = seen_until(&mut ann, |got| got.iter().any(attributes)).await;
    assert!(got.iter().any(attributes), "{got:?}");
    let report = ask(&mut ann, "report").await;
    assert!(
        report.contains("health 30/30 ") && report.contains("effects [] speed 0.25"),
        "{report}"
    );
}

#[tokio::test]
async fn a_plugin_adds_reads_and_removes_attribute_modifiers() {
    let (_instance, _dir, mut ann) = start().await;

    // The client is told the amounts: 0.1 added and 1 of the total.
    let both = |e: &Effected| {
        matches!(e, Effected::Attribute { amounts, .. }
            if amounts.len() == 2 && (amounts[0] - 0.1).abs() < 1e-6)
    };
    let got = body(&mut ann, "modify", |got| got.iter().any(both)).await;
    assert!(got.iter().any(both), "{got:?}");
    let report = ask(&mut ann, "modifiers").await;
    assert!(
        report.starts_with("max 30 speed 0.1")
            && report.ends_with("[test:more 0.1 AddValue, test:twice 1 AddMultipliedTotal]"),
        "{report}"
    );

    done(&mut ann, "unmodify").await;
    let report = ask(&mut ann, "modifiers").await;
    assert!(
        report.starts_with("max 20 speed 0.1") && report.ends_with("[]"),
        "{report}"
    );
}
