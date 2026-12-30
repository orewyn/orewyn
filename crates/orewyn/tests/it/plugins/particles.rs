//! Particles that a plugin shows, as the client receives them.

use crate::common;

use common::clients::only;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, nothing_for, seen_until};
use orewyn::tools::testclient::Seen;

#[tokio::test]
async fn a_plugin_shows_particles_and_a_count_too_high_is_refused() {
    let instance = plugins::start(&only("test:particles"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = seen_until(&mut ann, |_, got| got.len() >= 8).await;
    nothing_for(&mut ann, 500, |_| true).await;
    assert_eq!(
        got,
        [
            Seen::Particles(
                "Flame".into(),
                (1.5, 65.0, 2.5),
                (0.5, 1.0, 0.5),
                20,
                0.0,
                false
            ),
            Seen::Message("refused: at most 1000 particles a call, not 5000".into()),
            Seen::Particles(
                "Dust { color: 16711680, scale: 2.0 }".into(),
                (1.5, 66.0, 2.5),
                (0.0, 0.0, 0.0),
                1,
                0.0,
                false
            ),
            Seen::Particles(
                "Flame".into(),
                (2.5, 66.0, 2.5),
                (0.0, 0.5, 0.0),
                0,
                1.0,
                false
            ),
            Seen::Message("refused: no block state 4294967295".into()),
            Seen::Particles(
                "Dust { color: 255, scale: 1.5 }".into(),
                (3.5, 67.0, 2.5),
                (0.25, 0.5, 0.75),
                40,
                2.5,
                true
            ),
            Seen::Message("refused: a particle speed is not negative".into()),
            Seen::Message("refused: at most 16384 particles a call, not 20000".into()),
        ]
    );
    instance.shutdown().await;
}
