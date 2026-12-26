//! The agent of the first screen as it runs. Prints each step: which part of the picture, and what is said.

use std::error::Error;
use std::sync::{Arc, Mutex};

use karyo::creature::kernel::{AskModel, CallTool, Failed};
use karyo::creature::session::Session;
use karyo::creature::storage::{FileStorage, StorageError};
use karyo::creature::vocab::{Named, ToolCall};
use karyo::creature::{self, Want};
use serde_json::{json, Value};

static STEPS: Mutex<Vec<Value>> = Mutex::new(Vec::new());

fn step(way: &str, what: impl Into<Value>) {
    STEPS.lock().unwrap().push(json!([way, what.into()]));
}

/// The same kernel, which writes down what goes in and what it wants.
struct Kernel(creature::Kernel);

impl Kernel {
    fn open(session: &Session, name: &str) -> Result<Self, StorageError> {
        creature::Kernel::open(session, name).map(Kernel)
    }

    fn put(&self, said: &str) {
        step("put", said);
        self.0.put(said);
    }
}

impl<'a> IntoIterator for &'a Kernel {
    type Item = Want;
    type IntoIter = Box<dyn Iterator<Item = Want> + 'a>;

    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.0.into_iter().inspect(|want| match want {
            Want::MayCall(want) => {
                step("may", format!("{}({})", want.name, want.args))
            }
            Want::TurnOver(over) => step("over", over.how.name()),
            _ => {}
        }))
    }
}

fn my_model(want: AskModel) -> Result<(), Failed> {
    let count = want.messages().len();
    step("ask", count);
    let say = |text: &str| {
        step("said", text);
        want.answer(text);
    };
    if count > 1 {
        say("The fern has its water.");
        return Ok(());
    }
    say("I water it right now.");
    step("said", "water(fern)");
    want.answer(ToolCall::new("a", "water", "fern".into()));
    Ok(())
}

fn my_tool(want: CallTool) -> Result<String, StorageError> {
    // A tool is only reached when it was decided so.
    step("decide", "run");
    // What was in the file before this began: the rows up to that of the call.
    let mut rows = 0;
    let is_call = |bytes: &[u8]| bytes.windows(4).any(|part| part == b"call");
    let session = Session::open(Arc::new(FileStorage::open("garden")?))?;
    session.rows(None, 0, &mut |no, _, bytes| {
        if rows == 0 && is_call(bytes) {
            rows = no;
        }
    })?;
    step("rows", rows);
    step("call", format!("{}({})", want.name, want.args));
    let result = format!("The {} has a litre.", want.args);
    step("result", result.as_str());
    Ok(result)
}

fn main() -> Result<(), Box<dyn Error>> {
    //: show
    let storage = FileStorage::open("garden")?;
    let session = Session::open(Arc::new(storage))?;
    let kernel = Kernel::open(&session, "agent")?; //= rows
    kernel.put("Water the fern."); //= put

    for want in &kernel {
        match want {
            Want::AskModel(want) => want.start_thread(my_model), //= ask said
            Want::MayCall(want) if want.name == "delete" => {
                want.refuse("The user does not want that.")
            }
            Want::MayCall(want) => want.run(), //= may decide
            Want::CallTool(want) => want.start_thread(my_tool), //= call result
            Want::TurnOver(_) => break,                         //= over
            _ => {}
        }
    }
    //: end
    println!("{}", json!(*STEPS.lock().unwrap()));
    Ok(())
}
