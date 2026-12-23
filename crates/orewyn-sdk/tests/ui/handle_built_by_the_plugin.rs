use orewyn::prelude::*;

fn main() {
    // A handle is issued by the host. A plugin cannot make one up.
    let _ = PlayerHandle { slot: 1, generation: 1 };
    let _ = PlayerHandle::new(1, 1);
}
