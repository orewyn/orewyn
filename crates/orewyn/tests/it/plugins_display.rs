//! `host:display`: a plugin shows a player a styled message, an action bar,
//! a title, a boss bar, the sidebar, a team and particles (milestone 0.0.11).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, seen};
use orewyn::tools::testclient::Seen;

#[tokio::test]
async fn a_plugin_shows_a_styled_message_an_action_bar_and_a_title() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:display", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        assert_eq!(
            seen(&mut ann, 1000).await,
            [
                Seen::Message("[gold]*Hi* there".into()),
                Seen::ActionBar("3 online".into()),
                Seen::Title {
                    title: "[gold]Welcome".into(),
                    subtitle: "to the lobby".into(),
                    times: (5, 40, 5),
                },
            ],
            "at scope {scope:?}"
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_shows_changes_and_removes_a_boss_bar() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:bossbar", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        assert_eq!(
            seen(&mut ann, 1500).await,
            [
                Seen::BossBar {
                    name: "Round 1".into(),
                    progress: 0.5,
                    color: "Red".into(),
                },
                Seen::BossBarName("Round 2".into()),
                Seen::BossBarProgress(0.25),
                Seen::BossBarRemoved,
            ],
            "at scope {scope:?}"
        );
        instance.shutdown().await;
    }
}

/// Blanks the client's team name after checking that it is the plugin's
/// `red` team: the host puts the plugin's hash before it.
fn team_named_red(s: Seen) -> Seen {
    let check = |n: &str| assert!(n.ends_with("_red") && n.len() == 12, "team {n}");
    match s {
        Seen::Team {
            name,
            prefix,
            suffix,
            color,
            members,
        } => {
            check(&name);
            Seen::Team {
                name: String::new(),
                prefix,
                suffix,
                color,
                members,
            }
        }
        Seen::TeamJoined(n, m) => {
            check(&n);
            Seen::TeamJoined(String::new(), m)
        }
        Seen::TeamLeft(n, m) => {
            check(&n);
            Seen::TeamLeft(String::new(), m)
        }
        Seen::TeamRemoved(n) => {
            check(&n);
            Seen::TeamRemoved(String::new())
        }
        other => other,
    }
}

#[tokio::test]
async fn a_plugin_shows_changes_and_removes_a_sidebar_and_a_team() {
    let team = |members: &[&str]| Seen::Team {
        name: String::new(),
        prefix: "[red][Red] ".into(),
        suffix: String::new(),
        color: Some("Red".into()),
        members: members.iter().map(|m| (*m).to_owned()).collect(),
    };
    let line = |t: &str, score| Seen::SidebarLine(t.into(), score);
    for scope in SCOPES {
        let instance = plugins::start(&only("test:board", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let got: Vec<_> = seen(&mut ann, 1500)
            .await
            .into_iter()
            .map(team_named_red)
            .collect();
        assert_eq!(
            got,
            [
                Seen::Sidebar("[gold]Arena".into()),
                line("Kills: 3", 3),
                line("Arena 1", 2),
                line("Bye", 1),
                team(&["Steve"]),
                Seen::Sidebar("[gold]Arena".into()),
                line("Kills: 4", 2),
                line("Arena 1", 1),
                Seen::SidebarLineRemoved,
                team(&[]),
                Seen::TeamLeft(String::new(), vec!["Steve".into()]),
                Seen::TeamJoined(String::new(), vec!["Ann".into()]),
                Seen::SidebarRemoved,
                Seen::TeamRemoved(String::new()),
            ],
            "at scope {scope:?}"
        );
        instance.shutdown().await;
    }
}

/// A vanilla client keeps a name on one team only and disconnects when told
/// that it left a team it is not on.
#[tokio::test]
async fn a_member_moved_to_another_team_does_not_leave_the_old_one() {
    let ann = || vec!["Ann".to_owned()];
    for scope in SCOPES {
        let instance = plugins::start(&only("test:team-move", scope), TWO_WORLDS).await;
        let (mut client, _) = join(&instance, "Ann").await;
        let got: Vec<_> = seen(&mut client, 1000)
            .await
            .into_iter()
            .map(|s| match s {
                Seen::Team { members, .. } => ("team", members),
                Seen::TeamJoined(_, names) => ("joined", names),
                Seen::TeamLeft(_, names) => ("left", names),
                other => panic!("unexpected {other:?}"),
            })
            .collect();
        assert_eq!(
            got,
            [
                ("team", ann()),   // a is added with Ann
                ("team", ann()),   // b is added with Ann, who moves to it
                ("team", vec![]),  // a drops her: nothing to leave
                ("team", vec![]),  // a lists her again
                ("joined", ann()), // and she moves back
                ("team", vec![]),  // b drops her: nothing to leave
            ],
            "at scope {scope:?}"
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_shows_particles_and_a_count_too_high_is_refused() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:particles", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        assert_eq!(
            seen(&mut ann, 1000).await,
            [
                Seen::Particles("Flame".into(), (1.5, 65.0, 2.5), (0.5, 1.0, 0.5), 20),
                Seen::Message("refused: at most 1000 particles a call, not 5000".into()),
                Seen::Particles(
                    "Dust { color: 16711680, scale: 2.0 }".into(),
                    (1.5, 66.0, 2.5),
                    (0.0, 0.0, 0.0),
                    1
                ),
                Seen::Particles("Flame".into(), (2.5, 66.0, 2.5), (0.0, 0.5, 0.0), 0),
                Seen::Message("refused: no block state 4294967295".into()),
            ],
            "at scope {scope:?}"
        );
        instance.shutdown().await;
    }
}
