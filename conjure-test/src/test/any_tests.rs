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
use crate::types::errors::AnyError;
use crate::types::objects::{
    AnyAlias, AnyAliasAlias, AnyFields, AnyListAlias, AnyUnion, NestedAnyFields,
};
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
fn only_declared_any_values_change() {
    assert_eq!(smile_value(&binary()), Value::Binary(b"foobar".to_vec()));
    assert_eq!(smile_value(&AnyAlias(binary())), string("Zm9vYmFy"));
}

/// Values that JSON and binary formats write differently, alongside ones they write the same way.
fn varied() -> Vec<Any> {
    vec![
        binary(),
        Any::new(f64::NAN).unwrap(),
        Any::new(f64::INFINITY).unwrap(),
        Any::new(f64::NEG_INFINITY).unwrap(),
        Any::new(f32::NAN).unwrap(),
        Any::new(0.1f32).unwrap(),
        Any::new(TIED_FLOAT).unwrap(),
        Any::new(-0.0f32).unwrap(),
        Any::new(1.5).unwrap(),
        Any::new(-0.0).unwrap(),
        Any::new(5u128).unwrap(),
        Any::new(-5i128).unwrap(),
        Any::new(i64::MIN).unwrap(),
        Any::new(u64::MAX).unwrap(),
        Any::new("text").unwrap(),
        Any::new(true).unwrap(),
        Any::new(()).unwrap(),
        Any::new(ID).unwrap(),
        Any::new(vec![binary(), Any::new(f32::INFINITY).unwrap()]).unwrap(),
        Any::new(BTreeMap::from([("binary", binary())])).unwrap(),
    ]
}

/// A map inside an `any` whose keys aren't strings, which JSON writes as strings.
fn typed_keys() -> Any {
    let key = |v: Any| (v, Any::new("value").unwrap());
    Any::new(BTreeMap::from([
        key(binary()),
        key(Any::new(f64::NAN).unwrap()),
        key(Any::new(f64::NEG_INFINITY).unwrap()),
        key(Any::new(1.5).unwrap()),
        key(Any::new(0.1f32).unwrap()),
        key(Any::new(7i32).unwrap()),
        key(Any::new(u128::MAX).unwrap()),
        key(Any::new(true).unwrap()),
    ]))
    .unwrap()
}

#[test]
fn non_string_keys_fail_in_every_format() {
    for key in [
        Any::new(()).unwrap(),
        Any::new(vec![1]).unwrap(),
        Any::new(BTreeMap::from([("a", 1)])).unwrap(),
    ] {
        let value = AnyAlias(Any::new(BTreeMap::from([(key.clone(), 1)])).unwrap());
        assert!(conjure_serde::json::to_vec(&value).is_err(), "{key:?}");
        assert!(conjure_serde::smile::to_vec(&value).is_err(), "{key:?}");
        assert!(conjure_serde::cbor::to_vec(&value).is_err(), "{key:?}");
    }
}

fn varied_fields() -> AnyFields {
    // The set check compares Debug text, which depends on map key order, so the set leaves out typed_keys.
    let set = varied();
    let mut varied = varied();
    varied.push(typed_keys());
    AnyFields::builder()
        .any(Any::new(&varied).unwrap())
        .alias_any(AnyAlias(Any::new(&varied).unwrap()))
        .binary(Bytes::from_static(b"foobar"))
        .uuid(ID)
        .double(1.5)
        .optional_any(Any::new(&varied).unwrap())
        .list_any(varied.clone())
        .set_any(set.into_iter().collect::<BTreeSet<_>>())
        .map_any(
            varied
                .iter()
                .enumerate()
                .map(|(i, v)| (i.to_string(), v.clone()))
                .collect::<BTreeMap<_, _>>(),
        )
        .uuid_key_map_any(BTreeMap::from([(ID, Any::new(&varied).unwrap())]))
        .build()
}

fn json_round_trip(value: &AnyFields) -> AnyFields {
    conjure_serde::json::client_from_slice(&conjure_serde::json::to_vec(value).unwrap()).unwrap()
}

