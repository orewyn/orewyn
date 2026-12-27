use super::*;

/// Feeds `bytes` as a reader would: exactly what each step asks for.
fn read(bytes: &[u8]) -> Result<(usize, Option<SocketAddr>), Invalid> {
    let mut have = 0;
    loop {
        match parse(bytes.get(..have).ok_or(Invalid)?)? {
            Header::Need(n) if n > have => have = n,
            Header::Need(_) => return Err(Invalid),
            Header::Done(source) => return Ok((have, source)),
        }
    }
}

fn v2(command: u8, family: u8, body: &[u8]) -> Vec<u8> {
    let length = u16::try_from(body.len()).unwrap().to_be_bytes();
    [V2_SIGNATURE, &[command, family][..], &length, body].concat()
}

fn addr(text: &str) -> SocketAddr {
    text.parse().unwrap()
}

#[test]
fn version_1_names_the_source_and_leaves_what_follows() {
    let header = "PROXY TCP4 203.0.113.7 10.0.0.1 56324 25565\r\n";
    let bytes = [header.as_bytes(), b"next"].concat();
    assert_eq!(
        read(&bytes),
        Ok((header.len(), Some(addr("203.0.113.7:56324"))))
    );
    let six = b"PROXY TCP6 2001:db8::7 2001:db8::1 1 2\r\n";
    assert_eq!(read(six).unwrap().1, Some(addr("[2001:db8::7]:1")));
    assert_eq!(read(b"PROXY UNKNOWN\r\n").unwrap().1, None);
    assert_eq!(read(b"PROXY UNKNOWN a b c\r\n").unwrap().1, None);
}

#[test]
fn version_2_names_the_source_and_skips_extensions() {
    let four = [203, 0, 113, 7, 10, 0, 0, 1, 0xdc, 0x04, 0x63, 0xdd, 9, 9];
    let bytes = v2(0x21, 0x11, &four);
    assert_eq!(
        read(&bytes),
        Ok((bytes.len(), Some(addr("203.0.113.7:56324"))))
    );
    let mut six = [0; 36];
    six[0] = 0x20;
    six[33] = 7;
    assert_eq!(
        read(&v2(0x21, 0x21, &six)).unwrap().1,
        Some(addr("[2000::]:7"))
    );
    assert_eq!(read(&v2(0x20, 0x00, &[])).unwrap().1, None);
    assert_eq!(read(&v2(0x21, 0x00, &[1, 2])).unwrap().1, None);
}

#[test]
fn what_is_no_header_is_refused() {
    let long = [b"PROXY UNKNOWN ".as_slice(), &[b'a'; 100]].concat();
    for bytes in [
        b"\x10\x00".as_slice(),
        b"PROXZ",
        b"PROXY TCP4 2001:db8::7 10.0.0.1 1 2\r\n",
        b"PROXY TCP4 203.0.113.7 10.0.0.1 1\r\n",
        b"PROXY TCP4 203.0.113.7 10.0.0.1 1 2 3\r\n",
        b"PROXY TCP4 203.0.113.7 10.0.0.1 70000 2\r\n",
        b"PROXY UDP4 203.0.113.7 10.0.0.1 1 2\r\n",
        b"\r\n\r\nno",
        &long,
        &v2(0x31, 0x11, &[0; 12]),
        &v2(0x22, 0x11, &[0; 12]),
        &v2(0x21, 0x12, &[0; 12]),
        &v2(0x21, 0x11, &[0; 11]),
        &v2(0x21, 0x11, &[0; V2_MAX_BODY + 1]),
    ] {
        assert_eq!(read(bytes), Err(Invalid), "{bytes:?}");
    }
}

proptest::proptest! {
    #[test]
    fn any_bytes_are_a_header_or_refused(
        bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..160),
        command in 0x1f..0x23_u8,
        family in proptest::sample::select(vec![0x00_u8, 0x11, 0x21, 0x31]),
    ) {
        for input in [
            bytes.clone(),
            [b"PROXY TCP4 ", bytes.as_slice(), b"\r\n"].concat(),
            v2(command, family, &bytes),
        ] {
            let _ = parse(&input);
            let _ = read(&input);
        }
    }
}
