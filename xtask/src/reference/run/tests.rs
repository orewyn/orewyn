use std::time::Duration;

use super::wait_for;

#[test]
fn a_read_of_a_file_the_server_is_writing_is_tried_again() {
    let mut polls = 0;
    let full = wait_for(Duration::from_mins(1), || {
        polls += 1;
        anyhow::ensure!(polls > 1, "bad chunk length");
        Ok(true)
    });
    assert!(full.is_ok_and(|f| f));
    assert_eq!(polls, 2);
}
