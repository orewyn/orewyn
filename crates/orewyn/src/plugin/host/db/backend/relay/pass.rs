//! Passes on what the driver and the server send, within the limit.

use std::sync::atomic::{AtomicU64, Ordering};

use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _, split};
use tokio::net::UnixStream;

use super::io_error;
use crate::plugin::host::db::error::Error;

/// The bytes that one direction of a connection passes on at a time.
const CHUNK: usize = 16 * 1024;

/// The longest message of a `PostgreSQL` server: the 4 MiB of values of one
/// answer, and what frames them.
const MAX_MESSAGE: u32 = 5 * 1024 * 1024;

/// The most bytes that a `MySQL` server may send before the driver sends again:
/// the same values, in the rows of one answer.
const MAX_ANSWER: u64 = 6 * 1024 * 1024;

/// What a server may send.
pub(super) enum Limit {
    /// Messages, each with its length in front. Seen without TLS.
    Message(Frames),
    /// So many bytes for each request, whatever they say.
    Answer,
}

impl Limit {
    pub(super) fn message() -> Self {
        Self::Message(Frames::default())
    }

    pub(super) const fn answer() -> Self {
        Self::Answer
    }

    /// Takes the next bytes. `sent` counts those since the last request.
    fn admit(&mut self, chunk: &[u8], sent: &AtomicU64) -> Result<(), Error> {
        let within = match self {
            Self::Message(frames) => frames.admit(chunk),
            Self::Answer => {
                let more = u64::try_from(chunk.len()).unwrap_or(u64::MAX);
                let before = sent.fetch_add(more, Ordering::Relaxed);
                before.saturating_add(more) <= MAX_ANSWER
            }
        };
        within.then_some(()).ok_or(Error::TooLarge("bytes"))
    }
}

/// Where the bytes so far end in the messages of a `PostgreSQL` server: a type,
/// a length that counts itself, and the content.
#[derive(Default)]
pub(super) struct Frames {
    /// How many bytes of the type and the length are known.
    known: u8,
    length: u32,
    /// The bytes of the content that are still to come.
    left: usize,
}

impl Frames {
    /// Whether every message that begins in `chunk` is within the limit.
    fn admit(&mut self, mut chunk: &[u8]) -> bool {
        loop {
            let content = self.left.min(chunk.len());
            self.left -= content;
            let Some((&byte, rest)) = chunk.get(content..).and_then(<[u8]>::split_first) else {
                return true;
            };
            chunk = rest;
            if self.known > 0 {
                self.length = self.length << 8 | u32::from(byte);
            }
            self.known += 1;
            if self.known == 5 {
                let content = self.length.checked_sub(4);
                let Some(content) = content.filter(|_| self.length <= MAX_MESSAGE) else {
                    return false;
                };
                self.left = usize::try_from(content).unwrap_or(usize::MAX);
                (self.known, self.length) = (0, 0);
            }
        }
    }
}

/// Passes on both directions until one ends.
pub(super) async fn pass(
    driver: &mut UnixStream,
    server: impl AsyncRead + AsyncWrite,
    limit: Limit,
) -> Result<(), Error> {
    let (from_driver, to_driver) = driver.split();
    let (from_server, to_server) = split(server);
    let sent = AtomicU64::new(0);
    tokio::select! {
        () = requests(from_driver, to_server, &sent) => Ok(()),
        done = answers(from_server, to_driver, limit, &sent) => done,
    }
}

/// Each request of the driver starts a new answer.
async fn requests(
    mut driver: impl AsyncRead + Unpin,
    mut server: impl AsyncWrite + Unpin,
    sent: &AtomicU64,
) {
    let mut chunk = vec![0; CHUNK];
    while let Ok(n @ 1..) = driver.read(&mut chunk).await {
        sent.store(0, Ordering::Relaxed);
        let request = chunk.get(..n).unwrap_or_default();
        if server.write_all(request).await.is_err() || server.flush().await.is_err() {
            return;
        }
    }
}

async fn answers(
    mut server: impl AsyncRead + Unpin,
    mut driver: impl AsyncWrite + Unpin,
    mut limit: Limit,
    sent: &AtomicU64,
) -> Result<(), Error> {
    let mut chunk = vec![0; CHUNK];
    loop {
        let n = server.read(&mut chunk).await.map_err(io_error)?;
        let answer = chunk.get(..n).unwrap_or_default();
        limit.admit(answer, sent)?;
        if n == 0 || driver.write_all(answer).await.is_err() {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Frames, MAX_MESSAGE};

    fn header(length: u32) -> Vec<u8> {
        let mut bytes = vec![b'D'];
        bytes.extend(length.to_be_bytes());
        bytes
    }

    /// The limit holds wherever the network cuts the bytes.
    #[test]
    fn a_length_is_checked_however_it_arrives() {
        let mut good = header(4);
        good.extend(header(9));
        good.extend([0xff; 5]);
        good.extend(header(MAX_MESSAGE));
        for (last, within) in [(4, true), (MAX_MESSAGE + 1, false), (3, false), (0, false)] {
            let mut bytes = good.clone();
            bytes.truncate(good.len() - 5);
            bytes.extend(header(last));
            for size in 1..=bytes.len() {
                let mut frames = Frames::default();
                let all = bytes.chunks(size).all(|chunk| frames.admit(chunk));
                assert_eq!(all, within, "length {last} in chunks of {size}");
            }
        }
        let mut frames = Frames::default();
        assert!(frames.admit(&good));
        assert!(frames.admit(&vec![0xff; MAX_MESSAGE as usize - 4]));
        assert!(!frames.admit(&header(u32::MAX)));
    }
}
