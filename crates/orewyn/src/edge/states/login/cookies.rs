//! Asks the client for the cookies that plugins read at login.

use crate::protocol::generated::login::Serverbound;
use crate::protocol::generated::login::clientbound::CookieRequest;
use crate::protocol::{Identifier, marker};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// One request and one answer for each name; a cookie that the client does
/// not have is left out.
pub(super) async fn ask(
    io: &mut Io<marker::Login>,
    ctx: &EdgeContext,
) -> Result<Vec<(String, Vec<u8>)>, EdgeError> {
    let mut found = Vec::new();
    for name in ctx.link.wanted_cookies().iter() {
        let Ok(key) = Identifier::new(name) else {
            continue;
        };
        io.send(&CookieRequest { key: key.clone() }).await?;
        let timeout = ctx.settings.handshake_timeout;
        let answer = io
            .recv(timeout, "cookie_response", Serverbound::decode)
            .await?;
        match answer {
            Serverbound::CookieResponse(c) if c.key == key => {
                found.extend(c.payload.map(|p| (name.clone(), p.to_vec())));
            }
            _ => return Err(EdgeError::Unexpected("not the cookie that was asked for")),
        }
    }
    Ok(found)
}
