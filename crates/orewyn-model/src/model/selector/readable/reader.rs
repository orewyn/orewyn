//! The words of a selector, as vanilla's `StringReader` takes them.

/// What is left to read.
pub(super) struct Reader<'a>(pub &'a str);

impl<'a> Reader<'a> {
    pub(super) fn next(&mut self) -> Option<char> {
        let c = self.0.chars().next()?;
        self.0 = &self.0[c.len_utf8()..];
        Some(c)
    }

    pub(super) fn take(&mut self, c: char) -> bool {
        let rest = self.0.strip_prefix(c);
        self.0 = rest.unwrap_or(self.0);
        rest.is_some()
    }

    pub(super) fn expect(&mut self, c: char) -> Option<()> {
        self.take(c).then_some(())
    }

    pub(super) fn space(&mut self) {
        self.0 = self.0.trim_start_matches(' ');
    }

    /// The characters that pass, which may be none.
    pub(super) fn run(&mut self, pass: impl Fn(char) -> bool) -> &'a str {
        let end = self.0.find(|c| !pass(c)).unwrap_or(self.0.len());
        let (run, rest) = self.0.split_at(end);
        self.0 = rest;
        run
    }

    pub(super) fn word(&mut self) -> &'a str {
        self.run(|c| c.is_ascii_alphanumeric() || "_.+-".contains(c))
    }

    /// A word, or a text in quotes with `\` before a quote or a backslash.
    pub(super) fn string(&mut self) -> Option<String> {
        let Some(quote @ ('"' | '\'')) = self.0.chars().next() else {
            return Some(self.word().to_owned());
        };
        self.next();
        let mut text = String::new();
        loop {
            match self.next()? {
                '\\' => text.push(self.next().filter(|&c| c == quote || c == '\\')?),
                c if c == quote => return Some(text),
                c => text.push(c),
            }
        }
    }

    /// The text of a number: digits, `.` and `-`, up to a `..` of a range.
    pub(super) fn number(&mut self) -> &'a str {
        let start = self.0;
        while !self.0.starts_with("..")
            && self
                .0
                .starts_with(|c: char| c.is_ascii_digit() || c == '.' || c == '-')
        {
            self.next();
        }
        &start[..start.len() - self.0.len()]
    }
}
