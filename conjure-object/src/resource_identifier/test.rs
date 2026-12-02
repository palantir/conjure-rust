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
use crate::ResourceIdentifier;
use proptest::prelude::*;
use regex::Regex;
use std::sync::OnceLock;

// The regex the parser used before it was hand-rolled, kept verbatim as a differential-testing
// oracle.
fn oracle_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| {
        Regex::new(
            r"(?x)
                ^
                ri
                \.
                ([a-z][a-z0-9\-]*) #service
                \.
                ((?:[a-z0-9][a-z0-9\-]*)?) #instance
                \.
                ([a-z][a-z0-9\-]*) #type
                \.
                ([a-zA-Z0-9_\-\.]+) #locator
                $
            ",
        )
        .unwrap()
    })
}

fn oracle_parse(s: &str) -> Option<(usize, usize, usize)> {
    let captures = oracle_regex().captures(s)?;
    Some((
        captures.get(1).unwrap().end(),
        captures.get(2).unwrap().end(),
        captures.get(3).unwrap().end(),
    ))
}

#[track_caller]
fn assert_agrees(s: &str) {
    let expected = oracle_parse(s);
    let parsed = ResourceIdentifier::new(s).ok();
    let actual = parsed
        .as_ref()
        .map(|r| (r.service_end, r.instance_end, r.type_end));
    assert_eq!(expected, actual, "parsers disagree on {s:?}");

    if let Some(rid) = parsed {
        assert_eq!(rid.as_str(), s);
        let captures = oracle_regex().captures(s).unwrap();
        assert_eq!(rid.service(), captures.get(1).unwrap().as_str());
        assert_eq!(rid.instance(), captures.get(2).unwrap().as_str());
        assert_eq!(rid.type_(), captures.get(3).unwrap().as_str());
        assert_eq!(rid.locator(), captures.get(4).unwrap().as_str());
    }
}

#[test]
fn basic() {
    let rid = ResourceIdentifier::new("ri.service.instance.type.locator.locator").unwrap();
    assert_eq!(rid.service(), "service");
    assert_eq!(rid.instance(), "instance");
    assert_eq!(rid.type_(), "type");
    assert_eq!(rid.locator(), "locator.locator");
}

#[test]
fn empty_instance() {
    let rid = ResourceIdentifier::new("ri.service..type.locator").unwrap();
    assert_eq!(rid.service(), "service");
    assert_eq!(rid.instance(), "");
    assert_eq!(rid.type_(), "type");
    assert_eq!(rid.locator(), "locator");
}

#[test]
fn no_multi_components() {
    assert!(ResourceIdentifier::from_components("a.b", "c", "d", "e").is_err());
    assert!(ResourceIdentifier::from_components("a", "b.c", "d", "e").is_err());
    assert!(ResourceIdentifier::from_components("a", "b", "c.d", "e").is_err());
}

#[test]
fn edge_cases() {
    let cases = [
        // valid
        "ri.a.b.c.d",
        "ri.a..c.d",
        "ri.service.instance.type.locator",
        "ri.a-b.c-d.e-f.g-h",
        "ri.a9..c9.D_9-.x",
        "ri.a.b.c.....",
        "ri.a.b.c.LOCATOR",
        "ri.a.b.c.loc_ator-1.2.3",
        "ri.ri.ri.ri.ri",
        // invalid
        "",
        "ri",
        "ri.",
        "ri...",
        "ri.a.b.c",
        "ri.a.b.c.",
        "ri..b.c.d",
        "ri.a.b..d",
        "ri.a.b.c.d.",
        ".ri.a.b.c.d",
        "ri.a.b.c.d\n",
        "\nri.a.b.c.d",
        "ri.a.b.c.d ",
        "ri.A.b.c.d",
        "ri.a.B.c.d",
        "ri.a.b.C.d",
        "ri.9a.b.c.d",
        "ri.a.b.9c.d",
        "ri.-a.b.c.d",
        "ri.a.-b.c.d",
        "ri.a.b.-c.d",
        "ri.a_b.c.d.e",
        "ri.a.b_c.d.e",
        "ri.a.b.c_d.e",
        "ri.a.b.c.é",
        "ri.é.b.c.d",
        "RI.a.b.c.d",
        "xri.a.b.c.d",
        "ri.a.b.c.d\u{0}",
        "ri.9..c.d",
        "ri.a.9.c.d",
    ];

    for case in cases {
        assert_agrees(case);
    }
}

