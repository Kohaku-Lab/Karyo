use std::sync::mpsc::Receiver;
use std::sync::Arc;

use karyo::creature::conversation::{Line, Message, Role};
use karyo::creature::vocab::{Decision, Run, ToolCall};
use karyo_pieces::host::{Agent, Fault, Host, Piece};
use karyo_pieces::kept::in_memory;
use serde_json::{from_str, json, Value};

fn model(line: &Line<String>) -> Vec<Piece> {
    let call = |id: &str, name: &str, args: Value| {
        Piece::Call(ToolCall::new(id, name, args.to_string()))
    };
    // The person, and the date behind them.
    match line.messages().len() {
        2 => vec![
            call("a", "bash", json!({ "line": "rm -r fern" })),
            call("b", "search", json!({ "words": "shade" })),
        ],
        _ => vec![Piece::Text("The fern likes the shade.".into())],
    }
}

fn today() -> String {
    "It is Sunday.".into()
}

struct Garden;

impl Agent for Garden {
    //: show
    fn model(&self, line: &Line<String>) -> impl Iterator<Item = Piece> {
        // Changes what is sent, not what is kept.
        let mut sent = line.clone();
        let _ = sent.push(Arc::new(Message::new(Role::User, today())));
        model(&sent).into_iter()
    }

    fn may(&self, call: &ToolCall<String>) -> Decision<String> {
        let mut args: Value = from_str(&call.args).unwrap_or_default();
        match call.name.as_str() {
            "bash" => Decision::Refuse("The user does not want that.".into()),
            "search" => {
                // It runs, but as you want it.
                args["limit"] = json!(5);
                Decision::Run(Run::new("search", args.to_string()))
            }
            _ => Decision::Run(Run::new(&call.name, call.args.clone())),
        }
    }
    //: end

    fn tool(
        &self,
        run: &Run<String>,
        _stopped: &Receiver<()>,
    ) -> Result<String, String> {
        let args: Value =
            from_str(&run.args).map_err(|why| why.to_string())?;
        let words = args["words"].as_str().unwrap_or_default();
        Ok(format!("{} pages about {words}", args["limit"]))
    }
}

fn main() -> Result<(), Fault> {
    let mut host = Host::new(Garden, in_memory()?)?;
    host.put("Look after the fern.")?;
    host.run()?;
    for message in &host.core.line().messages()[2..] {
        println!("{}", message.content().map_or("", |text| text));
    }
    Ok(())
}