/// Set elements that are distinct as `Any` values can share a JSON value, such as `f32` and `f64` NaN, so compare
/// sets as their distinct elements in any order.
fn distinct<T>(values: Vec<T>) -> BTreeSet<String>
where
    T: std::fmt::Debug,
{
    values.iter().map(|v| format!("{v:?}")).collect()
}

#[test]
fn smile_any_values_match_smile_of_json_round_trip() {
    let value = varied_fields();
    let mut expected = object(smile_value(&json_round_trip(&value)));
    let mut actual = object(smile_value(&value));

    let set = |fields: &mut BTreeMap<String, Value>| match fields.remove("setAny") {
        Some(Value::Array(values)) => distinct(values),
        value => panic!("expected an array, got {value:?}"),
    };
    assert_eq!(set(&mut actual), set(&mut expected));
    assert_eq!(actual, expected);
}

#[test]
fn cbor_any_values_match_cbor_of_json_round_trip() {
    use serde_cbor_2::Value as Cbor;

    let cbor = |v: &AnyFields| -> BTreeMap<Cbor, Cbor> {
        match serde_cbor_2::from_slice(&conjure_serde::cbor::to_vec(v).unwrap()).unwrap() {
            Cbor::Map(fields) => fields,
            value => panic!("expected a map, got {value:?}"),
        }
    };
    let value = varied_fields();
    let mut expected = cbor(&json_round_trip(&value));
    let mut actual = cbor(&value);

    let set = |fields: &mut BTreeMap<Cbor, Cbor>| match fields
        .remove(&Cbor::Text("setAny".to_string()))
    {
        Some(Cbor::Array(values)) => distinct(values),
        value => panic!("expected an array, got {value:?}"),
    };
    assert_eq!(set(&mut actual), set(&mut expected));
    assert_eq!(actual, expected);
}

#[test]
fn rust_readers_recover_typed_values_from_smile_any_values() {
    let smile = conjure_serde::smile::to_vec(&any_fields()).unwrap();
    for read in [
        conjure_serde::smile::client_from_slice::<AnyFields>,
        conjure_serde::smile::server_from_slice::<AnyFields>,
    ] {
        let fields = read(&smile).unwrap();
        assert_eq!(
            fields.any().clone().deserialize_into::<Bytes>().unwrap(),
            Bytes::from_static(b"foobar")
        );
        assert!(fields
            .optional_any()
            .unwrap()
            .clone()
            .deserialize_into::<f64>()
            .unwrap()
            .is_nan());
        assert_eq!(
            fields
                .alias_any()
                .0
                .clone()
                .deserialize_into::<f64>()
                .unwrap(),
            f64::NEG_INFINITY
        );
        assert_eq!(
            fields.map_any()["float"]
                .clone()
                .deserialize_into::<f64>()
                .unwrap(),
            1048576.2
        );
    }
}

fn newer_variant<T>(newer: T) -> AnyUnion
where
    T: Serialize,
{
    let smile = conjure_serde::smile::to_vec(&NewerVariant {
        type_: "newer",
        newer,
    })
    .unwrap();
    conjure_serde::smile::client_from_slice(&smile).unwrap()
}

