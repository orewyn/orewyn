use super::{Urgency, run};

#[test]
fn a_reload_leaves_half_of_the_cores_to_the_instance() {
    for (cores, start, reload) in [(1, 1, 1), (2, 2, 1), (4, 4, 2), (7, 7, 3), (32, 32, 16)] {
        assert_eq!(Urgency::Start.threads(cores), start, "{cores} cores");
        assert_eq!(Urgency::Reload.threads(cores), reload, "{cores} cores");
    }
}

#[test]
fn the_work_runs_on_a_pool_of_the_compile_threads() {
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    for urgency in [Urgency::Start, Urgency::Reload] {
        let (threads, name) = run(urgency, || {
            let name = std::thread::current().name().map(str::to_owned);
            (rayon::current_num_threads(), name)
        })
        .expect("a pool");
        assert_eq!(threads, urgency.threads(cores));
        assert!(
            name.is_some_and(|n| n.starts_with("orewyn-compile-")),
            "the work runs on a thread of its own"
        );
    }
}
