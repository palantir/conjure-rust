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

//! Compares the hand-rolled resource identifier parser against the regex implementation it
//! replaced, in both time and allocation count.

use conjure_object::ResourceIdentifier;
use regex::Regex;
use serde::de::{self, Deserialize, Deserializer, Unexpected};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

static ALLOCS: AtomicU64 = AtomicU64::new(0);

struct CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

// The implementation as of conjure-object 5.21.0, kept as the baseline.
mod legacy {
    use super::*;

    fn parse_regex() -> &'static Regex {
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

    // Mirrors the shape of the real struct so the baseline allocates the same way, even though
    // the bench only reads one field.
    #[allow(dead_code)]
    pub struct LegacyRid {
        pub rid: String,
        pub service_end: usize,
        pub instance_end: usize,
        pub type_end: usize,
    }

    pub fn parse(s: &str) -> Option<LegacyRid> {
        let captures = parse_regex().captures(s)?;
        Some(LegacyRid {
            rid: s.to_string(),
            service_end: captures.get(1).unwrap().end(),
            instance_end: captures.get(2).unwrap().end(),
            type_end: captures.get(3).unwrap().end(),
        })
    }

    impl<'de> Deserialize<'de> for LegacyRid {
        fn deserialize<D>(d: D) -> Result<LegacyRid, D::Error>
        where
            D: Deserializer<'de>,
        {
            let s = String::deserialize(d)?;
            parse(&s).ok_or_else(|| {
                de::Error::invalid_value(Unexpected::Str(&s), &"a resource identifier")
            })
        }
    }
}

struct Measurement {
    nanos_per_op: f64,
    allocs_per_op: f64,
}

fn measure<T>(iters: u64, mut f: impl FnMut() -> T) -> Measurement {
    for _ in 0..iters / 10 + 1 {
        black_box(f());
    }

    let allocs_before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..iters {
        black_box(f());
    }
    let elapsed = start.elapsed();
    let allocs = ALLOCS.load(Ordering::Relaxed) - allocs_before;

    Measurement {
        nanos_per_op: elapsed.as_nanos() as f64 / iters as f64,
        allocs_per_op: allocs as f64 / iters as f64,
    }
}

fn compare<T, U>(name: &str, iters: u64, baseline: impl FnMut() -> T, current: impl FnMut() -> U) {
    let baseline = measure(iters, baseline);
    let current = measure(iters, current);

    println!("{name}");
    println!(
        "  regex       {:8.1} ns/op  {:5.2} allocs/op",
        baseline.nanos_per_op, baseline.allocs_per_op,
    );
    println!(
        "  hand-rolled {:8.1} ns/op  {:5.2} allocs/op   {:.1}x",
        current.nanos_per_op,
        current.allocs_per_op,
        baseline.nanos_per_op / current.nanos_per_op,
    );
}

fn main() {
    let iters = 1_000_000;

    let rid = "ri.ontology.main.property-type.a7f3c1e2-4b5d-4e8f-9a0b-1c2d3e4f5a6b";
    compare(
        &format!("parse valid    {rid:?}"),
        iters,
        || legacy::parse(black_box(rid)).map(|r| r.service_end),
        || {
            ResourceIdentifier::new(black_box(rid))
                .ok()
                .map(|r| r.service().len())
        },
    );

    let invalid = "ri.ontology.main.property-type";
    compare(
        &format!("parse invalid  {invalid:?}"),
        iters,
        || legacy::parse(black_box(invalid)).is_some(),
        || ResourceIdentifier::new(black_box(invalid)).is_ok(),
    );

    let long = format!("ri.ontology.main.dataset.{}", "a.b-c_d".repeat(32));
    compare(
        "parse valid    (long locator)",
        iters / 4,
        || legacy::parse(black_box(&long)).map(|r| r.type_end),
        || {
            ResourceIdentifier::new(black_box(&long))
                .ok()
                .map(|r| r.type_().len())
        },
    );

    let json = format!("\"{rid}\"");
    compare(
        "deserialize    (serde_json, unescaped)",
        iters,
        || {
            serde_json::from_str::<legacy::LegacyRid>(black_box(&json))
                .ok()
                .map(|r| r.service_end)
        },
        || {
            serde_json::from_str::<ResourceIdentifier>(black_box(&json))
                .ok()
                .map(|r| r.service().len())
        },
    );

    let escaped_json = "\"ri.ontology.main.property-type.a7f3c1e2\\u002D4b5d\"";
    compare(
        "deserialize    (serde_json, escaped)",
        iters,
        || {
            serde_json::from_str::<legacy::LegacyRid>(black_box(escaped_json))
                .ok()
                .map(|r| r.service_end)
        },
        || {
            serde_json::from_str::<ResourceIdentifier>(black_box(escaped_json))
                .ok()
                .map(|r| r.service().len())
        },
    );
}
