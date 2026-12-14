// Copyright 2018 Palantir Technologies, Inc.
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

pub use conjure_macros::DeriveWith;
pub use educe::Educe;
use ordered_float::OrderedFloat;
use serde::de::{self, IntoDeserializer};
use serde::{Deserialize, Serialize};
pub use staged_builder;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::ops::Deref;
use std::str::FromStr;
use std::{fmt, mem};

use crate::any::JsonValue;
use crate::plain::ParseEnumError;
use crate::Any;

pub struct DoubleWrapper<T>(pub T);

impl<T> PartialEq for DoubleWrapper<&T>
where
    T: DoubleOps,
{
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.0.eq(other.0)
    }
}

impl<T> Eq for DoubleWrapper<&T> where T: DoubleOps {}

impl<T> PartialOrd for DoubleWrapper<&T>
where
    T: DoubleOps,
{
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for DoubleWrapper<&T>
where
    T: DoubleOps,
{
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.cmp(other.0)
    }
}

impl<T> Hash for DoubleWrapper<&T>
where
    T: DoubleOps,
{
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state)
    }
}

// FIXME make private
pub trait DoubleOps {
    fn cmp(&self, other: &Self) -> Ordering;

    fn eq(&self, other: &Self) -> bool;

    fn hash<H>(&self, hasher: &mut H)
    where
        H: Hasher;
}

impl DoubleOps for f64 {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        OrderedFloat(*self).cmp(&OrderedFloat(*other))
    }

    #[inline]
    fn eq(&self, other: &Self) -> bool {
        OrderedFloat(*self) == OrderedFloat(*other)
    }

    #[inline]
    fn hash<H>(&self, hasher: &mut H)
    where
        H: Hasher,
    {
        OrderedFloat(*self).hash(hasher)
    }
}

impl<T> DoubleOps for Option<T>
where
    T: DoubleOps,
{
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Some(a), Some(b)) => a.cmp(b),
            (Some(_), None) => Ordering::Greater,
            (None, Some(_)) => Ordering::Less,
            (None, None) => Ordering::Equal,
        }
    }

    #[inline]
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Some(a), Some(b)) => a.eq(b),
            (Some(_), None) | (None, Some(_)) => false,
            (None, None) => true,
        }
    }

    #[inline]
    fn hash<H>(&self, hasher: &mut H)
    where
        H: Hasher,
    {
        mem::discriminant(self).hash(hasher);
        if let Some(v) = self {
            v.hash(hasher);
        }
    }
}

impl<T> DoubleOps for Vec<T>
where
    T: DoubleOps,
{
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        let l = usize::min(self.len(), other.len());

        let lhs = &self[..l];
        let rhs = &other[..l];

        for i in 0..l {
            match lhs[i].cmp(&rhs[i]) {
                Ordering::Equal => {}
                v => return v,
            }
        }

        self.len().cmp(&other.len())
    }

    #[inline]
    fn eq(&self, other: &Self) -> bool {
        if self.len() != other.len() {
            return false;
        }

        for i in 0..self.len() {
            if !self[i].eq(&other[i]) {
                return false;
            }
        }

        true
    }

    #[inline]
    fn hash<H>(&self, hasher: &mut H)
    where
        H: Hasher,
    {
        self.len().hash(hasher);
        for v in self {
            v.hash(hasher);
        }
    }
}

impl<K, V> DoubleOps for BTreeMap<K, V>
where
    K: Eq + Ord + Hash,
    V: DoubleOps,
{
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.iter()
            .map(|(k, v)| (k, DoubleWrapper(v)))
            .cmp(other.iter().map(|(k, v)| (k, DoubleWrapper(v))))
    }

    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.iter()
            .map(|(k, v)| (k, DoubleWrapper(v)))
            .eq(other.iter().map(|(k, v)| (k, DoubleWrapper(v))))
    }

    #[inline]
    fn hash<H>(&self, hasher: &mut H)
    where
        H: Hasher,
    {
        self.len().hash(hasher);
        for (k, v) in self {
            (k, DoubleWrapper(v)).hash(hasher);
        }
    }
}

fn valid_enum_variant(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }

    s.as_bytes()
        .iter()
        .all(|b| matches!(b, b'A'..=b'Z' | b'0'..=b'9' | b'_'))
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct Variant(Box<str>);

impl crate::log_safety::LogSafe for Variant {}

impl Deref for Variant {
    type Target = str;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl fmt::Display for Variant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl FromStr for Variant {
    type Err = ParseEnumError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if valid_enum_variant(s) {
            Ok(Variant(s.into()))
        } else {
            Err(ParseEnumError::new())
        }
    }
}

impl<'de> Deserialize<'de> for Variant {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        struct Visitor;

        impl de::Visitor<'_> for Visitor {
            type Value = Variant;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("an enum variant")
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                v.parse()
                    .map_err(|_| de::Error::invalid_value(de::Unexpected::Str(v), &self))
            }
        }

        deserializer.deserialize_str(Visitor)
    }
}

pub enum UnionField_<T> {
    Type,
    Value(T),
}

impl<'de, T> de::Deserialize<'de> for UnionField_<T>
where
    T: de::Deserialize<'de>,
{
    fn deserialize<D>(d: D) -> Result<UnionField_<T>, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        d.deserialize_str(UnionFieldVisitor(PhantomData))
    }
}

