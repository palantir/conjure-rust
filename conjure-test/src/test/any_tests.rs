// Copyright 2026 Palantir Technologies, Inc.
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.
use crate::types::objects::{AnyAlias, AnyFields, AnyUnion};
use conjure_http::client::conjure::AnyRequestSerializer;
use conjure_http::client::{ConjureRuntime, RequestBody, SerializeRequest, SmileEncoding};
use conjure_object::{Any, Bytes, Uuid};
use serde::Serialize;
use serde_bytes::ByteBuf;
use serde_smile::value::Value;
use std::collections::{BTreeMap, BTreeSet};

const ID: Uuid = Uuid::from_u128(0x550e8400_e29b_41d4_a716_446655440000);

/// Exactly halfway between 1048576.2 and 1048576.3, which float formatters can break either way.
#[allow(clippy::excessive_precision)]
const TIED_FLOAT: f32 = 1048576.25;

fn binary() -> Any {
    Any::new(ByteBuf::from(b"foobar".to_vec())).unwrap()
}

fn smile_value<T>(value: &T) -> Value
where
    T: Serialize,
{
    serde_smile::from_slice(&conjure_serde::smile::to_vec(value).unwrap()).unwrap()
}

fn string(s: &str) -> Value {
    Value::String(s.to_string())
}

fn object(value: Value) -> BTreeMap<String, Value> {
    match value {
        Value::Object(fields) => fields.into_iter().collect(),
        value => panic!("expected an object, got {value:?}"),
    }
}

fn any_fields() -> AnyFields {
    AnyFields::builder()
        .any(binary())
        .alias_any(AnyAlias(Any::new(f64::NEG_INFINITY).unwrap()))
        .binary(Bytes::from_static(b"foobar"))
        .uuid(ID)
        .double(f64::NAN)
        .optional_any(Any::new(f64::NAN).unwrap())
        .list_any(vec![
            Any::new(f64::INFINITY).unwrap(),
            Any::new(vec![binary()]).unwrap(),
        ])
        .set_any(BTreeSet::from([binary()]))
        .map_any(BTreeMap::from([(
            "float".to_string(),
            Any::new(TIED_FLOAT).unwrap(),
        )]))
        .uuid_key_map_any(BTreeMap::from([(ID, binary())]))
        .build()
}

#[test]
fn smile_any_fields_are_json_values() {
    let mut fields = object(smile_value(&any_fields()));

    assert_eq!(fields["any"], string("Zm9vYmFy"));
    assert_eq!(fields["optionalAny"], string("NaN"));
    assert_eq!(
        fields["listAny"],
        Value::Array(vec![
            string("Infinity"),
            Value::Array(vec![string("Zm9vYmFy")])
        ])
    );
    assert_eq!(fields["setAny"], Value::Array(vec![string("Zm9vYmFy")]));
    // Conjure JSON writes the float as 1048576.2, and Rust's Display would write 1048576.3.
    assert_eq!(
        object(fields.remove("mapAny").unwrap()),
        BTreeMap::from([("float".to_string(), Value::Double(1048576.2))])
    );
    assert_eq!(
        object(fields.remove("uuidKeyMapAny").unwrap()),
        BTreeMap::from([(ID.to_string(), string("Zm9vYmFy"))])
    );
    assert_eq!(fields["aliasAny"], string("-Infinity"));
}

#[test]
fn smile_typed_fields_are_unchanged() {
    let fields = object(smile_value(&any_fields()));

    assert_eq!(fields["binary"], Value::Binary(b"foobar".to_vec()));
    assert_eq!(fields["uuid"], Value::Binary(ID.as_bytes().to_vec()));
    assert!(matches!(fields["double"], Value::Double(v) if v.is_nan()));
}

#[test]
fn json_any_fields_are_unchanged() {
    let json = conjure_serde::json::to_string(&any_fields()).unwrap();
    let expected = format!(
        r#"{{"any":"Zm9vYmFy","optionalAny":"NaN","listAny":["Infinity",["Zm9vYmFy"]],"setAny":["Zm9vYmFy"],"mapAny":{{"float":1048576.2}},"uuidKeyMapAny":{{"{ID}":"Zm9vYmFy"}},"aliasAny":"-Infinity","binary":"Zm9vYmFy","uuid":"{ID}","double":"NaN"}}"#
    );
    assert_eq!(json, expected);
}

#[test]
fn smile_any_union_variant_is_json_value() {
    assert_eq!(
        object(smile_value(&AnyUnion::Any(binary()))),
        BTreeMap::from([
            ("type".to_string(), string("any")),
            ("any".to_string(), string("Zm9vYmFy")),
        ])
    );
    assert_eq!(
        object(smile_value(&AnyUnion::Binary(Bytes::from_static(
            b"foobar"
        )))),
        BTreeMap::from([
            ("type".to_string(), string("binary")),
            ("binary".to_string(), Value::Binary(b"foobar".to_vec())),
        ])
    );
}

/// A variant from a newer version of `AnyUnion`.
#[derive(Serialize)]
struct NewerVariant<T> {
    #[serde(rename = "type")]
    type_: &'static str,
    #[serde(rename = "newer")]
    newer: T,
}

#[derive(Serialize)]
struct Nested {
    id: Uuid,
}

fn assert_unknown_variant_relays_unchanged<T>(newer: T)
where
    T: Serialize,
{
    let variant = NewerVariant {
        type_: "newer",
        newer,
    };

    let smile = conjure_serde::smile::to_vec(&variant).unwrap();
    let relayed: AnyUnion = conjure_serde::smile::client_from_slice(&smile).unwrap();
    assert!(matches!(relayed, AnyUnion::Unknown(_)));
    assert_eq!(conjure_serde::smile::to_vec(&relayed).unwrap(), smile);

    let cbor = conjure_serde::cbor::to_vec(&variant).unwrap();
    let relayed: AnyUnion = conjure_serde::cbor::client_from_slice(&cbor).unwrap();
    assert!(matches!(relayed, AnyUnion::Unknown(_)));
    assert_eq!(conjure_serde::cbor::to_vec(&relayed).unwrap(), cbor);
}

#[test]
fn unknown_union_variants_relay_unchanged() {
    assert_unknown_variant_relays_unchanged(ID);
    assert_unknown_variant_relays_unchanged(Bytes::from_static(&[1, 2, 3, 4]));
    assert_unknown_variant_relays_unchanged(f64::NAN);
    assert_unknown_variant_relays_unchanged(Nested { id: ID });
}

#[test]
fn smile_any_request_body_is_json_value() {
    let runtime = ConjureRuntime::builder()
        .request_encoding(SmileEncoding)
        .build();
    let body =
        <AnyRequestSerializer as SerializeRequest<'_, _, Vec<u8>>>::serialize(&runtime, binary())
            .unwrap();
    let RequestBody::Fixed(smile) = body else {
        panic!("expected a fixed body");
    };
    assert_eq!(
        serde_smile::from_slice::<Value>(&smile).unwrap(),
        string("Zm9vYmFy")
    );
}
