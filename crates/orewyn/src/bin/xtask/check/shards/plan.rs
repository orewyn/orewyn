//! The balancing rules of the shards. The same tests and times always give the
//! same plan.

use std::cmp::Reverse;
use std::collections::BTreeMap;

/// Tests that a runner runs at once, `NEXTEST_TEST_THREADS` of the check workflow:
/// two for each of its processors, as most of a test is waiting (ADR-2713).
const WORKERS: u64 = 8;
/// How long the tests of a shard should take, in milliseconds. A runner needs
/// about half a minute before its first test.
const SHARD: u64 = 2 * 60 * 1000;
/// Tests that take less run on the runner that built them: another one would
/// still be starting.
const HERE: u64 = 2 * 60 * 1000;
/// For a run of every test, as on main. The account has 60 runners.
const MOST: u64 = 20;
/// Many pull requests run at once, and main needs runners beside them.
const MOST_OF_A_CHANGE: u64 = 4;
/// These run alone on their runner (`.config/nextest.toml`), so they cost the
/// time of every worker.
const ALONE: [&str; 1] = ["kernel::real_clock::"];

/// One test, and the milliseconds that it is expected to take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Test {
    pub(super) binary: String,
    pub(super) name: String,
    pub(super) cost: u64,
}

impl Test {
    /// The worker time that it takes from its runner.
    fn load(&self) -> u64 {
        let alone = ALONE.iter().any(|module| self.name.starts_with(module));
        self.cost * if alone { WORKERS } else { 1 }
    }
}

/// What is planned: every test, or those that a change can break.
#[derive(Clone, Copy, Debug)]
pub(super) enum Scope {
    Every,
    Changed,
}

/// Splits `tests`, or gives no shard when they are quick enough to run here.
pub(super) fn shards(tests: Vec<Test>, scope: Scope) -> Vec<Vec<Test>> {
    let time = load(&tests) / WORKERS;
    if time < HERE {
        return Vec::new();
    }
    let most = match scope {
        Scope::Every => MOST,
        Scope::Changed => MOST_OF_A_CHANGE,
    };
    pack(tests, time.div_ceil(SHARD).min(most))
}

/// The longest test first, each to the shard that has the least to do so far.
fn pack(mut tests: Vec<Test>, count: u64) -> Vec<Vec<Test>> {
    tests.sort_by(|a, b| {
        let key = |test: &Test| Reverse(test.load());
        (key(a), &a.binary, &a.name).cmp(&(key(b), &b.binary, &b.name))
    });
    let mut shards: Vec<(u64, Vec<Test>)> = (0..count).map(|_| (0, Vec::new())).collect();
    for test in tests {
        if let Some((total, shard)) = shards.iter_mut().min_by_key(|(total, _)| *total) {
            *total += test.load();
            shard.push(test);
        }
    }
    let shards = shards.into_iter().map(|(_, shard)| shard);
    shards.filter(|shard| !shard.is_empty()).collect()
}

fn load(tests: &[Test]) -> u64 {
    tests.iter().map(Test::load).sum()
}

/// The size of a shard, for the log.
pub(super) fn describe(shard: &[Test]) -> String {
    let seconds = load(shard) / WORKERS / 1000;
    format!("{} tests, about {seconds} s", shard.len())
}

/// The nextest filter for exactly the tests of a shard.
pub(super) fn filter(shard: &[Test]) -> String {
    let mut binaries: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for test in shard {
        let names = binaries.entry(&test.binary).or_default();
        names.push(format!("test(={})", test.name));
    }
    let binaries = binaries
        .iter()
        .map(|(binary, names)| format!("(binary_id(={binary}) & ({}))", names.join(" | ")));
    binaries.collect::<Vec<_>>().join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test(name: &str, seconds: u64) -> Test {
        Test {
            binary: "a::it".to_owned(),
            name: name.to_owned(),
            cost: seconds * 1000,
        }
    }

    /// `count` tests of `seconds` each.
    fn many(count: u64, seconds: u64) -> Vec<Test> {
        (0..count)
            .map(|n| test(&format!("m::t{n}"), seconds))
            .collect()
    }

    #[test]
    fn quick_tests_run_where_they_were_built() {
        assert!(shards(many(40, 11), Scope::Every).is_empty());
        assert!(shards(Vec::new(), Scope::Every).is_empty());
    }

    #[test]
    fn a_shard_takes_two_minutes_until_there_are_too_many() {
        assert_eq!(shards(many(96, 10), Scope::Changed).len(), 1);
        assert_eq!(shards(many(200, 10), Scope::Changed).len(), 3);
        assert_eq!(shards(many(2400, 10), Scope::Changed).len(), 4);
        assert_eq!(shards(many(3000, 10), Scope::Every).len(), 20);
    }

    #[test]
    fn every_test_is_in_exactly_one_shard() {
        let mut tests = many(700, 10);
        tests.extend((1..90).map(|n| test(&format!("slow::t{n}"), n)));
        let mut planned: Vec<Test> = shards(tests.clone(), Scope::Every).concat();
        planned.sort_by(|a, b| a.name.cmp(&b.name));
        tests.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(planned, tests);
    }

    #[test]
    fn the_shards_differ_by_less_than_the_longest_test() {
        let mut tests = many(700, 9);
        tests.push(test("slow::a", 226));
        tests.push(test("slow::b", 199));
        let loads: Vec<u64> = shards(tests, Scope::Every)
            .iter()
            .map(|shard| load(shard))
            .collect();
        let (least, most) = (loads.iter().min(), loads.iter().max());
        assert!(
            most.zip(least).is_some_and(|(m, l)| m - l <= 9000),
            "{loads:?}"
        );
    }

    #[test]
    fn a_test_that_runs_alone_costs_every_worker() {
        assert_eq!(test("kernel::real_clock::a", 5).load(), 40_000);
        let config = std::fs::read_to_string(crate::workspace_root().join(".config/nextest.toml"));
        let config = config.unwrap();
        for module in ALONE {
            assert!(config.contains(&format!("test(/^{module}/)")), "{module}");
        }
        // Only the filters of the overrides: that of the profile `seeds` runs nothing alone.
        let filters = config.lines().filter(|line| line.starts_with("filter = "));
        let named: usize = filters.map(|line| line.matches("test(/").count()).sum();
        assert_eq!(named, ALONE.len());
    }

    #[test]
    fn a_runner_runs_as_many_tests_at_once_as_planned() {
        let path = crate::workspace_root().join(".github/scripts/build-env.sh");
        let script = std::fs::read_to_string(path).unwrap();
        assert!(script.contains(&format!("echo NEXTEST_TEST_THREADS={WORKERS}\n")));
    }

    #[test]
    fn a_filter_names_each_test_exactly() {
        let shard = [test("m::a", 1), test("m::b", 1)];
        assert_eq!(
            filter(&shard),
            "(binary_id(=a::it) & (test(=m::a) | test(=m::b)))"
        );
    }
}
