//! The smallest whole agent: a model, one tool, one message.

use karyo::creature::conversation::Role;
use karyo::creature::kernel::{AskModel, CallTool, Failed};
use karyo::creature::vocab::{Named, ToolCall};
use karyo::creature::{Kernel, Want};

/// Your model service goes here. This one calls the tool, then answers.
fn model(want: AskModel) -> Result<(), Failed> {
    let last = want.messages().last().expect("a message").role;
    if last == Role::User {
        want.answer(ToolCall::new("a", "look", "fern".into()));
    } else {
        want.answer("It is dry.");
    }
    Ok(())
}

/// What goes wrong in here is told to the model.
fn tool(want: CallTool) -> Result<String, String> {
    match want.name.as_str() {
        "look" => Ok("dry".into()),
        other => Err(format!("there is no tool {other}")),
    }
}

fn main() {
    let kernel = Kernel::new();
    kernel.put("How is the fern?");
    for want in &kernel {
        match want {
            Want::AskModel(want) => want.start_thread(model),
            Want::MayCall(want) => want.run(), // may this call run? yes
            Want::CallTool(want) => want.start_thread(tool),
            Want::TurnOver(_) => break,
            _ => {}
        }
    }
    for message in kernel.line().messages() {
        let text = message.content().map_or("(tool call: look)", |one| one);
        println!("{:10}{text}", message.role.name());
    }
}
