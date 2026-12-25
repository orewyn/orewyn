//! A proxy shows the players of all its game instances in one player list
//! ([ADR i1135](../../../../docs/adr/i1135-one-player-list-for-a-proxy.md)).

#![allow(clippy::unwrap_used, reason = "tests")]

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::time::Duration;

use orewyn::tools::testclient::{Other, Seen, TestClient};

use super::messages::cluster_of;
use super::play::join;
use super::switch::ask;
use crate::common;
use common::clients::only;
use common::lists::{Lists, offline};

/// The player list of one client, kept up to date.
struct List {
    /// Whose it is: the client has this entry from its join.
    own: &'static str,
    shown: BTreeSet<String>,
    names: Vec<(uuid::Uuid, String)>,
}

impl List {
    fn of(own: &'static str) -> Self {
        Self {
            own,
            shown: names(&[own]),
            names: Vec::new(),
        }
    }

    /// Reads what the client is told for a while.
    async fn watch(&mut self, client: &mut TestClient) -> &BTreeSet<String> {
        let all = client.others_for(Duration::from_secs(3)).await.unwrap();
        for seen in all {
            match seen {
                Other::Listed { uuid, name, .. } => {
                    if let Some(name) = name {
                        self.names.retain(|(known, _)| *known != uuid);
                        self.names.push((uuid, name));
                    }
                    let known = self.names.iter().find(|(known, _)| *known == uuid);
                    // An update without a profile is of the client's own entry.
                    let name = known.map_or(self.own, |(_, name)| name.as_str());
                    self.shown.insert(name.to_owned());
                }
                Other::Unlisted(gone) => {
                    let named = self.names.iter().filter(|(uuid, _)| gone.contains(uuid));
                    for (_, name) in named {
                        self.shown.remove(name);
                    }
                }
                _ => {}
            }
        }
        &self.shown
    }
}

fn names(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|&n| n.to_owned()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proxy_lists_the_players_of_all_its_game_instances() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("player-list");
    let package = only("test:hide", "");
    let mut toggles = String::new();
    for (id, on) in &package.toggles {
        write!(toggles, ", {id:?} = {{ enabled = {on} }}").unwrap();
    }
    let plugins = format!(
        "plugins = {{ dir = {:?}, cache-dir = \"\", approve-all-permissions = true{toggles} }}\n",
        package.path.display().to_string()
    );
    let extra = offline(&ops, &plugins);
    let (games, proxy) = cluster_of(dir.path(), &[&extra, &extra]).await;
    let both = names(&["Ann", "Bob"]);
    let (mut bobs, mut anns) = (List::of("Bob"), List::of("Ann"));
    let mut bob = join(proxy.local_addr(), "Bob").await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert_eq!(bobs.watch(&mut bob).await, &both);

    // Another instance: each still lists the other, and the client that
    // was reconfigured starts with an empty list.
    let moved = |seen: &Seen| *seen == Seen::Reconfigure;
    ask(&mut ann, "instance game-2", moved).await;
    // Not `wait_for_chunks`, which would drop the player list's packets.
    ann.reconfigure().await.unwrap();
    assert_eq!(anns.watch(&mut ann).await, &both);
    assert_eq!(bobs.watch(&mut bob).await, &both);

    // A plugin of one instance unlists a player for everyone, also on the other.
    ann.command("vis vanish").await.unwrap();
    assert_eq!(bobs.watch(&mut bob).await, &names(&["Bob"]));
    ann.command("vis back").await.unwrap();
    assert_eq!(bobs.watch(&mut bob).await, &both);

    drop(ann);
    assert_eq!(bobs.watch(&mut bob).await, &names(&["Bob"]));

    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}
