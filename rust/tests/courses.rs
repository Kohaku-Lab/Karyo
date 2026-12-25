//! The courses that every door has to pass, `courses/*.json`, and bytes that nobody should have
//! sent.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use common::Dice;
use karyo::creature::vocab::Packer;
use karyo::creature::wire::{Wire, WireError};
use serde_json::{Map, Value};

fn pack(one: &Value, to: &mut Vec<u8>) {
    match one {
        Value::Null => Packer(to).nil(),
        Value::Bool(value) => Packer(to).bool(*value),
        Value::Number(value) => match (value.as_u64(), value.as_i64()) {
            (Some(value), _) => Packer(to).uint(value),
            (_, Some(value)) => Packer(to).int(value),
            _ => Packer(to).float(value.as_f64().unwrap()),
        },
        Value::String(value) => Packer(to).str(value),
        Value::Array(all) => {
            Packer(to).list(all.len());
            all.iter().for_each(|one| pack(one, to));
        }
        Value::Object(all) => match all.iter().next() {
            Some((name, Value::String(hex))) if name == "$bytes" => {
                let byte = |at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
                let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(byte).collect();
                Packer(to).bin(&bytes);
            }
            Some((name, inside)) if name == "$packed" => Packer(to).bin(&packed(inside)),
            _ => {
                Packer(to).map(all.len());
                for (name, one) in all {
                    Packer(to).str(name);
                    pack(one, to);
                }
            }
        },
    }
}

fn packed(one: &Value) -> Vec<u8> {
    let mut bytes = Vec::new();
    pack(one, &mut bytes);
    bytes
}

fn courses() -> Vec<(String, Vec<Map<String, Value>>)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../courses");
    let mut found = Vec::new();
    for file in fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|end| end == "json") {
            let text = fs::read_to_string(&path).unwrap();
            let course: Value = serde_json::from_str(&text).unwrap();
            let steps = course["steps"].as_array().unwrap().iter();
            let steps = steps.map(|step| step.as_object().unwrap().clone());
            found.push((path.display().to_string(), steps.collect()));
        }
    }
    found
}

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
            let fails = match how {
                Ok(()) => None,
                Err(WireError::Misuse(_)) => Some("misuse"),
                Err(WireError::Unreadable(_)) => Some("unreadable"),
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
        assert!(matches!(step(one), Err(WireError::Unreadable(_))), "{one:x?} was taken");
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

#[test]
fn bytes_that_nobody_should_have_sent_break_nothing() {
    let good: Vec<Vec<u8>> = courses()
        .iter()
        .flat_map(|(_, steps)| steps.iter())
        .filter_map(|step| step.get("step").or(step.get("open")))
        .map(packed)
        .collect();
    let mut dice = Dice::new(7);
    let mut taken = 0;
    for _ in 0..3_000 {
        let options = dice.of(&[
            &b""[..],
            b"\x81\xa4rows\x90",
            b"\x82\xa6choose\xc3\xa7compose\xc3",
        ]);
        let mut wire = Wire::open(options).unwrap().0;
        for _ in 0..12 {
            let mut bytes = good[dice.roll(good.len() as u64) as usize].clone();
            for _ in 0..dice.roll(4) {
                let at = dice.roll(bytes.len().max(1) as u64) as usize;
                match dice.roll(3) {
                    0 => bytes.truncate(at),
                    1 if at < bytes.len() => bytes[at] = dice.roll(256) as u8,
                    _ => bytes.insert(at.min(bytes.len()), dice.roll(256) as u8),
                }
            }
            taken += wire.step(&bytes).1.is_ok() as usize;
            let _ = Wire::open(&bytes);
        }
        wire.look();
    }
    assert!(taken > 1_000, "only {taken} steps were taken in");
}
