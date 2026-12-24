//! The shared body of the fuzz targets: one per state and direction.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// Defines a fuzz target for the generated `Any` enum of one state and
/// direction. The input is a packet ID as a VarInt, then a body. A body
/// that decodes must encode to bytes that decode and encode to the same
/// bytes. Bytes are compared, not values, because NaN floats are not equal
/// to themselves.
#[macro_export]
macro_rules! packet_target {
    ($any:ty) => {
        libfuzzer_sys::fuzz_target!(|data: &[u8]| {
            let mut input = data;
            let Ok(id) = orewyn::protocol::read_varint(&mut input) else {
                return;
            };
            let Ok(packet) = <$any>::decode(id, input) else {
                return;
            };
            let mut body = Vec::new();
            packet.encode_body(&mut body);
            let again = match <$any>::decode(packet.id(), &body) {
                Ok(again) => again,
                Err(e) => panic!("re-encoded {} does not decode: {e}", packet.name()),
            };
            let mut body_again = Vec::new();
            again.encode_body(&mut body_again);
            assert_eq!(body, body_again, "re-encoding {} changed it", packet.name());
        });
    };
}
