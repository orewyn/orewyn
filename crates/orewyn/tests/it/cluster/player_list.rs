//! A proxy shows the players of all its game instances in one player list
//! ([ADR-0470](../../../../docs/adr/ADR-0470-one-player-list-for-a-proxy.md)).

use crate::common::clock::hurry;
use std::collections::BTreeSet;
use std::fmt::Write as _;

use orewyn::tools::testclient::{Other, Seen, TestClient};

use super::messages::cluster_with;
use super::play::join;
use super::switch::ask;
use crate::common::clients::only;
use crate::common::lists::{Lists, offline};
use crate::common::worlds::others_until;

/// The player list of one client, kept up to date.
#[derive(Clone)]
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

    /// Reads until the client lists just `wanted`.
    async fn until(&mut self, client: &mut TestClient, wanted: &BTreeSet<String>) {
        let done = |got: &[Other]| self.after(got).shown == *wanted;
        let got = others_until(client, done).await;
        *self = self.after(&got);
        assert_eq!(&self.shown, wanted, "{got:?}");
    }

    /// As [`Self::until`], but first waits for a new entry of `name`, which is listed
    /// already: the client is told of them again once they are on another instance.
    async fn until_again(
        &mut self,
        client: &mut TestClient,
        name: &str,
        wanted: &BTreeSet<String>,
    ) {
        let known = self.names.iter().find(|(_, known)| known == name);
        let id = known.expect("they were listed").0;
        let again = |o: &Other| matches!(o, Other::Listed { uuid, .. } if *uuid == id);
        let done = |got: &[Other]| got.iter().any(again) && self.after(got).shown == *wanted;
        let got = others_until(client, done).await;
        assert!(got.iter().any(again), "{got:?}");
        *self = self.after(&got);
        assert_eq!(&self.shown, wanted, "{got:?}");
    }

    /// The list once the client is told `all`.
    fn after(&self, all: &[Other]) -> Self {
        let mut list = self.clone();
        for seen in all.iter().cloned() {
            match seen {
                Other::Listed { uuid, name, .. } => {
                    if let Some(name) = name {
                        list.names.retain(|(known, _)| *known != uuid);
                        list.names.push((uuid, name));
                    }
                    let known = list.names.iter().find(|(known, _)| *known == uuid);
                    // An update without a profile is of the client's own entry.
                    let name = known.map_or(list.own, |(_, name)| name.as_str());
                    list.shown.insert(name.to_owned());
                }
                Other::Unlisted(gone) => {
                    let named = list.names.iter().filter(|(uuid, _)| gone.contains(uuid));
                    for (_, name) in named {
                        list.shown.remove(name);
                    }
                }
                _ => {}
            }
        }
        list
    }
}

fn names(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|&n| n.to_owned()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proxy_lists_the_players_of_all_its_game_instances() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("player-list");
    let package = only("test:hide");
    let mut toggles = String::new();
    for (id, on) in &package.toggles {
        write!(toggles, ", {id:?} = {{ enabled = {on} }}").unwrap();
    }
    let plugins = format!(
        "plugins = {{ dir = {:?}, cache-dir = \"\", approve-all-permissions = true{toggles} }}\n",
        package.path.display().to_string()
    );
    let extra = offline(&ops, &plugins);
    let (games, proxy) = cluster_with(dir.path(), &[&extra, &extra], &ops.toml()).await;
    let both = names(&["Ann", "Bob"]);
    let (mut bobs, mut anns) = (List::of("Bob"), List::of("Ann"));
    let mut bob = join(proxy.local_addr(), "Bob").await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    bobs.until(&mut bob, &both).await;

    // Another instance: each still lists the other, and the client that
    // was reconfigured starts with an empty list.
    let moved = |seen: &Seen| *seen == Seen::Reconfigure;
    ask(&mut ann, "instance game-2", moved).await;
    // Not `wait_for_chunks`, which would drop the player list's packets.
    ann.reconfigure().await.unwrap();
    anns.until(&mut ann, &both).await;
    bobs.until_again(&mut bob, "Ann", &both).await;

    // A plugin of one instance unlists a player for everyone, also on the other.
    ann.command("vis vanish").await.unwrap();
    bobs.until(&mut bob, &names(&["Bob"])).await;
    ann.command("vis back").await.unwrap();
    bobs.until(&mut bob, &both).await;

    drop(ann);
    bobs.until(&mut bob, &names(&["Bob"])).await;

    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}
