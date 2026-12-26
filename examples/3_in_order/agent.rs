//! Three calls at once, two of them in order.

use std::thread::sleep;
use std::time::Duration;

use karyo::creature::conversation::Role;
use karyo::creature::kernel::{AskModel, CallTool, Failed};
use karyo::creature::vocab::ToolCall;
use karyo::creature::{Kernel, Want};

fn model(want: AskModel) -> Result<(), Failed> {
    if want
        .messages()
        .last()
        .is_some_and(|last| last.role == Role::User)
    {
        want.answer(ToolCall::new("a", "water", "fern".into()));
        want.answer(ToolCall::new("b", "water", "moss".into()));
        want.answer(ToolCall::new("c", "look", "door".into()));
    } else {
        want.answer("Both have water, and the door is shut.");
    }
    Ok(())
}

fn tool(want: CallTool) -> Result<String, String> {
    let it = &want.args;
    match want.name.as_str() {
        "water" => {
            println!("water {it} begins");
            sleep(Duration::from_millis(50));
            println!("water {it} ends");
            Ok("done".into())
        }
        "look" => {
            sleep(Duration::from_millis(10));
            println!("look {it}");
            Ok("shut".into())
        }
        other => Err(format!("there is no tool {other}")),
    }
}

fn main() {
    let kernel = Kernel::new();
    kernel.put("Water them, and look at the door.");
    for want in &kernel {
        match want {
            Want::AskModel(want) => want.start_thread(model),
            Want::MayCall(want) => {
                let ordered = want.name == "water";
                want.ordered(ordered).run();
            }
            Want::CallTool(want) => want.start_thread(tool),
            Want::TurnOver(_) => break,
            _ => {}
        }
    }
    println!("{}", kernel.last_answer().unwrap());
}
