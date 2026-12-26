use super::{Owner, Timer, TimerBooks};

fn owner() -> Owner {
    "acme:a".to_owned()
}

fn fire_at(books: &mut TimerBooks, now: u64) -> Vec<String> {
    books.now = now;
    books.fire().into_iter().map(|(_, name, _)| name).collect()
}

#[test]
fn once_runs_on_its_tick_and_a_repeat_until_removed() {
    let mut books = TimerBooks::default();
    books.put(
        owner(),
        "once".to_owned(),
        Timer {
            due: 3,
            every: None,
        },
    );
    books.put(
        owner(),
        "again".to_owned(),
        Timer {
            due: 2,
            every: Some(2),
        },
    );
    assert_eq!(fire_at(&mut books, 1), Vec::<String>::new());
    assert_eq!(fire_at(&mut books, 2), ["again"]);
    assert_eq!(fire_at(&mut books, 3), ["once"]);
    assert_eq!(fire_at(&mut books, 4), ["again"]);
    assert!(books.remove(&owner(), "again"));
    assert!(!books.remove(&owner(), "once"));
    assert!(books.owners.is_empty() && books.due.is_empty());
}

#[test]
fn setting_a_name_again_replaces_it() {
    let mut books = TimerBooks::default();
    books.put(
        owner(),
        "a".to_owned(),
        Timer {
            due: 2,
            every: None,
        },
    );
    books.put(
        owner(),
        "a".to_owned(),
        Timer {
            due: 5,
            every: None,
        },
    );
    assert_eq!(fire_at(&mut books, 2), Vec::<String>::new());
    assert_eq!(fire_at(&mut books, 5), ["a"]);
}

#[test]
fn a_call_applies_at_the_end_of_the_tick_and_the_last_one_of_a_name_wins() {
    let mut books = TimerBooks::default();
    let set = Some(Timer {
        due: 9,
        every: None,
    });
    books.pending.insert((owner(), "a".to_owned()), None);
    books.pending.insert((owner(), "a".to_owned()), set);
    assert!(books.seen(&owner(), "a").is_some());
    books.commit();
    assert_eq!(fire_at(&mut books, 9), ["a"]);
}
