//! The courses that every door has to pass, `courses/*.json`.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use common::course::{courses, packed};
use karyo::creature::wire::{Wire, WireError};
use serde_json::Value;

#[test]
fn it_answers_as_the_courses_say() {
    let mut seen = 0;
    for (path, steps) in courses() {
        let mut wire = None;
        for (at, step) in steps.iter().enumerate() {
            let (what, given) = step.iter().next().unwrap();
            let given = match given {
                Value::Null => Vec::new(),
                given => packed(given),
            };
            let (out, how) = match (what.as_str(), &mut wire) {
                ("open", wire) => match Wire::open(&given) {
                    Ok((one, point)) => {
                        *wire = Some(one);
                        (point, Ok(()))
                    }
                    Err(why) => (Vec::new(), Err(why)),
                },
                ("start", Some(wire)) => match wire.start(&given) {
                    Ok(out) => (out, Ok(())),
                    Err(why) => (Vec::new(), Err(why)),
                },
                ("step", Some(wire)) => wire.step(&given),
                ("look", Some(wire)) => (wire.look(), Ok(())),
                _ => panic!("{path}: what is {what}?"),
            };
            let which = how
                .as_ref()
                .err()
                .and_then(WireError::at)
                .map(|at| at as u64);
            assert_eq!(which, step.get("at").and_then(Value::as_u64), "{path} {at}: which input");
            let fails = match how {
                Ok(()) => None,
                Err(WireError::Misuse { .. }) => Some("misuse"),
                Err(WireError::Unreadable { .. }) => Some("unreadable"),
            };
            assert_eq!(fails, step.get("fails").map(|how| how.as_str().unwrap()), "{path} {at}");
            let expected = step.get("out").map(packed).unwrap_or_default();
            assert!(out == expected, "{path}, step {at}: {}", String::from_utf8_lossy(&out));
            seen += 1;
        }
    }
    assert!(seen > 100, "only {seen} steps");
}

/// What a packer of another language may make of the 1 in `"request": 1`.
#[test]
fn a_number_is_read_in_every_form() {
    let step = |request: &[u8]| {
        let (mut wire, _) = Wire::open(b"\xc0").unwrap();
        wire.start(b"\xc0").unwrap();
        let hello = br#"[{"type": "event", "content": "Hello."}]"#;
        wire.step(&packed(&serde_json::from_slice(hello).unwrap()))
            .1
            .unwrap();
        let done = [b"\x91\x82\xa4type\xaamodel_done\xa7request", request].concat();
        wire.step(&done).1.map(|()| wire.look().contains(&0xc3))
    };
    for one in [
        &b"\x01"[..],
        b"\xcc\x01",
        b"\xcd\0\x01",
        b"\xce\0\0\0\x01",
        b"\xcf\0\0\0\0\0\0\0\x01",
        b"\xd0\x01",
        b"\xd1\0\x01",
        b"\xd2\0\0\0\x01",
        b"\xd3\0\0\0\0\0\0\0\x01",
        b"\xca\x3f\x80\0\0",
        b"\xcb\x3f\xf0\0\0\0\0\0\0",
    ] {
        assert_eq!(step(one), Ok(false), "{one:x?}: the turn is not over");
    }
    for one in [
        &b"\xff"[..],
        b"\xd0\xff",
        b"\xcb\x3f\xf8\0\0\0\0\0\0",
        b"\xcb\x7f\xf8\0\0\0\0\0\0",
        b"\xa11",
    ] {
        assert!(matches!(step(one), Err(WireError::Unreadable { .. })), "{one:x?} was taken");
    }
}

/// The names in `docs/format.md` behind this heading.
fn names(heading: &str) -> BTreeSet<String> {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/format.md");
    let text = fs::read_to_string(page).unwrap().replace('\r', "");
    let part = text.split(heading).nth(1).expect(heading);
    let part = part.split("\n## ").next().unwrap();
    let rows = part.lines().filter_map(|line| line.strip_prefix("| `"));
    rows.map(|row| row.split('`').next().unwrap().to_string())
        .collect()
}

#[test]
fn the_courses_and_the_docs_have_every_input_and_want() {
    let (mut inputs, mut wants) = (BTreeSet::new(), BTreeSet::new());
    let types = |all: &Value, to: &mut BTreeSet<String>| {
        let all = all.as_array().into_iter().flatten();
        to.extend(all.map(|one| one["type"].as_str().unwrap().to_string()));
    };
    for (_, steps) in courses() {
        for step in steps {
            if let (Some(all), true) = (step.get("step"), step.get("fails").is_none()) {
                types(all, &mut inputs);
            }
            if let (Some(out), None) = (step.get("out"), step.get("look")) {
                types(out, &mut wants);
            }
        }
    }
    assert_eq!(inputs, names("\n## Inputs\n"));
    assert_eq!(wants, names("\n## Wants\n"));
}
