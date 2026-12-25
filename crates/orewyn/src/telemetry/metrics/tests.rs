use super::*;
use crate::telemetry::attributes;

/// UCUM base units; a `{thing}` counts things.
fn is_base_unit(unit: &str) -> bool {
    matches!(unit, "s" | "By" | "1") || (unit.starts_with('{') && unit.ends_with('}'))
}

#[test]
fn the_list_is_sorted_and_keeps_the_conventions() {
    assert!(
        ALL.is_sorted_by(|a, b| a.name < b.name),
        "sorted, once each"
    );
    for m in ALL {
        assert!(!m.name.starts_with("orewyn."), "{}", m.name);
        assert!(is_base_unit(m.unit), "{}: {}", m.name, m.unit);
        assert!(m.about.ends_with('.'), "{} needs a sentence", m.name);
        let histogram = m.instrument == Instrument::Histogram;
        let what = m.name.rsplit('.').next();
        assert_eq!(histogram, what == Some("duration"), "{}", m.name);
        assert_eq!(histogram, !m.bounds.is_empty(), "{}", m.name);
        assert!(m.bounds.is_sorted(), "{}", m.name);
        let now = matches!(what, Some("count" | "usage"));
        let counts = m.instrument == Instrument::UpDownCounter;
        assert_eq!(counts, now, "{}", m.name);
    }
}

#[test]
fn metrics_use_only_attributes_with_few_values() {
    for m in ALL {
        assert!(m.attributes.is_sorted(), "{}", m.name);
        for name in m.attributes {
            let few = attributes::find(name).is_some_and(|a| a.few_values);
            assert!(few, "{}: {name} is not marked for metrics", m.name);
        }
    }
}

#[test]
fn prometheus_adds_the_unit_and_total() {
    assert_eq!(
        TICK_DURATION.prometheus_name(),
        "minecraft_tick_duration_seconds"
    );
    assert_eq!(
        NETWORK_IO.prometheus_name(),
        "minecraft_network_io_bytes_total"
    );
    assert_eq!(PLAYERS.prometheus_name(), "player_count");
}