fn valid_rid() -> impl Strategy<Value = String> {
    (
        "[a-z][a-z0-9\\-]{0,8}",
        "([a-z0-9][a-z0-9\\-]{0,8})?",
        "[a-z][a-z0-9\\-]{0,8}",
        "[a-zA-Z0-9_\\-.]{1,16}",
    )
        .prop_map(|(service, instance, type_, locator)| {
            format!("ri.{service}.{instance}.{type_}.{locator}")
        })
}

// Characters chosen to sit on the boundaries of the grammar's character classes.
const MUTATION_CHARS: &[char] = &[
    '.', '-', '_', 'a', 'z', 'A', 'Z', '0', '9', ' ', '\n', '\0', 'é', '🦀',
];

proptest! {
    #[test]
    fn agrees_on_valid(s in valid_rid()) {
        assert_agrees(&s);
    }

    #[test]
    fn agrees_on_substitution(
        s in valid_rid(),
        index in any::<prop::sample::Index>(),
        c in prop::sample::select(MUTATION_CHARS),
    ) {
        let chars = s.chars().collect::<Vec<_>>();
        let i = index.index(chars.len());
        let mutated = chars
            .iter()
            .enumerate()
            .map(|(j, &existing)| if i == j { c } else { existing })
            .collect::<String>();
        assert_agrees(&mutated);
    }

    #[test]
    fn agrees_on_insertion(
        s in valid_rid(),
        index in any::<prop::sample::Index>(),
        c in prop::sample::select(MUTATION_CHARS),
    ) {
        let chars = s.chars().collect::<Vec<_>>();
        let i = index.index(chars.len() + 1);
        let mut mutated = chars[..i].iter().collect::<String>();
        mutated.push(c);
        mutated.extend(&chars[i..]);
        assert_agrees(&mutated);
    }

    #[test]
    fn agrees_on_deletion(s in valid_rid(), index in any::<prop::sample::Index>()) {
        let chars = s.chars().collect::<Vec<_>>();
        let i = index.index(chars.len());
        let mutated = chars
            .iter()
            .enumerate()
            .filter(|&(j, _)| i != j)
            .map(|(_, &c)| c)
            .collect::<String>();
        assert_agrees(&mutated);
    }

    #[test]
    fn agrees_on_truncation(s in valid_rid(), index in any::<prop::sample::Index>()) {
        let chars = s.chars().collect::<Vec<_>>();
        let i = index.index(chars.len());
        assert_agrees(&chars[..i].iter().collect::<String>());
    }

    #[test]
    fn agrees_on_arbitrary(s in ".*") {
        assert_agrees(&s);
    }

    #[test]
    fn agrees_on_near_miss(s in "ri\\.[a-zA-Z0-9.\\-_]{0,24}") {
        assert_agrees(&s);
    }
}

#[test]
fn deserialize_matches_parse() {
    for case in ["ri.a.b.c.d", "ri.a..c.d", "ri.a.b.c.d.e_f-g", "ri.a.b.c.D"] {
        let json = format!("\"{case}\"");
        let rid = serde_json::from_str::<ResourceIdentifier>(&json).unwrap();
        assert_eq!(rid, ResourceIdentifier::new(case).unwrap());
        assert_eq!(serde_json::to_string(&rid).unwrap(), json);
    }
}

// An escaped string forces serde_json down its owned-`String` path rather than handing out a
// borrowed `&str`.
#[test]
fn deserialize_escaped() {
    let rid = serde_json::from_str::<ResourceIdentifier>(r#""ri.a.b.c.loc-ator""#).unwrap();
    assert_eq!(rid, ResourceIdentifier::new("ri.a.b.c.loc-ator").unwrap());
    assert_eq!(rid.locator(), "loc-ator");
}

// Deserializing through a visitor rather than `String::deserialize` lets the format attach input
// position to the error, and reports the expected type as a rid rather than as a bare string.
#[test]
fn deserialize_error_message() {
    let err = serde_json::from_str::<ResourceIdentifier>(r#""not a rid""#).unwrap_err();
    assert_eq!(
        err.to_string(),
        "invalid value: string \"not a rid\", expected a resource identifier at line 1 column 11",
    );

    let err = serde_json::from_str::<ResourceIdentifier>("5").unwrap_err();
    assert_eq!(
        err.to_string(),
        "invalid type: integer `5`, expected a resource identifier at line 1 column 1",
    );
}
