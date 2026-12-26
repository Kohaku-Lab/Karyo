//! The files of `courses/`, and JSON as the bytes it stands for.

use std::fs;
use std::path::Path;

use karyo::creature::vocab::Packer;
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

pub fn packed(one: &Value) -> Vec<u8> {
    let mut bytes = Vec::new();
    pack(one, &mut bytes);
    bytes
}

pub fn courses() -> Vec<(String, Vec<Map<String, Value>>)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../courses");
    let mut found = Vec::new();
    // Those of `loop` are for the doors that take bytes.
    let files = fs::read_dir(&folder).unwrap();
    for file in files.chain(fs::read_dir(folder.join("loop")).unwrap()) {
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
