//! What makes a run invalid.

use super::lost_work;

#[test]
fn a_run_that_lost_plugin_work_is_invalid() {
    for line in [
        "level=warn msg=\"the plugin trapped; a new copy runs it\" plugin.id=a:b",
        "level=error msg=\"the copy did not start\" plugin.id=a:b exception.message=deadline",
        "level=error msg=\"the plugin did not start\" plugin.id=a:b exception.message=permission",
    ] {
        assert!(lost_work(line).is_some(), "{line}");
    }
    assert!(lost_work("INFO world loaded").is_none());
}
