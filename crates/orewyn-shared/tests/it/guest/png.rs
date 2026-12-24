//! The icon helper makes a PNG that a real decoder accepts.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn_shared::guest::png::gradient_64;

#[test]
fn the_icon_decodes_as_64_by_64() {
    for hue in [0, 10, 255] {
        let bytes = gradient_64(hue);
        let decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
        let mut reader = decoder.read_info().unwrap();
        let info = reader.info();
        assert_eq!((info.width, info.height), (64, 64));
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut buf).unwrap();
        assert_eq!(frame.width, 64);
        assert!(bytes.len() < 12 * 1024, "{} bytes", bytes.len());
    }
}

#[test]
fn different_hues_give_different_icons() {
    assert_ne!(gradient_64(0), gradient_64(1));
}
