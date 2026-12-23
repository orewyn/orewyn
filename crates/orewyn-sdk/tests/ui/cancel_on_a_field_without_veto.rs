use orewyn::prelude::*;

fn main() {
    // The MOTD has a Value rule: only Override and Set. There is no `cancel`.
    let _ = Decisions::<StatusPing>::new().cancel();
    // A login has a Veto field, but its reason is a Value field.
    let _ = Decisions::<PlayerLogin>::new().modify_online(Modifier::Plus(1.0));
}
