//! A session in one file, which Rust, Python and Node write alike. See docs/format.md.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::course::packed;
use karyo::creature::conversation::Message;
use karyo::creature::core::Texts;
use karyo::creature::kernel::Builder;
use karyo::creature::session::Session;
use karyo::creature::storage::{FileStorage, Item, Storage};
use karyo::creature::vocab::{Content, Packer, Reader, ToolCall};
use karyo::creature::{Kernel, Want};
use serde_json::{json, Value};

/// A content that may be anything, as its bytes.
#[derive(Clone, Debug, PartialEq)]
struct Any(Vec<u8>);

impl Any {
    fn of(one: Value) -> Self {
        Any(packed(&one))
    }
}

impl From<String> for Any {
    fn from(text: String) -> Self {
        Any::of(json!(text))
    }
}

impl Content for Any {
    fn append(&mut self, more: Self) -> Result<(), Self> {
        let (Some(one), Some(other)) = (Reader(&self.0).str(), Reader(&more.0).str()) else {
            return Err(more);
        };
        *self = Any::of(json!(format!("{one}{other}")));
        Ok(())
    }

    fn headed(&self, _: &str) -> Self {
        self.clone()
    }

    fn pack(&self, to: &mut Vec<u8>) {
        to.extend(&self.0);
    }

    fn unpack(bytes: &[u8]) -> Option<Self> {
        Some(Any(bytes.to_vec()))
    }
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../courses/files")
}

/// A file in a folder of its own, which goes with it.
struct Own(PathBuf);

impl Own {
    fn new(name: &str) -> Self {
        let name = format!("karyo-files-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        Own(folder)
    }

    fn file(&self) -> PathBuf {
        self.0.join("session")
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn opened(path: &Path) -> Kernel<Any> {
    let session = Session::open(Arc::new(FileStorage::open(path).unwrap())).unwrap();
    let plain = Texts::<String>::default();
    let texts = Texts {
        background_text: plain.background_text.into(),
        stopped_text: plain.stopped_text.into(),
        halfway_text: plain.halfway_text.into(),
        lost_text: plain.lost_text.into(),
    };
    Builder::new(texts)
        .session(&session, "agent")
        .open()
        .unwrap()
}

fn said(kernel: &Kernel<Any>) -> Vec<(String, Option<Any>)> {
    let line = kernel.line();
    let one = |one: &Arc<Message<Any>>| (format!("{:?}", one.role), one.content().cloned());
    line.messages().iter().map(one).collect()
}

/// The conversation that the files in `courses/files` have.
fn talk(path: &Path) {
    let kernel = opened(path);
    kernel.put(karyo::creature::kernel::Event::new(String::from("Dig a hole.")));
    for want in &kernel {
        match want {
            Want::AskModel(want) if want.messages().len() == 1 => {
                let args = Any::of(json!({"deep": 2, "wide": 0.5}));
                want.answer(karyo::creature::kernel::Piece::Said(Any::of(json!(
                    "With pleasure. "
                ))));
                want.answer(ToolCall::new("a", "dig", args));
                want.end();
            }
            Want::AskModel(want) => {
                want.answer(karyo::creature::kernel::Piece::Said(Any::of(json!(
                    "There it is: 洞."
                ))));
                want.end();
            }
            Want::MayCall(want) => want.run(),
            Want::CallTool(want) => {
                want.done(Any::of(json!(["a hole", null, true, -7, 1u64 << 40])));
            }
            Want::TurnOver(_) => break,
            _ => {}
        }
    }
    kernel.close().wait().unwrap();
}

fn bytes_of(hex: &Value) -> Vec<u8> {
    let hex = hex.as_str().unwrap();
    let byte = |at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
    (0..hex.len()).step_by(2).map(byte).collect()
}

#[test]
fn the_bytes_are_those_of_the_description() {
    let course = fs::read_to_string(folder().join("bytes.json")).unwrap();
    let course: Value = serde_json::from_str(&course).unwrap();
    let own = Own::new("bytes");
    let storage = FileStorage::open(own.file()).unwrap();
    for batch in course["batches"].as_array().unwrap() {
        let items = batch.as_array().unwrap().iter();
        let items: Vec<_> = items
            .map(|one| (one, bytes_of(&one[2]["$bytes"])))
            .collect();
        let item = |(one, bytes)| -> Item<'_> {
            let (one, bytes): (&Value, &Vec<u8>) = (one, bytes);
            let second = one[1].as_str().unwrap();
            match one[0].as_u64() {
                Some(no) => Item::Row { no, name: second, bytes },
                None => Item::State { name: one[0].as_str().unwrap(), key: second, bytes },
            }
        };
        let batch: Vec<Item<'_>> = items
            .iter()
            .map(|(one, bytes)| item((*one, bytes)))
            .collect();
        storage.write(&batch).unwrap();
    }
    assert_eq!(fs::read(own.file()).unwrap(), bytes_of(&course["file"]));
    let mut rows = Vec::new();
    let storage = FileStorage::open(own.file()).unwrap();
    storage
        .rows(0, &mut |no, name, bytes| rows.push((no, name.to_string(), bytes.to_vec())))
        .unwrap();
    let expected = course["rows"].as_array().unwrap().iter();
    let expected: Vec<_> = expected
        .map(|one| {
            (
                one[0].as_u64().unwrap(),
                one[1].as_str().unwrap().to_string(),
                bytes_of(&one[2]),
            )
        })
        .collect();
    assert_eq!(rows, expected);
    assert_eq!(storage.state("", "format").unwrap(), Some(bytes_of(&course["format"])));
}

#[test]
fn the_files_of_all_languages_go_on_here() {
    if std::env::var_os("KARYO_RECORD").is_some() {
        let path = folder().join("rust.karyo");
        let _ = fs::remove_file(&path);
        talk(&path);
    }
    let mut lines = Vec::new();
    for language in ["rust", "python", "node"] {
        let own = Own::new(language);
        fs::copy(folder().join(format!("{language}.karyo")), own.file()).unwrap();
        let kernel = opened(&own.file());
        let line = said(&kernel);
        assert_eq!(line.len(), 4, "{language}");
        lines.push(line);
        kernel.put(karyo::creature::kernel::Event::new(String::from("And now?")));
        let Some(Want::AskModel(want)) = kernel.try_next() else {
            panic!("it asks the model");
        };
        want.answer(karyo::creature::kernel::Piece::Said(Any::of(json!("Rest."))));
        want.end();
        kernel.all_done().wait();
        kernel.close().wait().unwrap();
        let read = said(&opened(&own.file()));
        assert_eq!(read.last().unwrap().1, Some(Any::of(json!("Rest."))));
    }
    assert_eq!(lines[0], lines[1]);
    assert_eq!(lines[0], lines[2]);
    let mut result = Vec::new();
    let mut to = Packer(&mut result);
    to.list(5);
    to.str("a hole");
    to.nil();
    to.bool(true);
    to.int(-7);
    to.uint(1 << 40);
    assert_eq!(lines[0][2].1, Some(Any(result)));
}
