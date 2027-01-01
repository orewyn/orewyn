//! The scene of the test: two players, their cows and what is done with them.

use crate::common::clock;
use crate::common::clock::InGame;
use std::time::Duration;

use crate::common::{self, building::registry_id};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use super::{DIMENSIONS, PLAYERS, WORLDS};

/// One player and what it saw.
pub struct Viewer {
    pub client: TestClient,
    pub seen: Vec<Other>,
}

impl Viewer {
    fn cows(&self) -> Vec<i32> {
        let cow = registry_id("entity_type", "cow");
        let of = |o: &Other| match o {
            Other::Spawned { id, kind, .. } if *kind == cow => Some(*id),
            _ => None,
        };
        self.seen.iter().filter_map(of).collect()
    }

    async fn read(&mut self) {
        let got = self
            .client
            .others_in(Duration::from_millis(50))
            .await
            .unwrap();
        self.seen.extend(got);
    }

    async fn use_on(&mut self, entity: i32) {
        let hand = InteractionHand::MainHand;
        self.client.use_entity(entity, hand).await.unwrap();
    }
}

/// Reads both clients until `done` holds for both.
async fn until(viewers: &mut [Viewer; 2], what: &str, done: impl Fn(&Viewer) -> bool) {
    let deadline = clock::now() + Duration::from_mins(2);
    while !viewers.iter().all(&done) {
        assert!(
            clock::now() < deadline,
            "{what}: {:#?}",
            common::logs::lines()
        );
        for v in viewers.iter_mut() {
            v.read().await;
        }
    }
}

pub async fn idle(viewers: &mut [Viewer; 2], time: Duration) {
    let end = clock::now() + time;
    while clock::now() < end {
        for v in viewers.iter_mut() {
            v.read().await;
        }
    }
}

/// A wall to walk around, two cows to breed, one to lead, others that wander and fall, and
/// squids.
pub fn set_the_scene(instance: &Instance, (world, y): (&str, i32), player: &str) {
    let run = |line: &str| instance.command(line);
    run(&format!("scene fill {world} 4 {y} -3 4 {} 2 stone", y + 1));
    let high = y + 12;
    for (x, y, z) in [
        (2.5, y, 1.5),
        (2.5, y, -0.5),
        (-1.5, y, 1.5),
        (-2.5, high, -2.5),
    ] {
        run(&format!("scene summon {world} cow {x} {y} {z}"));
    }
    for n in 0..6 {
        run(&format!(
            "scene summon {world} pig {}.5 {y} -5.5",
            n * 2 - 6
        ));
        run(&format!(
            "scene summon {world} sheep {}.5 {y} 6.5",
            n * 2 - 6
        ));
    }
    // A pool of squids: each stroke is told as it is chosen, so many in one tick show their order.
    run(&format!("scene fill {world} -7 {y} 8 0 {} 14 stone", y + 3));
    run(&format!(
        "scene fill {world} -6 {y} 9 -1 {} 13 water",
        y + 3
    ));
    for n in 0..16 {
        run(&format!(
            "scene summon {world} squid {}.5 {} {}.5",
            n % 4 - 5,
            y + 1,
            n / 4 + 9
        ));
    }
    run(&format!("scene give {player} 16 wheat"));
    run(&format!("scene give {player} 1 lead"));
}

/// Feeds two cows of each player until both have a calf. A cow that walked out of reach takes
/// the next handful; one that is in love takes none.
async fn breed(viewers: &mut [Viewer; 2]) {
    let deadline = clock::now() + Duration::from_mins(2);
    while !viewers.iter().all(|v| v.cows().len() >= 5) {
        assert!(
            clock::now() < deadline,
            "a calf: {:#?}",
            common::logs::lines()
        );
        for v in viewers.iter_mut().filter(|v| v.cows().len() < 5) {
            let cows = v.cows();
            v.use_on(cows[0]).await;
            v.use_on(cows[1]).await;
        }
        idle(viewers, Duration::from_secs(2)).await;
    }
}

/// Feeds two cows, leads a third, hits it and walks behind the wall.
pub async fn play(instance: &Instance, viewers: &mut [Viewer; 2]) {
    until(viewers, "four cows", |v| v.cows().len() >= 4).await;
    breed(viewers).await;
    for v in viewers.iter_mut() {
        v.client.select_slot(1).await.unwrap();
        let led = v.cows()[2];
        v.use_on(led).await;
    }
    until(viewers, "a leash", |v| {
        let led = v.cows()[2];
        v.seen
            .iter()
            .any(|o| matches!(o, Other::Linked { source, dest } if *source == led && *dest != 0))
    })
    .await;
    for v in viewers.iter_mut() {
        let led = v.cows()[2];
        v.client.attack(led).await.unwrap();
        v.client.select_slot(0).await.unwrap();
    }
    until(viewers, "a hurt cow", |v| {
        let led = v.cows()[2];
        v.seen.contains(&Other::Damaged(led))
    })
    .await;
    // Behind the wall: the led cow and those that want wheat find their way around it.
    for ((world, (_, y)), player) in WORLDS.into_iter().zip(DIMENSIONS).zip(PLAYERS) {
        instance.command(&format!("scene teleport {world} {player} 7.5 {y} 0.5"));
    }
}
