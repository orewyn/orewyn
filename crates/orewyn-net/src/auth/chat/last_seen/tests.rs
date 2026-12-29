use super::{LastSeen, LastSeenError, WINDOW, checksum};

const NONE: [u8; 3] = [0; 3];
/// The bits of the two newest places of the window.
const NEWEST_TWO: [u8; 3] = [0, 0, 0b1100];

/// A tracker whose window ends in two pending messages.
fn two_pending() -> LastSeen {
    let mut seen = LastSeen::default();
    assert_eq!(seen.add_pending(&[1; 256]), WINDOW + 1);
    assert_eq!(seen.add_pending(&[2; 256]), WINDOW + 2);
    seen.apply_offset(2).unwrap();
    seen
}

#[test]
fn a_message_sent_twice_in_a_row_is_tracked_once() {
    let mut seen = LastSeen::default();
    assert_eq!(seen.add_pending(&[1; 256]), WINDOW + 1);
    assert_eq!(seen.add_pending(&[1; 256]), WINDOW + 1);
    assert_eq!(seen.add_pending(&[2; 256]), WINDOW + 2);
    assert_eq!(seen.add_pending(&[1; 256]), WINDOW + 3);
}

#[test]
fn the_window_moves_only_forward_over_what_was_sent() {
    let mut seen = LastSeen::default();
    assert_eq!(seen.apply_offset(1), Err(LastSeenError::Offset));
    assert_eq!(seen.apply_offset(-1), Err(LastSeenError::Offset));
    seen.add_pending(&[1; 256]);
    assert_eq!(seen.apply_offset(2), Err(LastSeenError::Offset));
    assert_eq!(seen.apply_offset(1), Ok(()));
}

#[test]
fn the_set_bits_give_the_signatures_from_the_oldest() {
    let mut seen = two_pending();
    assert_eq!(
        seen.apply_update(0, NEWEST_TWO, 0),
        Ok(vec![[1; 256], [2; 256]])
    );
    // An acknowledged message stays acknowledged.
    assert_eq!(
        seen.apply_update(0, NEWEST_TWO, 0),
        Ok(vec![[1; 256], [2; 256]])
    );
    assert_eq!(
        seen.apply_update(0, NONE, 0),
        Err(LastSeenError::Acknowledged)
    );
}

#[test]
fn a_pending_message_left_out_cannot_come_back() {
    let mut seen = two_pending();
    assert_eq!(seen.apply_update(0, NONE, 0), Ok(Vec::new()));
    assert_eq!(
        seen.apply_update(0, NEWEST_TWO, 0),
        Err(LastSeenError::Acknowledged)
    );
}

#[test]
fn an_empty_place_or_a_bit_past_the_window_is_refused() {
    let mut seen = LastSeen::default();
    assert_eq!(
        seen.apply_update(0, [1, 0, 0], 0),
        Err(LastSeenError::Acknowledged)
    );
    assert_eq!(
        seen.apply_update(0, [0, 0, 0x10], 0),
        Err(LastSeenError::Acknowledged)
    );
    assert_eq!(seen.apply_update(1, NONE, 0), Err(LastSeenError::Offset));
}

#[test]
fn the_checksum_is_checked_unless_it_is_0() {
    let expected = checksum(&[[1; 256], [2; 256]]);
    assert_eq!(
        two_pending()
            .apply_update(0, NEWEST_TWO, expected)
            .map(|s| s.len()),
        Ok(2)
    );
    let wrong = if expected == 5 { 6 } else { 5 };
    assert_eq!(
        two_pending().apply_update(0, NEWEST_TWO, wrong),
        Err(LastSeenError::Checksum)
    );
}

#[test]
fn the_checksum_is_the_low_byte_of_the_hashes_of_java() {
    // Java: `Arrays.hashCode` of each, combined with `31 * h + ...`.
    assert_eq!(checksum(&[]), 1);
    assert_eq!(checksum(&[[0; 256]]), java(&[[0; 256]]));
    assert_eq!(
        checksum(&[[0xff; 256], [3; 256]]),
        java(&[[0xff; 256], [3; 256]])
    );
}

/// The same hash in 64 bits, cut to 32 after each step.
fn java(signatures: &[[u8; 256]]) -> i8 {
    let cut = |v: i64| v & 0xffff_ffff;
    let mut hash = 1_i64;
    for signature in signatures {
        let mut one = 1_i64;
        for byte in signature {
            one = cut(31 * one + i64::from(byte.cast_signed()));
        }
        hash = cut(31 * hash + one);
    }
    let low = hash.to_le_bytes()[0].cast_signed();
    if low == 0 { 1 } else { low }
}
