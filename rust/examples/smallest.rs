//! The smallest agent: a model, one tool, one message. The answers are written down before.

use karyo::creature::core::{Core, Options, Texts};
use karyo::creature::protocol::{Input, NoRecorder, Notice, ResumePoint, Want};
use karyo::creature::vocab::{CallEnd, Decision, EventKind, Named, Run, ToolCall, When};

fn main() {
    let mut core = Core::<String>::new(
        ResumePoint::default(),
        Box::new(NoRecorder),
        Texts::default(),
        Options::default(),
    );
    let mut asked = 0;
    let mut left = core.start();
    left.extend(
        core.step(Input::Event {
            tag: 1,
            content: "How is the fern?".into(),
            kind: EventKind::Person,
            sender: "user".into(),
            when: When::Shared,
        })
        .unwrap(),
    );

    while !left.is_empty() {
        let happened = match left.remove(0) {
            Want::AskModel { request, .. } => {
                asked += 1;
                let piece = match asked {
                    1 => Input::ModelCalled {
                        request,
                        tool_call: ToolCall::new("a", "look", "fern".into()),
                        decision: None,
                    },
                    _ => Input::ModelSaid { request, content: "It is dry.".into() },
                };
                let done = Input::ModelDone { request, instead: None, ask_again: false };
                vec![piece, done]
            }
            Want::MayCall { question, tool_call: call } => {
                let run = Run::new(call.name, call.args);
                vec![Input::CallDecided { question, decision: Decision::Run(run) }]
            }
            Want::CallTool { call, run, .. } => {
                println!("run {} {}", run.name, run.args);
                vec![Input::ToolResult { call, content: "dry".into(), how: CallEnd::Ok }]
            }
            Want::Tell(Notice::TurnOver(how)) => {
                println!("over: {how:?}");
                continue;
            }
            _ => continue,
        };
        left.extend(core.step_all(happened).unwrap());
    }
    for message in core.line().messages() {
        println!("{:9} {}", message.role.name(), message.content().map_or("(calls)", |one| one));
    }
}