struct UnionFieldVisitor<T>(PhantomData<T>);

impl<'de, T> de::Visitor<'de> for UnionFieldVisitor<T>
where
    T: de::Deserialize<'de>,
{
    type Value = UnionField_<T>;

    fn expecting(&self, fmt: &mut fmt::Formatter) -> fmt::Result {
        fmt.write_str("string")
    }

    fn visit_str<E>(self, value: &str) -> Result<UnionField_<T>, E>
    where
        E: de::Error,
    {
        match value {
            "type" => Ok(UnionField_::Type),
            value => T::deserialize(value.into_deserializer()).map(UnionField_::Value),
        }
    }
}

pub struct UnionTypeField_;

impl<'de> de::Deserialize<'de> for UnionTypeField_ {
    fn deserialize<D>(d: D) -> Result<UnionTypeField_, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        d.deserialize_str(UnionTypeFieldVisitor)
    }
}

struct UnionTypeFieldVisitor;

impl de::Visitor<'_> for UnionTypeFieldVisitor {
    type Value = UnionTypeField_;

    fn expecting(&self, fmt: &mut fmt::Formatter) -> fmt::Result {
        fmt.write_str("type field")
    }

    fn visit_str<E>(self, value: &str) -> Result<UnionTypeField_, E>
    where
        E: de::Error,
    {
        match value {
            "type" => Ok(UnionTypeField_),
            value => Err(E::invalid_value(de::Unexpected::Str(value), &self)),
        }
    }
}

/// Generic version that serializes map keys as strings for Java compatibility.
///
/// Works with any key type that implements `Display` (including UUID aliases).
/// Use this with `#[serde(serialize_with = "conjure_object::private::serialize_map_keys_as_strings")]`
///
/// # Example
/// ```ignore
/// #[derive(Serialize)]
/// struct MyType {
///     #[serde(serialize_with = "conjure_object::private::serialize_map_keys_as_strings")]
///     uuid_alias_map: BTreeMap<UuidAliasExample, String>,
/// }
/// ```
pub fn serialize_map_keys_as_strings<K, V, S>(
    map: &BTreeMap<K, V>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    K: std::fmt::Display,
    V: Serialize,
    S: serde::Serializer,
{
    use serde::ser::SerializeMap;
    let mut ser_map = serializer.serialize_map(Some(map.len()))?;
    for (key, value) in map {
        ser_map.serialize_entry(&key.to_string(), value)?;
    }
    ser_map.end()
}

/// A value declared as a Conjure `any`, or a collection of them.
pub trait AnyJsonValue {
    /// Serializes the value as its JSON value, as the Conjure spec requires for `any` values in binary formats.
    fn serialize_json<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer;
}

impl AnyJsonValue for Any {
    #[inline]
    fn serialize_json<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        JsonValue(self).serialize(serializer)
    }
}

impl<T> AnyJsonValue for &T
where
    T: ?Sized + AnyJsonValue,
{
    #[inline]
    fn serialize_json<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        (**self).serialize_json(serializer)
    }
}

impl<T> AnyJsonValue for [T]
where
    T: AnyJsonValue,
{
    fn serialize_json<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.collect_seq(self.iter().map(AnyAsJson))
    }
}

impl<T> AnyJsonValue for Option<T>
where
    T: AnyJsonValue,
{
    fn serialize_json<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Some(value) => serializer.serialize_some(&AnyAsJson(value)),
            None => serializer.serialize_none(),
        }
    }
}

impl<T> AnyJsonValue for Vec<T>
where
    T: AnyJsonValue,
{
    #[inline]
    fn serialize_json<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.as_slice().serialize_json(serializer)
    }
}

impl<T> AnyJsonValue for BTreeSet<T>
where
    T: AnyJsonValue,
{
    fn serialize_json<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.collect_seq(self.iter().map(AnyAsJson))
    }
}

impl<K, V> AnyJsonValue for BTreeMap<K, V>
where
    K: Serialize,
    V: AnyJsonValue,
{
    fn serialize_json<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.collect_map(self.iter().map(|(k, v)| (k, AnyAsJson(v))))
    }
}

/// Serializes a value declared as a Conjure `any`, or a collection of them, as its JSON value.
pub struct AnyAsJson<'a, T>(pub &'a T)
where
    T: ?Sized;

impl<T> Serialize for AnyAsJson<'_, T>
where
    T: ?Sized + AnyJsonValue,
{
    #[inline]
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.0.serialize_json(serializer)
    }
}

/// Serializes a value declared as a Conjure `any`, or a collection of them, as its JSON value.
///
/// Use this with `#[serde(serialize_with = "conjure_object::private::serialize_any_as_json")]`.
#[inline]
pub fn serialize_any_as_json<T, S>(value: &T, serializer: S) -> Result<S::Ok, S::Error>
where
    T: ?Sized + AnyJsonValue,
    S: serde::Serializer,
{
    value.serialize_json(serializer)
}

/// Combines [`serialize_map_keys_as_strings`] and [`serialize_any_as_json`] for maps with UUID keys and `any` values.
pub fn serialize_any_map_keys_as_strings<K, V, S>(
    map: &BTreeMap<K, V>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    K: std::fmt::Display,
    V: AnyJsonValue,
    S: serde::Serializer,
{
    serializer.collect_map(map.iter().map(|(k, v)| (k.to_string(), AnyAsJson(v))))
}
