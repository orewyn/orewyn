//! Every request and reply reads back as written.

use orewyn_shared::world::db::{Output, Reply, Request, Statement, Value, decode, encode};
use proptest::prelude::*;

fn value() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::Int),
        (-1e300..1e300f64).prop_map(Value::Real),
        ".{0,12}".prop_map(Value::Text),
        prop::collection::vec(any::<u8>(), 0..12).prop_map(Value::Bytes),
    ]
}

proptest! {
    #[test]
    fn a_request_and_a_reply_round_trip(
        sql in ".{0,30}",
        params in prop::collection::vec(value(), 0..6),
        expect in any::<Option<u64>>(),
    ) {
        let rows = vec![params.clone()];
        let request = Request::Batch(vec![Statement { sql: sql.clone(), params, expect }]);
        prop_assert_eq!(decode::<Request>(&encode(&request)), Some(request));
        let reply: Reply = Ok(vec![Output { columns: vec![sql], rows, affected: 3 }]);
        prop_assert_eq!(decode::<Reply>(&encode(&reply)), Some(reply));
    }

    #[test]
    fn any_bytes_decode_without_a_panic(bytes in prop::collection::vec(any::<u8>(), 0..64)) {
        let _ = decode::<Request>(&bytes);
        let _ = decode::<Reply>(&bytes);
    }
}
