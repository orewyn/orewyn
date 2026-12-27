//! Which selectors of a text component vanilla reads. A client disconnects on any other, so
//! this is as strict as vanilla's parser. The command parser beside it is not: it takes
//! more spellings and applies fewer options.

mod options;
mod reader;

use reader::Reader;

/// Says whether there is an entity type of a name.
pub type KnownType<'a> = &'a dyn Fn(&str) -> bool;

/// Whether vanilla reads the text as the selector of a component: a selector, or a
/// player's name or UUID.
#[must_use]
pub fn readable(word: &str, known: KnownType<'_>) -> bool {
    match word.strip_prefix('@') {
        Some(rest) => selector(&mut Reader(rest), known).is_some(),
        None => player(&mut Reader(word)).is_some(),
    }
}

/// A name of at most 16 characters, or a UUID.
fn player(reader: &mut Reader<'_>) -> Option<()> {
    let name = reader.string()?;
    let uuid = || {
        let hex = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_hexdigit());
        name.len() <= 36 && name.split('-').count() == 5 && name.split('-').all(hex)
    };
    let fits = (1..=16).contains(&name.len()) || uuid();
    (reader.0.is_empty() && fits).then_some(())
}

/// What follows the `@`.
fn selector(reader: &mut Reader<'_>, known: KnownType<'_>) -> Option<()> {
    let base = reader.next().filter(|c| "pnraes".contains(*c))?;
    if reader.take('[') {
        let mut written = options::Written::new(base, known);
        loop {
            reader.space();
            if reader.take(']') {
                break;
            }
            let key = reader.string()?;
            reader.space();
            reader.expect('=')?;
            reader.space();
            written.option(&key, reader)?;
            reader.space();
            if !reader.take(',') {
                reader.expect(']')?;
                break;
            }
        }
    }
    reader.0.is_empty().then_some(())
}
