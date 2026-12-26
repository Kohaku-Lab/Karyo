# Karyo

Karyo is a library that runs the loop of an agent: ask the model, run the tool calls it makes, send the results back, ask again. This is the crate for Rust, without any dependency.

It never calls a model or runs a tool itself. You give it what happened, and it gives back a list of **wants**: ask the model, may this call run, run this tool. It keeps the order of the calls, stopping, messages that arrive while a tool runs, branches of the conversation and the record to go on from.

```sh
cargo add karyo
```

A whole agent, with a stand-in for the model:

<!-- code: rust/examples/smallest.rs -->
```rust
//! The smallest whole agent: a model, one tool, one message.

use karyo::creature::conversation::Role;
use karyo::creature::core::{Core, Options, Texts};
use karyo::creature::protocol::{Input, NoRecorder, ResumePoint, Want};
use karyo::creature::vocab::{CallEnd, Decision, EventKind, Named};
use karyo::creature::vocab::{RequestNo, Run, ToolCall, When};

/// Your model service goes here. This one calls the tool, then answers.
fn model(last: Role, request: RequestNo) -> Input<String> {
    if last == Role::User {
        let tool_call = ToolCall::new("a", "look", "fern".into());
        Input::ModelCalled { request, tool_call, decision: None }
    } else {
        Input::ModelSaid { request, content: "It is dry.".into() }
    }
}

/// The model has finished its answer.
fn done(request: RequestNo) -> Input<String> {
    Input::ModelDone { request, instead: None, ask_again: false }
}

fn look(_at: &str) -> String {
    "dry".into()
}

fn main() {
    // No earlier record, none is kept, the default texts and options.
    let mut core = Core::<String>::new(
        ResumePoint::default(),
        Box::new(NoRecorder),
        Texts::default(),
        Options::default(),
    );
    let mut wants = core.start();
    let event = Input::Event {
        tag: 1, // your own number for this message
        content: "How is the fern?".into(),
        kind: EventKind::Person,
        sender: "user".into(),
        when: When::Shared,
    };
    wants.extend(core.step(event).unwrap());

    while !wants.is_empty() {
        let happened = match wants.remove(0) {
            Want::AskModel { request, .. } => {
                let said = core.line().messages();
                let last = said.last().expect("a message").role;
                vec![model(last, request), done(request)]
            }
            // May this call run? Yes, as the model wrote it.
            Want::MayCall { question, tool_call } => {
                let run = Run::new(tool_call.name, tool_call.args);
                let decision = Decision::Run(run);
                vec![Input::CallDecided { question, decision }]
            }
            Want::CallTool { call, run, .. } => {
                let content = look(&run.args);
                vec![Input::ToolResult { call, content, how: CallEnd::Ok }]
            }
            _ => continue,
        };
        wants.extend(core.step_all(happened).unwrap());
    }
    for message in core.line().messages() {
        let text = message.content().map_or("(tool call: look)", |one| one);
        println!("{:10}{text}", message.role.name());
    }
}
```

A content is any type with the trait `Content`; `String` has it.

| Module of `creature` | What it is |
|---|---|
| `core` | the course of a turn, over all the others |
| `queue` | events that wait, and which of them a turn may take |
| `calls` | which call runs when, who waits for whom, one result for each |
| `conversation` | messages that never change, and lines of them |
| `session`, `storage` | rows of many writers in one order, and where their bytes are |
| `protocol` | what goes in, what comes out, what is written down |

The crate has no async loop of its own and no file store: you call `step` in your loop, and `Storage` is a trait, with a store in memory. What the program around it has to do is in [docs/host.md](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/host.md). Karyo is also there for [Python, TypeScript and C](https://github.com/Kohaku-Lab/Karyo).
