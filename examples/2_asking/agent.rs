//! One call is refused by a rule, and one waits for the user.

use std::thread::sleep;
use std::time::Duration;

use karyo::creature::conversation::Role;
use karyo::creature::kernel::{AskModel, CallTool, Failed, MayCall};
use karyo::creature::vocab::{Named, ToolCall};
use karyo::creature::{Kernel, Want};

fn model(want: AskModel) -> Result<(), Failed> {
    if want
        .messages()
        .last()
        .is_some_and(|last| last.role == Role::User)
    {
        want.answer("I tidy up. ");
        want.answer(ToolCall::new("a", "delete", "shed".into()));
        want.answer(ToolCall::new("b", "water", "fern".into()));
    } else {
        want.answer("The fern has water, and the shed stays.");
    }
    Ok(())
}

fn tool(want: CallTool) -> Result<String, String> {
    match want.name.as_str() {
        "water" => Ok(format!("The {} has a litre.", want.args)),
        other => Err(format!("there is no tool {other}")),
    }
}

/// Until it is decided, a new message waits too. To talk on meanwhile, ask inside the tool.
fn ask_the_user(want: MayCall) {
    println!("May I {} the {}?", want.name, want.args);
    sleep(Duration::from_millis(10)); // the user thinks
    println!("Yes.");
    want.run();
}

fn main() {
    let kernel = Kernel::new();
    kernel.put("Tidy up the garden.");
    for want in &kernel {
        match want {
            Want::AskModel(want) => want.start_thread(model),
            Want::MayCall(want) if want.name == "delete" => want.refuse("Nothing is deleted here."),
            Want::MayCall(want) => want.start_thread(ask_the_user), // only this call waits, not the program
            Want::CallTool(want) => want.start_thread(tool),
            Want::TurnOver(_) => break,
            _ => {} // the other wants come only when an option asks for them, so nothing is missed here
        }
    }
    for one in kernel.line().messages() {
        println!("{}: {}", one.role.name(), one.content().unwrap());
    }
}
