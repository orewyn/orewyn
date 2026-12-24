//! What a client sees after the join: world changes and system messages.

use std::time::Duration;

use crate::net::NetError;
use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::{AcceptTeleportation, KeepAlive, PlayerLoaded};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;
use crate::tools::testclient::markup::markup;
use crate::tools::testclient::shown::{Pending, simple};

use crate::tools::testclient::seen::Seen;

mod read;
