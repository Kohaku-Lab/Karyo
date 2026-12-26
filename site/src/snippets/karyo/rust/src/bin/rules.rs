use std::sync::Arc;

use karyo::creature::conversation::{Message, Role};
use karyo::creature::kernel::{AskModel, CallTool, Failed, MayCall};
use karyo::creature::vocab::ToolCall;
use karyo::creature::{Kernel, Want};
use serde_json::{from_str, json, Value};

fn model(want: &AskModel, _: &[Arc<Message<String>>]) -> Result<(), Failed> {
    let call = |id: &str, name: &str, args: Value| {
        want.answer(ToolCall::new(id, name, args.to_string()))
    };
    call("a", "bash", json!({ "line": "rm -r fern" }));
    call("b", "search", json!({ "words": "shade" }));
    Ok(())
}

fn today() -> String {
    "It is Sunday.".into()
}

fn ask_the_user(want: MayCall) {
    want.refuse("The user does not want that.");
}

fn search(want: CallTool) -> Result<String, serde_json::Error> {
    let args: Value = from_str(&want.args)?;
    let words = args["words"].as_str().unwrap_or_default();
    Ok(format!("{} pages about {words}", args["limit"]))
}

fn main() {
    let mut money = 1;
    let kernel = Kernel::new();
    kernel.put("Look after the fern.");
    for want in &kernel {
        //: show
        match want {
            Want::AskModel(want) if money <= 0 => {
                want.refuse() // the turn ends here
            }
            Want::AskModel(want) => {
                // Changes what is sent, not what is kept.
                let mut messages = want.messages().to_vec();
                let now = Message::new(Role::User, today());
                messages.push(Arc::new(now));
                want.start_thread(move |want| model(&want, &messages));
                //: skip
                money -= 1;
                //: end
            }
            Want::MayCall(want) if want.name == "bash" => {
                // Only this call waits, not the program.
                want.start_thread(ask_the_user)
            }
            Want::MayCall(want) => {
                // It runs, but as you want it.
                let mut args: Value =
                    from_str(&want.args).unwrap_or_default();
                args["limit"] = json!(5);
                want.with_args(args.to_string()).run()
            }
            //: end
            Want::CallTool(want) => want.start_thread(search),
            Want::TurnOver(_) => break,
            _ => {}
        }
    }
    for message in &kernel.line().messages()[2..] {
        println!("{}", message.content().map_or("", |text| text));
    }
}
