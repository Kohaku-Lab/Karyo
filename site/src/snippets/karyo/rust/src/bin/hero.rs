//! The agent of the first screen as it runs. Prints each step: which part of the picture, and what is said.

use std::sync::mpsc::Receiver;
use std::sync::Mutex;

use karyo::creature::conversation::Line;
use karyo::creature::protocol::Notice;
use karyo::creature::vocab::{Decision, Named, Run, ToolCall};
use karyo_pieces::host::{self, Agent, Fault, Opened, Piece};
use karyo_pieces::kept::open;
use serde_json::{json, Value};

static STEPS: Mutex<Vec<Value>> = Mutex::new(Vec::new());

fn step(way: &str, what: impl Into<Value>) {
    STEPS.lock().unwrap().push(json!([way, what.into()]));
}

/// An agent that says each of its steps.
struct Watched<A>(A);

impl<A: Agent> Agent for Watched<A> {
    fn model(&self, line: &Line<String>) -> impl Iterator<Item = Piece> {
        step("ask", line.messages().len());
        self.0.model(line).inspect(|piece| match piece {
            Piece::Text(text) => step("said", text.as_str()),
            Piece::Call(call) => {
                step("said", format!("{}({})", call.name, call.args))
            }
            Piece::Failed => {}
        })
    }

    fn may(&self, call: &ToolCall<String>) -> Decision<String> {
        step("may", format!("{}({})", call.name, call.args));
        let decision = self.0.may(call);
        let ran = matches!(decision, Decision::Run(_));
        step("decide", if ran { "run" } else { "refuse" });
        decision
    }

    fn tool(
        &self,
        run: &Run<String>,
        stopped: &Receiver<()>,
    ) -> Result<String, String> {
        let text = std::fs::read_to_string("garden").unwrap();
        let rows = |line: &str| {
            let batch: Vec<Value> = serde_json::from_str(line).unwrap();
            batch.iter().filter(|row| row[0].is_u64()).count()
        };
        step("rows", text.lines().map(rows).sum::<usize>());
        step("call", format!("{}({})", run.name, run.args));
        let result = self.0.tool(run, stopped)?;
        step("result", result.as_str());
        Ok(result)
    }

    fn notice(&self, notice: &Notice) {
        if let Notice::TurnOver(how) = notice {
            step("over", how.name());
        }
    }
}

struct Host;

impl Host {
    fn new<A: Agent>(
        agent: A,
        garden: Opened,
    ) -> Result<host::Host<Watched<A>>, Fault> {
        step("put", "Water the fern.");
        host::Host::new(Watched(agent), garden)
    }
}

fn my_model(line: &Line<String>) -> std::vec::IntoIter<Piece> {
    let text = |text: &str| Piece::Text(text.into());
    match line.messages().len() {
        1 => vec![
            text("I water it right now."),
            Piece::Call(ToolCall::new("a", "water", "fern".into())),
        ],
        _ => vec![text("The fern has its water.")],
    }
    .into_iter()
}

fn my_tool(run: &Run<String>) -> Result<String, String> {
    Ok(format!("The {} has a litre.", run.args))
}

fn main() -> Result<(), Fault> {
    //: show
    struct Garden;

    impl Agent for Garden {
        fn model(&self, line: &Line<String>) -> impl Iterator<Item = Piece> {
            my_model(line) //= ask said
        }

        fn may(&self, call: &ToolCall<String>) -> Decision<String> {
            //= may
            match call.name.as_str() {
                "delete" => {
                    Decision::Refuse("The user does not want that.".into())
                }
                _ => Decision::Run(Run::new(&call.name, call.args.clone())), //= decide
            }
        }

        fn tool(
            &self,
            run: &Run<String>,
            _stopped: &Receiver<()>,
        ) -> Result<String, String> {
            my_tool(run) //= call result
        }
    }

    let mut host = Host::new(Garden, open("garden")?)?; //= rows
    host.put("Water the fern.")?; //= put
    host.run()?; //= over

    //: end
    println!("{}", json!(*STEPS.lock().unwrap()));
    Ok(())
}
