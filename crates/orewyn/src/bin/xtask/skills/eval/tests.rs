//! The criteria reject each starting point and accept a solution that the templates give.

use super::check::Facts;
use super::tasks::TASKS;
use crate::workspace_root;

fn facts(folder: &str) -> Facts {
    Facts::read(&workspace_root().join("templates").join(folder)).unwrap_or_else(|e| panic!("{e}"))
}

fn expected(facts: &Facts, task: usize) -> bool {
    TASKS[task - 1].expect.iter().all(|(_, holds)| holds(facts))
}

#[test]
fn no_starting_project_already_meets_its_task() {
    let extension = facts("extension");
    // The extension template already sets a MOTD, so task 1 rests on its hidden test,
    // which only a build can run. The others fail on the untouched start by these alone.
    for task in [2, 3] {
        assert!(!expected(&extension, task), "task {task}");
    }
    let foundation = facts("foundation");
    for task in [4, 5] {
        assert!(!expected(&foundation, task), "task {task}");
    }
}

#[test]
fn the_templates_and_the_broken_example_read_as_what_they_are() {
    let extension = facts("extension");
    assert!(expected(&extension, 1));
    assert_eq!(extension.manifests.len(), 1);
    assert!(extension.broken.is_empty(), "{:?}", extension.broken);
    assert!(extension.score(&TASKS[0]).iter().all(|(_, holds)| *holds));
    assert_eq!(facts("foundation").manifests.len(), 2);
    assert!(expected(&facts("tests/wrong-scope"), 6));
}
