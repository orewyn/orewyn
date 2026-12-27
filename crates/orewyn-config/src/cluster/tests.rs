//! Which keys each mode needs and refuses.

use crate::config::Config;

fn refused(toml: &str) -> bool {
    Config::from_toml(toml).is_err()
}

#[test]
fn a_mode_needs_its_keys() {
    const NAME: &str = "[cluster]\nname = \"a\"\n";
    const GAMES: &str = "[cluster.games]\ng = \"127.0.0.1:1\"\n";
    assert!(!refused("mode = \"standalone\""));
    assert!(refused("mode = \"game\""));
    assert!(!refused(&format!("mode = \"game\"\n{NAME}")));
    assert!(refused(&format!("mode = \"proxy\"\n{NAME}")));
    assert!(!refused(&format!("mode = \"proxy\"\n{NAME}{GAMES}")));
    assert!(refused(&format!("mode = \"proxy\"\n{GAMES}")));
    assert!(refused("[cluster]\nlisten = \"localhost\""));
}

#[test]
fn a_listener_that_the_mode_leaves_closed_is_refused() {
    let query = "[query]\nenabled = true\n[cluster]\nname = \"a\"\n";
    assert!(refused(&format!("mode = \"game\"\n{query}")));
    assert!(refused(&format!(
        "mode = \"proxy\"\n{query}[cluster.games]\ng = \"h:1\""
    )));
}

#[test]
fn a_fallback_is_a_proxy_s_and_names_its_instances() {
    const PROXY: &str = "mode = \"proxy\"\n[cluster]\nname = \"a\"\n";
    const GAMES: &str = "[cluster.games]\ng = \"h:1\"\n";
    assert!(!refused(&format!("{PROXY}fallback = [\"g\"]\n{GAMES}")));
    assert!(refused(&format!("{PROXY}fallback = [\"x\"]\n{GAMES}")));
    assert!(refused("[cluster]\nfallback = [\"g\"]\n"));
}

#[test]
fn a_service_instance_and_its_games_need_their_keys() {
    const NAME: &str = "[cluster]\nname = \"a\"\n";
    const ONE: &str = "[cluster.service]\ns = \"h:1\"\n";
    assert!(!refused(&format!("mode = \"service\"\n{NAME}")));
    assert!(refused("mode = \"service\""));
    assert!(refused(&format!(
        "mode = \"service\"\n{NAME}[rcon]\nenabled = true\npassword = \"p\""
    )));
    assert!(!refused(&format!("mode = \"game\"\n{NAME}{ONE}")));
    assert!(refused(&format!("mode = \"game\"\n{NAME}{ONE}t = \"h:2\"")));
    assert!(refused(&format!("mode = \"service\"\n{NAME}{ONE}")));
    assert!(refused(&format!("mode = \"standalone\"\n{ONE}")));
}

#[test]
fn an_external_instance_is_a_proxy_s_and_has_its_own_name() {
    const PROXY: &str = "mode = \"proxy\"\n[cluster]\nname = \"a\"\n[cluster.games]\ng = \"h:1\"\n";
    let external = |name: &str| format!("[cluster.external.{name}]\naddress = \"h:2\"\n");
    assert!(!refused(&format!("{PROXY}{}", external("lobby"))));
    assert!(refused(&format!("{PROXY}{}", external("g"))));
    assert!(refused(&format!("{PROXY}[cluster.external.lobby]\n")));
    assert!(refused(&format!(
        "mode = \"standalone\"\n{}",
        external("lobby")
    )));
    let forwarding = |mode: &str| format!("{PROXY}{}forwarding = \"{mode}\"\n", external("p"));
    assert!(!refused(&forwarding("velocity")));
    assert!(!refused(&forwarding("none")));
    assert!(refused(&forwarding("bungee")));
    let unnamed = format!("forwarding.secret-file = \"\"\n{}", forwarding("velocity"));
    assert!(refused(&unnamed));
}

#[test]
fn a_transfer_address_is_a_proxy_s_host_and_port() {
    const PROXY: &str = "mode = \"proxy\"\n[cluster]\nname = \"a\"\n";
    const GAMES: &str = "[cluster.games]\ng = \"h:1\"\n";
    let with = |to: &str| format!("{PROXY}transfer-to = \"{to}\"\n{GAMES}");
    assert!(!refused(&with("play.example.org:25565")));
    assert!(!refused(&with("[::1]:25565")));
    for to in [
        "play.example.org",
        ":25565",
        "host:0",
        "host:70000",
        "::1:25565",
    ] {
        assert!(refused(&with(to)), "{to}");
    }
    assert!(refused("[cluster]\ntransfer-to = \"a:1\"\n"));
}
