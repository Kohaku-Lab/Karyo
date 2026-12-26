//! The smallest whole agent: a model, one tool, one message.

use karyo::creature::conversation::Role;
use karyo::creature::core::{Core, Options, Texts};
use karyo::creature::protocol::{Input, NoRecorder, ResumePoint, Want};
use karyo::creature::vocab::{CallEnd, Decision, EventKind, Named, RequestNo, Run, ToolCall, When};

/// Stands in for your model service: it asks for the tool, then answers.
fn model(last: Role, request: RequestNo) -> Input<String> {
    if last == Role::User {
        let tool_call = ToolCall::new("a", "look", "fern".into());
        Input::ModelCalled { request, tool_call, decision: None }
    } else {
        Input::ModelSaid { request, content: "It is dry.".into() }
    }
}

fn look(_at: &str) -> String {
    "dry".into()
}

fn main() {
    // Nothing to go on from, no record, the default texts and options.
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
                let last = core.line().messages().last().expect("a message").role;
                let end = Input::ModelDone { request, instead: None, ask_again: false };
                vec![model(last, request), end]
            }
            // May this call run? Yes, as the model wrote it.
            Want::MayCall { question, tool_call } => {
                let decision = Decision::Run(Run::new(tool_call.name, tool_call.args));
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