#[test]
fn smile_nested_any_fields_are_json_values() {
    let nested = NestedAnyFields::builder()
        .external_any(binary())
        .alias_alias(AnyAliasAlias(AnyAlias(binary())))
        .union_(newer_variant(ID))
        .list_alias(AnyListAlias(vec![binary()]))
        .nested_list_any(vec![vec![binary()]])
        .map_list_any(BTreeMap::from([("k".to_string(), vec![binary()])]))
        .optional_list_any(vec![binary()])
        .unions(vec![newer_variant(ID), AnyUnion::Any(binary())])
        .build();
    let mut fields = object(smile_value(&nested));

    let strings = Value::Array(vec![string("Zm9vYmFy")]);
    assert_eq!(fields["externalAny"], string("Zm9vYmFy"));
    assert_eq!(fields["listAlias"], strings);
    assert_eq!(fields["aliasAlias"], string("Zm9vYmFy"));
    assert_eq!(
        fields["nestedListAny"],
        Value::Array(vec![Value::Array(vec![string("Zm9vYmFy")])])
    );
    assert_eq!(
        object(fields.remove("mapListAny").unwrap()),
        BTreeMap::from([("k".to_string(), Value::Array(vec![string("Zm9vYmFy")]))])
    );
    assert_eq!(fields["optionalListAny"], strings);

    // Unions nested in objects keep the bytes of their unknown variants.
    let id = Value::Binary(ID.as_bytes().to_vec());
    assert_eq!(object(fields.remove("union").unwrap())["newer"], id);
    let Some(Value::Array(unions)) = fields.remove("unions") else {
        panic!("expected an array");
    };
    let mut unions = unions.into_iter().map(object);
    assert_eq!(unions.next().unwrap()["newer"], id);
    assert_eq!(unions.next().unwrap()["any"], string("Zm9vYmFy"));
}

#[test]
fn smile_any_collection_union_variant_is_json_value() {
    let variant = AnyUnion::ListAny(vec![binary(), Any::new(f64::NAN).unwrap()]);
    assert_eq!(
        object(smile_value(&variant))["listAny"],
        Value::Array(vec![string("Zm9vYmFy"), string("NaN")])
    );
}

#[test]
fn exhaustive_types_match() {
    use crate::exhaustive_types::objects as exhaustive;

    let fields = exhaustive::AnyFields::builder()
        .any(binary())
        .alias_any(exhaustive::AnyAlias(Any::new(f64::NEG_INFINITY).unwrap()))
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
        .build();

    assert_eq!(
        conjure_serde::smile::to_vec(&fields).unwrap(),
        conjure_serde::smile::to_vec(&any_fields()).unwrap()
    );
    assert_eq!(
        object(smile_value(&exhaustive::AnyUnion::Any(binary())))["any"],
        string("Zm9vYmFy")
    );
}

#[test]
fn smile_floats_match_conjure_json() {
    let edge_cases = [
        0.0f32,
        -0.0,
        0.1,
        1.0 / 3.0,
        TIED_FLOAT,
        16777216.0,
        f32::MIN_POSITIVE,
        f32::from_bits(1),
        f32::MAX,
        f32::MIN,
        f32::EPSILON,
    ];
    // A fixed xorshift sequence over bit patterns, so failures are reproducible.
    let mut state = 0x2545_f491u32;
    let sampled = (0..50_000).map(|_| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f32::from_bits(state)
    });

    for float in edge_cases.into_iter().chain(sampled) {
        if !float.is_finite() {
            continue;
        }
        let json = conjure_serde::json::to_string(&float).unwrap();
        let expected: f64 = json.parse().unwrap();
        match smile_value(&AnyAlias(Any::new(float).unwrap())) {
            Value::Double(actual) => assert_eq!(
                actual.to_bits(),
                expected.to_bits(),
                "{float:?} is {json} in JSON"
            ),
            value => panic!("expected a double for {float:?}, got {value:?}"),
        }
    }
}

#[test]
fn smile_error_parameters_are_json_values() {
    let encoded = conjure_error::encode(&AnyError::new(binary()));
    assert_eq!(encoded.parameters()["value"], binary());

    let parameters = |error: Value| match object(error).remove("parameters") {
        Some(parameters) => object(parameters),
        value => panic!("expected parameters, got {value:?}"),
    };
    assert_eq!(
        parameters(smile_value(&encoded)),
        BTreeMap::from([("value".to_string(), string("Zm9vYmFy"))])
    );
    let nan = conjure_error::encode(&AnyError::new(Any::new(f64::NAN).unwrap()));
    assert_eq!(
        parameters(smile_value(&nan)),
        BTreeMap::from([("value".to_string(), string("NaN"))])
    );
    let json = conjure_serde::json::to_string(&encoded).unwrap();
    assert!(
        json.contains(r#""parameters":{"value":"Zm9vYmFy"}"#),
        "{json}"
    );
}
