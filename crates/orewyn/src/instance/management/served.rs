//! The methods that an instance serves, by what it is.

use super::method::Method;
use super::methods::METHODS;

/// Settings of the server list, the view and the connections, which the proxy
/// holds for a game instance.
const FRONT_ONLY: [&str; 6] = [
    "motd",
    "accept_transfers",
    "view_distance",
    "status_replies",
    "hide_online_players",
    "player_idle_timeout",
];

/// The methods that work on this instance.
pub(super) fn served(front: bool) -> impl Iterator<Item = &'static Method> {
    METHODS.iter().filter(move |m| {
        let setting = m.name.strip_prefix("minecraft:serversettings/");
        let setting = setting.map(|s| s.trim_end_matches("/set"));
        front || !setting.is_some_and(|s| FRONT_ONLY.contains(&s))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_instance_serves_no_setting_of_the_server_list_or_the_view() {
        let game: Vec<&str> = served(false).map(|m| m.name).collect();
        for setting in FRONT_ONLY {
            let name = format!("minecraft:serversettings/{setting}");
            assert!(!game.iter().any(|m| m.starts_with(&name)), "{name}");
        }
        assert!(game.contains(&"minecraft:serversettings/max_players/set"));
        assert_eq!(served(true).count(), game.len() + 2 * FRONT_ONLY.len());
    }
}
