//! What makes a run invalid.

use super::lost_work;

#[test]
fn a_run_that_lost_plugin_work_is_invalid() {
    for line in [
        "WARN plugin=a:b: the plugin trapped; a new copy runs it",
        "ERROR plugin=a:b: the copy did not start: deadline",
    ] {
        assert!(lost_work(line).is_some(), "{line}");
    }
    assert!(lost_work("INFO world loaded").is_none());
}
