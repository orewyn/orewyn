use super::*;

const CONNECTIONS: &str = r#"
format = 1
id = "core:connections"
stressor = "players"
unit = "player"
seed = 1
sizes = [16, 32]
gate-sizes = [8, 16]
warmup-ticks = 10
ticks = 40
repeats = 3

[instance]
config = "bench/instances/void.toml"
plugins = []

[[group]]
count = "size"
arrive = { pattern = "ramp", over-ticks = 4 }
behaviour = "idle"
"#;

#[test]
fn parses_a_scenario() {
    let s = Scenario::parse(CONNECTIONS).unwrap();
    assert_eq!(s.group[0].count.eval(16), 16);
    assert_eq!(s.total_ticks(), 50);
}

#[test]
fn refuses_a_bad_expression_and_an_unknown_key() {
    assert!(Scenario::parse(&CONNECTIONS.replace("\"size\"", "\"size / 2\"")).is_err());
    assert!(Scenario::parse(&CONNECTIONS.replace("seed = 1", "seed = 1\nspeed = 2")).is_err());
    assert!(Scenario::parse(&CONNECTIONS.replace("format = 1", "format = 2")).is_err());
}

#[test]
fn round_trips_through_the_parser() {
    let s = Scenario::parse(CONNECTIONS).unwrap();
    assert_eq!(s, Scenario::parse(&toml::to_string(&s).unwrap()).unwrap());
}
