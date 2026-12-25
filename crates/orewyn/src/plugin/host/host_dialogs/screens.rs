//! The pages of a book and the lines of a sign editor, as `host:dialogs` packs them.

use crate::kernel::Worlds;
use crate::model::{BOOK_PAGES, DIALOG_BYTES, Text};
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_items;

use super::reader::{Reader, failed};

/// The most bytes of a line that the client's editor takes.
const LINE_BYTES: usize = 384;

/// The pages of a book, each a text whose plugin clicks `plugin` hears.
pub(super) fn pages(
    worlds: &Worlds,
    plugin: &str,
    bytes: &[u8],
) -> Result<Vec<Text>, ContractError> {
    if bytes.len() > DIALOG_BYTES {
        return Err(failed(format!("a book has at most {DIALOG_BYTES} bytes")));
    }
    let items = worlds.item_data().map_err(failed)?;
    let mut reader = Reader(bytes, &items.table);
    let count = usize::from(reader.byte()?);
    if !(1..=BOOK_PAGES).contains(&count) {
        return Err(failed(format!("a book has 1 to {BOOK_PAGES} pages")));
    }
    let pages = (0..count)
        .map(|_| {
            // A page keeps its plugin clicks, as a message does.
            let mut page = host_items::message(&items.table, reader.block()?)?;
            page.stamp_clicks(plugin);
            Ok(page)
        })
        .collect::<Result<Vec<_>, ContractError>>()?;
    if !reader.0.is_empty() {
        return Err(failed("the book has bytes after its end"));
    }
    Ok(pages)
}

/// The four lines that a sign editor starts with.
pub(super) fn lines(bytes: &[u8]) -> Result<[Text; 4], ContractError> {
    let mut rest = bytes;
    let mut out: [Text; 4] = Default::default();
    for line in &mut out {
        let (length, after) = rest
            .split_first_chunk::<4>()
            .ok_or_else(|| failed("a sign has four lines"))?;
        let length = usize::try_from(u32::from_le_bytes(*length)).unwrap_or(usize::MAX);
        let (text, after) = after
            .split_at_checked(length)
            .filter(|_| length <= LINE_BYTES)
            .ok_or_else(|| failed(format!("a line has at most {LINE_BYTES} bytes")))?;
        let text = std::str::from_utf8(text).map_err(|_| failed("a line is UTF-8"))?;
        *line = Text::plain(text);
        rest = after;
    }
    if !rest.is_empty() {
        return Err(failed("a sign has four lines"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{LINE_BYTES, lines};

    fn packed(of: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        for line in of {
            out.extend_from_slice(&u32::try_from(line.len()).unwrap().to_le_bytes());
            out.extend_from_slice(line);
        }
        out
    }

    #[test]
    fn four_lines_within_their_limit_and_nothing_else_are_taken() {
        let long = vec![b'a'; LINE_BYTES];
        let good = packed(&[b"one", b"", b"three", &long]);
        assert!(lines(&good).is_ok());
        for cut in 0..good.len() {
            let part = good.split_at(cut).0;
            assert!(lines(part).is_err(), "cut at {cut}");
        }
        assert!(lines(&packed(&[b"", b"", b"", b"", b""])).is_err());
        let over = vec![b'a'; LINE_BYTES + 1];
        assert!(lines(&packed(&[&over, b"", b"", b""])).is_err());
        assert!(lines(&packed(&[&[0xff], b"", b"", b""])).is_err());
        assert!(lines(&[0xff; 4]).is_err());
    }
}
