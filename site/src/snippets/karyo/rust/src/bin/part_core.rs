use karyo::creature::core::{Core, Misuse, Options, Texts};
use karyo::creature::protocol::{
    Input, NoRecorder, Notice, ResumePoint, Want,
};
use karyo::creature::vocab::{EventKind, When};

fn main() -> Result<(), Misuse> {
    let mut core = Core::<String>::new(
        ResumePoint::default(),
        Box::new(NoRecorder),
        Texts::default(),
        Options::default(),
    );
    let mut wants = core.start();
    wants.extend(core.step(Input::Event {
        tag: 1,
        content: "How is the fern?".into(),
        kind: EventKind::Person,
        sender: "user".into(),
        when: When::Shared,
    })?);
    while !wants.is_empty() {
        match wants.remove(0) {
            Want::AskModel { request, .. } => {
                wants.extend(core.step(Input::ModelSaid {
                    request,
                    content: "It is dry.".into(),
                })?);
                wants.extend(core.step(Input::ModelDone {
                    request,
                    instead: None,
                    ask_again: false,
                })?);
            }
            Want::Tell(Notice::TurnOver(how)) => {
                let said: Vec<_> = core
                    .line()
                    .messages()
                    .iter()
                    .filter_map(|one| one.content())
                    .collect();
                println!("{how:?} {said:?}");
            }
            _ => {}
        }
    }
    Ok(())
}
