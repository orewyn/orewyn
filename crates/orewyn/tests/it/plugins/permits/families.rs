//! Permissions that a regular expression registers (`named-permission-patterns`).

use super::*;

const BANS: &str = r"test:ban\.\d+[smhd]";
const HOMES: &str = r"test:home\.(1[dh]|12h)";

#[tokio::test]
async fn an_expression_registers_every_name_that_it_matches() {
    let (_lists, _dir, instance) = start("family").await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    // Ann is an operator, and the family of bans has no level.
    said(&mut ann, "knows test:ban.90m", "knows test:ban.90m: false").await;
    said(
        &mut ann,
        "knows test:ban.90x",
        "test:ban.90x is not registered",
    )
    .await;
    said(&mut ann, "knows test:home.1d", "knows test:home.1d: true").await;
    said(
        &mut ann,
        "knows test:home.2d",
        "test:home.2d is not registered",
    )
    .await;
    said(&mut bob, "knows test:home.1d", "knows test:home.1d: false").await;

    said(&mut ann, "permit Bob test:ban.1d", "set test:ban.1d").await;
    until_client(&mut bob, |c| may(c, "day-ban")).await;
    said(&mut bob, "day-ban", "banned for a day").await;
    said(&mut bob, "knows test:ban.2d", "knows test:ban.2d: false").await;

    said(&mut ann, "permit Bob test:ban.*", "set test:ban.*").await;
    said(&mut bob, "knows test:ban.90m", "knows test:ban.90m: true").await;

    for (name, row) in [
        (BANS, "test:permits family level none: How long a ban lasts"),
        (HOMES, "test:permits family level 2: "),
    ] {
        said(&mut ann, &format!("listed {name}"), row).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_the_values_that_a_player_has() {
    let (_lists, _dir, instance) = start("values").await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    let bans = format!("values {BANS}");
    said(&mut bob, &bans, "all false, allowed [], denied []").await;

    // A name that the expression does not match is no value.
    let set = "test:ban.90m test:ban.1d test:ban.90x";
    said(
        &mut ann,
        &format!("permit Bob {set}"),
        &format!("set {set}"),
    )
    .await;
    said(&mut bob, &bans, "all false, allowed [1d 90m], denied []").await;

    said(&mut ann, "forbid Bob test:ban.5s", "set test:ban.5s").await;
    said(&mut bob, &bans, "all false, allowed [], denied [5s]").await;

    said(&mut ann, "permit Bob test:ban.*", "set test:ban.*").await;
    said(&mut bob, &bans, "all true, allowed [], denied []").await;

    // The level of the family counts for the rest.
    let homes = format!("values {HOMES}");
    said(&mut ann, &homes, "all true, allowed [], denied []").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_allows_and_denies_by_expression() {
    let (_lists, _dir, instance) = start("matching").await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    let (some, days) = (r"~test:ban\.\d+[smhd]", r"~test:ban\.\d+d");
    let permit = format!("permit Bob {some} test:ban.2d");
    said(&mut ann, &permit, &format!("set {some} test:ban.2d")).await;
    until_client(&mut bob, |c| may(c, "day-ban")).await;
    said(&mut bob, "knows test:ban.90m", "knows test:ban.90m: true").await;

    // A new list replaces the old one: a name decides before a denying expression.
    let forbid = format!("forbid Bob {days}");
    said(&mut ann, &forbid, &format!("set {days}")).await;
    said(&mut bob, "knows test:ban.1d", "knows test:ban.1d: false").await;
    said(&mut bob, "knows test:ban.90m", "knows test:ban.90m: false").await;
    let read = r"all false, allowed [], denied [], matching [] [test:ban\.\d+d]";
    said(&mut bob, &format!("values {BANS}"), read).await;

    // A wrong expression is refused, and what was set before stays.
    let wrong = reply(&mut ann, "forbid Bob ~test:ban.(").await;
    assert_ne!(wrong, [message("set ~test:ban.(")]);
    said(&mut bob, "knows test:ban.1d", "knows test:ban.1d: false").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_config_sets_the_level_of_a_family_and_of_one_name() {
    let levels = "[commands.permissions]\n'test:home\\.(1[dh]|12h)' = false\n\
         \"test:home.1d\" = 0\n";
    let (_lists, _dir, instance) = start_with("family-levels", levels).await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    said(&mut ann, "knows test:home.1h", "knows test:home.1h: false").await;
    said(&mut bob, "knows test:home.1d", "knows test:home.1d: true").await;
    let homes = format!("values {HOMES}");
    said(&mut bob, &homes, "all false, allowed [1d], denied []").await;
    instance.shutdown().await;
}
