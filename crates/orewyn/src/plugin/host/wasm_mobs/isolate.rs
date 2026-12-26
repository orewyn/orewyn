//! Finds the mobs whose minds trap, so that the others go on: the host asks again in smaller
//! groups until the group is one mob.

/// Asks `call` about `items`, and about ever smaller halves of a group that traps. `call`
/// answers `None` for a trap. Returns the answers and the items that trap alone.
pub(super) fn isolate<T, A>(
    items: &[T],
    call: &mut impl FnMut(&[T]) -> Option<Vec<A>>,
) -> (Vec<A>, Vec<usize>) {
    let mut answers = Vec::new();
    let mut culprits = Vec::new();
    let mut groups = vec![(0, items.len())];
    while let Some((start, end)) = groups.pop() {
        let Some(group) = items.get(start..end).filter(|g| !g.is_empty()) else {
            continue;
        };
        match call(group) {
            Some(more) => answers.extend(more),
            None if group.len() == 1 => culprits.push(start),
            None => {
                let middle = start + group.len() / 2;
                // The first half is asked first.
                groups.push((middle, end));
                groups.push((start, middle));
            }
        }
    }
    (answers, culprits)
}

#[cfg(test)]
mod tests {
    use super::isolate;

    #[test]
    fn the_mobs_that_trap_are_found_and_the_others_answer() {
        let items: Vec<u32> = (0..100).collect();
        let mut calls = 0;
        let (answers, culprits) = isolate(&items, &mut |group| {
            calls += 1;
            (!group.contains(&17) && !group.contains(&80)).then(|| group.to_vec())
        });
        assert_eq!(culprits, [17, 80]);
        assert_eq!(answers.len(), 98);
        assert!(calls < 40, "{calls} calls");
    }

    #[test]
    fn one_call_is_enough_when_nothing_traps() {
        let mut calls = 0;
        let (answers, culprits) = isolate(&[1, 2, 3], &mut |group| {
            calls += 1;
            Some(group.to_vec())
        });
        assert_eq!((answers, culprits, calls), (vec![1, 2, 3], vec![], 1));
    }
}
