use std::sync::Mutex;
use std::time::Duration;

use super::*;

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn jobs_that_wait_for_nothing_run_at_the_same_time_and_end_in_order() {
    // Each job ends only after it has heard from the other, so one by one they would fail.
    let (to_first, first) = channel();
    let (to_second, second) = channel();
    let mut pairs = [Some((to_second, first)), Some((to_first, second))];
    let mut done = Vec::new();
    run(
        &[BTreeSet::new(), BTreeSet::new()],
        2,
        |i| {
            let (tell, hear) = pairs.get_mut(i).and_then(Option::take).unwrap();
            Work::Apart(Box::new(move || {
                tell.send(()).unwrap();
                hear.recv_timeout(WAIT).is_ok()
            }))
        },
        |i, met| done.push((i, met)),
    );
    assert_eq!(done, [(0, Some(true)), (1, Some(true))]);
}

#[test]
fn a_job_starts_after_the_jobs_that_it_waits_for() {
    let ran = Mutex::new(Vec::new());
    let waits = [
        BTreeSet::new(),
        BTreeSet::from([0]),
        BTreeSet::new(),
        BTreeSet::from([1, 2]),
    ];
    let mut done = Vec::new();
    run(
        &waits,
        4,
        |i| {
            let ran = &ran;
            Work::Apart(Box::new(move || ran.lock().unwrap().push(i)))
        },
        |i, _| done.push(i),
    );
    let ran = ran.into_inner().unwrap();
    let at = |job| ran.iter().position(|&j| j == job).unwrap();
    assert!(at(0) < at(1) && at(1) < at(3) && at(2) < at(3), "{ran:?}");
    assert_eq!(done, [0, 1, 2, 3]);
}
