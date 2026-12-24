//! Every generated packet round-trips: decode(encode(p)) == p.

use orewyn::protocol::generated::{configuration, handshake, login, play, status};
use proptest::prelude::*;

/// Encodes `p` with its ID and decodes it again with `decode`.
macro_rules! round_trip {
    ($name:ident, $any:ty) => {
        proptest! {
            // Enough cases to reach each of play's 200 packets several times.
            #![proptest_config(ProptestConfig::with_cases(4096))]
            #[test]
            fn $name(p in <$any>::strategy()) {
                let mut body = Vec::new();
                p.encode_body(&mut body);
                let back = <$any>::decode(p.id(), &body).map_err(|e| TestCaseError::fail(e.to_string()))?;
                prop_assert_eq!(back, p);
            }
        }
    };
}

round_trip!(handshake_serverbound, handshake::Serverbound);
round_trip!(status_clientbound, status::Clientbound);
round_trip!(status_serverbound, status::Serverbound);
round_trip!(login_clientbound, login::Clientbound);
round_trip!(login_serverbound, login::Serverbound);
round_trip!(configuration_clientbound, configuration::Clientbound);
round_trip!(configuration_serverbound, configuration::Serverbound);
round_trip!(play_clientbound, play::Clientbound);
round_trip!(play_serverbound, play::Serverbound);
