//! Checks the Rust types against the schemas and examples shared by all clients.
#![allow(clippy::unwrap_used)] // A panic is how a test fails.

use std::{fs, path::Path};

use dexile_core::protocol::{
    ClientMessage, Envelope, ErrorCode, HostMessage, MAX_MESSAGE, MAX_UNAUTHENTICATED_MESSAGE,
    ParseError,
};
use dexile_platform::Key;
use serde_json::Value;

fn read(path: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../protocol");
    serde_json::from_str(&fs::read_to_string(root.join(path)).unwrap()).unwrap()
}

fn examples(name: &str) -> Vec<(String, Value)> {
    let list = read(&format!("examples/v1/{name}.json"));
    let list = list.as_array().unwrap();
    assert!(!list.is_empty());
    list.iter()
        .map(|e| (e["name"].as_str().unwrap().to_owned(), e["message"].clone()))
        .collect()
}

macro_rules! side_tests {
    ($module:ident, $message:ty, $side:literal) => {
        mod $module {
            use super::*;

            #[test]
            fn accepts_and_round_trips_valid_examples() {
                for (name, json) in examples(concat!($side, "-valid")) {
                    let parsed = Envelope::<$message>::parse(&json.to_string(), MAX_MESSAGE)
                        .unwrap_or_else(|error| panic!("{name}: {error}"));
                    let written: Value = serde_json::from_str(&parsed.to_json().unwrap()).unwrap();
                    assert_eq!(written, json, "{name}");
                }
            }

            #[test]
            fn rejects_invalid_examples() {
                for (name, json) in examples(concat!($side, "-invalid")) {
                    let result = Envelope::<$message>::parse(&json.to_string(), MAX_MESSAGE);
                    assert!(result.is_err(), "accepted: {name}");
                }
            }

            #[test]
            fn covers_every_schema_message() {
                let schema = read(concat!("schemas/v1/", $side, "-message.schema.json"));
                let expected: Vec<_> = schema["oneOf"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|entry| entry["title"].as_str().unwrap())
                    .collect();
                assert_eq!(<$message>::TYPES, expected);
            }
        }
    };
}

side_tests!(client, ClientMessage, "client");
side_tests!(host, HostMessage, "host");

#[test]
fn enums_match_the_schemas() {
    let common = read("schemas/v1/common.schema.json");
    for code in common["$defs"]["error_code"]["enum"].as_array().unwrap() {
        serde_json::from_value::<ErrorCode>(code.clone()).unwrap();
    }
    let input = read("schemas/v1/input.schema.json");
    let keys = &input["$defs"]["keyboard.key"]["properties"]["key"]["enum"];
    for key in keys.as_array().unwrap() {
        serde_json::from_value::<Key>(key.clone()).unwrap();
    }
}

fn parse(text: &str) -> Result<Envelope<ClientMessage>, ParseError> {
    Envelope::<ClientMessage>::parse(text, MAX_UNAUTHENTICATED_MESSAGE)
}

#[test]
fn rejects_what_json_examples_cannot_express() {
    let invalid_payload = Err(ParseError::InvalidPayload("pointer.move"));
    for payload in [
        "[1,2]",
        r#"{"dx":1,"dx":2,"dy":0}"#,
        r#"{"dx":1e99,"dy":0}"#,
        "null",
    ] {
        let text = format!(r#"{{"v":1,"type":"pointer.move","payload":{payload}}}"#);
        assert_eq!(parse(&text), invalid_payload, "{payload}");
    }
    for text in [
        "",
        "{",
        r#"[1,"heartbeat","r1",null,{}]"#,
        r#"{"v":1,"type":"heartbeat","id":null,"payload":{}}"#,
        r#"{"v":1,"type":"heartbeat","id":"r1","payload":{}} trailing"#,
        r#"{"v":1,"type":"keyboard.text","id":"r1","payload":{"text":"\ud800"}}"#,
    ] {
        assert!(parse(text).is_err(), "accepted: {text}");
    }
}

#[test]
fn size_limit_is_checked_first() {
    let text = "x".repeat(MAX_UNAUTHENTICATED_MESSAGE + 1);
    assert_eq!(parse(&text), Err(ParseError::TooLarge));
    assert_eq!(
        ErrorCode::from(ParseError::TooLarge),
        ErrorCode::MessageTooLarge
    );
}

#[test]
fn debug_output_and_errors_hide_content() {
    let marker = "s3cret-marker";
    let text =
        format!(r#"{{"v":1,"type":"keyboard.text","id":"r1","payload":{{"text":"{marker}"}}}}"#);
    assert!(!format!("{:?}", parse(&text).unwrap()).contains(marker));

    let bad = text.replace(r#""text""#, &format!(r#""{marker}""#));
    let error = parse(&bad).unwrap_err();
    assert!(!format!("{error} {error:?}").contains(marker));
}
