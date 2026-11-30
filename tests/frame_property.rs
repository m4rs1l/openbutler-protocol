//! Property tests for the frame parser: whatever JSON exists must survive
//! the canonical encode → decode path byte for byte, and no byte sequence
//! may panic the splitter — the parser is the first code that touches
//! hostile input on either door.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use openbutler_protocol::frame::FrameDecoder;
use proptest::prelude::*;
use serde_json::Value;

/// Any JSON value, bounded and finite: scalar leaves (including a literal
/// newline and non-ASCII text, the bytes that would break a naive
/// splitter), then a recursive step for arrays and objects.
fn json_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(|number| Value::Number(number.into())),
        proptest::string::string_regex("[ -~\n]{0,48}")
            .expect("the class is valid")
            .prop_map(Value::String),
        Just("café-日本".to_owned()).prop_map(Value::String),
    ];
    leaf.prop_recursive(4, 32, 6, |inner| {
        prop_oneof![
            proptest::collection::vec(inner.clone(), 0..5).prop_map(Value::Array),
            proptest::collection::btree_map("[a-z_]{1,6}", inner, 0..5)
                .prop_map(|map| Value::Object(map.into_iter().collect())),
        ]
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// The wire boundary survives every value: a newline inside a string
    /// is escaped, so exactly one frame comes back, with the same bytes.
    #[test]
    fn every_value_round_trips_byte_for_byte(value in json_value()) {
        let canonical = serde_json::to_vec(&value).expect("canonical bytes");
        let mut wire = canonical.clone();
        wire.push(b'\n');

        let mut decoder = FrameDecoder::new(1024 * 1024);
        let frames = decoder.append(&wire).expect("one complete frame");
        prop_assert_eq!(frames.len(), 1);
        prop_assert_eq!(&frames[0], &canonical);

        let decoded: Value = serde_json::from_slice(&frames[0]).expect("valid JSON");
        prop_assert_eq!(decoded, value);
    }

    /// Hostile bytes cannot panic the splitter: the answer is frames or a
    /// limit error, never a crash.
    #[test]
    fn the_splitter_never_panics_on_arbitrary_bytes(
        chunk in proptest::collection::vec(any::<u8>(), 0..256),
    ) {
        let mut decoder = FrameDecoder::new(64 * 1024);
        let _ = decoder.append(&chunk);
    }

    /// Input without a newline never yields a frame; it all waits in the
    /// pending tail, byte for byte.
    #[test]
    fn input_without_newline_never_yields_a_frame(
        head in proptest::collection::vec(any::<u8>(), 0..64),
    ) {
        prop_assume!(!head.contains(&b'\n'));
        let mut decoder = FrameDecoder::new(1024 * 1024);
        let frames = decoder.append(&head).expect("under the cap");
        prop_assert!(frames.is_empty());
        prop_assert_eq!(decoder.pending_bytes(), head.len());
    }
}
