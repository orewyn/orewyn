use super::*;
use crate::vanilla::rules::game_rules::RuleValue;
use crate::vanilla::rules::weather::Weather;

fn world(active: u32, sleeping: u32, deep: u32) -> Sleepers {
    Sleepers {
        active,
        sleeping,
        deep,
    }
}

fn rules(percentage: i32) -> GameRules {
    let mut rules = GameRules::default();
    let rule = PLAYERS_SLEEPING_PERCENTAGE.rule();
    let _ = rules.set(rule, RuleValue::Int(percentage));
    rules
}

#[test]
fn players_are_counted_by_what_they_do() {
    let mut a = Sleepers::default();
    a.count(false, None);
    a.count(false, Some(99));
    let mut b = Sleepers::default();
    b.count(false, Some(100));
    b.count(true, None);
    a.add(b);
    assert_eq!(a, world(3, 2, 1));
}

#[test]
fn half_of_the_players_sleeping_long_enough_skip_the_night() {
    let clear = WeatherLevels::default();
    assert_eq!(world(4, 2, 1).night_skip(&rules(50), &clear), None);
    assert_eq!(world(4, 1, 1).night_skip(&rules(50), &clear), None);
    let skip = world(4, 2, 2).night_skip(&rules(50), &clear);
    assert_eq!(
        skip,
        Some(NightSkip {
            wake_time: true,
            clear_weather: false
        })
    );
}

#[test]
fn zero_percent_takes_one_sleeper_and_over_100_takes_too_many() {
    let clear = WeatherLevels::default();
    assert!(world(9, 1, 1).night_skip(&rules(0), &clear).is_some());
    assert!(world(9, 9, 9).night_skip(&rules(101), &clear).is_none());
    assert!(world(0, 0, 0).night_skip(&rules(100), &clear).is_none());
}

#[test]
fn the_skip_ends_rain_only_if_weather_advances() {
    let weather = Weather {
        rain_time: 10,
        raining: true,
        ..Weather::default()
    };
    let levels = WeatherLevels::loaded(&weather);
    let mut held = rules(100);
    let skip = world(1, 1, 1).night_skip(&held, &levels);
    assert!(skip.is_some_and(|s| s.clear_weather));
    let _ = held.set(ADVANCE_WEATHER.rule(), RuleValue::Bool(false));
    let _ = held.set(ADVANCE_TIME.rule(), RuleValue::Bool(false));
    let skip = world(1, 1, 1).night_skip(&held, &levels);
    assert_eq!(
        skip,
        Some(NightSkip {
            wake_time: false,
            clear_weather: false
        })
    );
}

#[test]
fn players_hear_of_sleeping_only_when_a_number_moves() {
    let r = rules(100);
    assert!(world(2, 1, 0).announces(world(2, 0, 0), &r));
    assert!(world(2, 0, 0).announces(world(2, 1, 0), &r));
    assert!(!world(2, 1, 1).announces(world(2, 1, 0), &r));
    assert!(!world(3, 0, 0).announces(world(2, 0, 0), &r));
    assert!(!world(2, 1, 0).announces(world(2, 0, 0), &rules(101)));
}
