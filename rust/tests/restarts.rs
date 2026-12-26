//! The program ends in the middle of a turn. The model hears afterwards which requests a stop
//! left unfinished, and of none that it has answered.

mod common;

use std::sync::Arc;

use common::*;
use karyo::creature::core::{Core, Options};
use karyo::creature::protocol::{Input, Want};
use karyo::creature::session::Session;
use karyo::creature::storage::MemoryStorage;
use karyo::creature::vocab::{EventKind, StopFor, When};

use Input::*;

struct Agent {
    session: Session,
    kernel: Option<Core<Text>>,
    request: u64,
    tag: u64,
    /// Whether a turn may end; it waits for the host otherwise.
    ends: bool,
}

impl Agent {
    fn new() -> Self {
        let session = Session::open(Arc::new(MemoryStorage::default())).unwrap();
        let mut agent = Agent { session, kernel: None, request: 0, tag: 0, ends: true };
        agent.restart();
        agent
    }

    /// The program ends without a word and begins again. Returns what is to be named then.
    fn restart(&mut self) -> Vec<String> {
        self.kernel = None;
        let standing = self.session.resume_point("a").unwrap();
        let writer = Box::new(self.session.writer("a").unwrap());
        let options = Options { compose: true, wrap_up: true, ..Options::default() };
        let mut kernel = Core::new(standing, writer, words(), options);
        let wants = kernel.start();
        self.kernel = Some(kernel);
        self.carry_out(wants)
    }

    /// Returns the requests that the words for the model have to name.
    fn carry_out(&mut self, mut wants: Vec<Want<Text>>) -> Vec<String> {
        let mut named = Vec::new();
        while !wants.is_empty() {
            let one = match wants.remove(0) {
                Want::ComposeMessages { ticket, events, cut_requests: cut, .. } => {
                    named.extend(cut.into_iter().map(|one| one.0));
                    let messages = events.into_iter().map(|one| one.content).collect();
                    MessagesComposed {
                        ticket,
                        messages,
                        background_texts: vec![],
                        drop_events: false,
                        also: vec![],
                        ask_anyway: false,
                    }
                }
                Want::WrapUpTurn { ticket, .. } if self.ends => TurnWrappedUp(ticket),
                Want::CommitRows(row) => RowsCommitted(row),
                Want::AskModel { request, .. } => {
                    self.request = request;
                    continue;
                }
                _ => continue,
            };
            wants.extend(self.kernel.as_mut().unwrap().step(one).unwrap());
        }
        named
    }

    fn happens(&mut self, one: Input<Text>) -> Vec<String> {
        let wants = self.kernel.as_mut().unwrap().step(one).unwrap();
        self.carry_out(wants)
    }

    fn hears(&mut self, said: &str) -> Vec<String> {
        self.tag += 1;
        let (kind, sender, when) = (EventKind::Person, "ann".into(), When::Shared);
        self.happens(Event { tag: self.tag, content: text(said), kind, sender, when })
    }

    fn begins_to_say(&mut self, said: &str) {
        self.happens(ModelSaid { request: self.request, content: text(said) });
    }

    fn answers(&mut self, said: &str) {
        self.happens(ModelDone {
            request: self.request,
            instead: Some(text(said)),
            ask_again: false,
        });
    }

    fn makes_way(&mut self) {
        self.happens(StopTurn(StopFor::Waiting));
    }
}

#[test]
fn what_the_model_was_told_of_is_named_again_when_that_turn_is_cut_too() {
    let mut agent = Agent::new();
    agent.hears("the fern");
    agent.begins_to_say("So");
    agent.makes_way();
    assert_eq!(agent.hears("the moss"), ["the fern"]);
    // It answers the moss once more, and still owes the fern.
    assert!(agent.restart().is_empty());
    agent.makes_way();
    assert!(agent.restart().is_empty());
    agent.makes_way();
    assert_eq!(agent.hears("the clover"), ["the fern", "the moss"]);
}

#[test]
fn what_was_answered_is_not_named_although_its_turn_did_not_end() {
    let mut agent = Agent::new();
    agent.hears("the fern");
    agent.begins_to_say("So");
    agent.makes_way();
    assert_eq!(agent.hears("the moss"), ["the fern"]);
    agent.ends = false;
    agent.answers("Both are green.");
    agent.ends = true;
    agent.restart();
    agent.hears("the clover");
    agent.makes_way();
    assert_eq!(agent.hears("the grass"), ["the clover"]);
}

#[test]
fn what_is_answered_after_a_restart_is_not_named() {
    let mut agent = Agent::new();
    agent.hears("the fern");
    agent.makes_way();
    agent.restart();
    agent.happens(AskAgain);
    agent.answers("It is green.");
    assert!(agent.hears("the moss").is_empty());
}

#[test]
fn only_a_turn_that_had_not_ended_goes_on_by_itself() {
    for (stops, asks) in [(false, 1), (true, 0)] {
        let mut agent = Agent::new();
        agent.hears("the fern");
        agent.begins_to_say("So");
        if stops {
            agent.happens(StopTurn(StopFor::Nothing));
        }
        agent.request = 0;
        agent.restart();
        assert_eq!(agent.request, asks, "stopped: {stops}");
    }
}
