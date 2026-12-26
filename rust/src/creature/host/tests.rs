//! The times that a host names. What it does besides, the kernels show.

use super::*;
use crate::creature::core::{Options, Texts};
use crate::creature::protocol::{Recorder, ResumePoint, Row};
use crate::creature::vocab::{EventKind, StopFor, ToolCall, When};

/// Every row has a number, so that it is to be committed.
struct Counts(u64);

impl Recorder<String> for Counts {
    fn row(&mut self, _: Row<'_, String>) -> u64 {
        self.0 += 1;
        self.0
    }
}

fn begun(skips: bool) -> (Core<String>, Host<String>) {
    let (texts, options) = (Texts::default(), Options::default());
    let mut core = Core::new(ResumePoint::default(), Box::new(Counts(0)), texts, options);
    let mut host = Host::new(Words::plain(), skips);
    host.start(&mut core);
    let said = Input::Event {
        tag: 1,
        content: "go".into(),
        kind: EventKind::Person,
        sender: "user".into(),
        when: When::Shared,
    };
    host.step(&mut core, vec![said]).unwrap();
    // The row of the event itself.
    let up_to = asked(&acts(&mut core, &mut host)).unwrap();
    host.committed(&mut core, up_to);
    (core, host)
}

fn acts(core: &mut Core<String>, host: &mut Host<String>) -> Vec<Act<String>> {
    std::iter::from_fn(|| host.next(core)).collect()
}

/// Up to which row they have something put on disk.
fn asked(acts: &[Act<String>]) -> Option<RowNo> {
    acts.iter().find_map(|act| match act {
        Act::Commit(up_to) => Some(*up_to),
        _ => None,
    })
}

fn called(core: &mut Core<String>, host: &mut Host<String>) -> Vec<Act<String>> {
    let tool_call = ToolCall::new("a", "dig", String::new());
    let run = crate::creature::vocab::Run::new("dig", String::new());
    let decision = Some(Decision::Run(run));
    host.step(core, vec![Input::ModelCalled { request: 1, tool_call, decision }])
        .unwrap();
    acts(core, host)
}

#[test]
fn a_refused_commit_is_tried_again_after_longer_and_longer_pauses() {
    let (mut core, mut host) = begun(false);
    let mut wanted = asked(&called(&mut core, &mut host));
    let mut pauses = Vec::new();
    for _ in 0..7 {
        assert!(host.commits());
        host.not_committed(&mut core, wanted.unwrap());
        let refused = acts(&mut core, &mut host);
        let again = refused.iter().find_map(|act| match act {
            Act::CommitRefused { again, .. } => *again,
            _ => None,
        });
        let (timer, pause) = again.unwrap();
        pauses.push(pause.as_secs());
        assert!(host.needs(timer) && !host.commits());
        host.woke(&mut core, timer);
        assert!(!host.needs(timer));
        wanted = asked(&acts(&mut core, &mut host));
    }
    assert_eq!(pauses, [1, 2, 4, 8, 16, 30, 30]);
    // Once it was kept the pauses begin anew, and the call begins.
    host.committed(&mut core, wanted.unwrap());
    let after = acts(&mut core, &mut host);
    let is_call = |act: &Act<String>| matches!(act, Act::Give { want: Want::CallTool { .. }, .. });
    assert!(after.iter().any(is_call));
    assert_eq!(host.pause, FIRST_PAUSE);
}

#[test]
fn whoever_goes_on_without_the_disk_has_no_pause() {
    let (mut core, mut host) = begun(true);
    let up_to = asked(&called(&mut core, &mut host)).unwrap();
    host.not_committed(&mut core, up_to);
    let after = acts(&mut core, &mut host);
    let place = |is: fn(&Act<String>) -> bool| after.iter().position(is).unwrap();
    let refused = place(|act| matches!(act, Act::CommitRefused { again: None, .. }));
    let call = place(|act| matches!(act, Act::Give { want: Want::CallTool { .. }, .. }));
    assert!(refused < call);
}

#[test]
fn work_has_the_patience_that_it_was_started_with() {
    let (mut core, mut host) = begun(true);
    let up_to = asked(&called(&mut core, &mut host)).unwrap();
    host.not_committed(&mut core, up_to);
    let all = acts(&mut core, &mut host);
    let no = all.iter().find_map(|act| match act {
        Act::Give { no, want: Want::CallTool { .. }, .. } => Some(*no),
        _ => None,
    });
    let (no, patience) = (no.unwrap(), Duration::from_millis(70));
    assert!(host.taken(no));
    host.started(no, patience);
    host.step(&mut core, vec![Input::StopTurn(StopFor::Nothing)])
        .unwrap();
    let all = acts(&mut core, &mut host);
    let timer = all.iter().find_map(|act| match act {
        Act::Wake { timer, after } if *after == patience => Some(*timer),
        _ => None,
    });
    host.woke(&mut core, timer.unwrap());
    let mut wanted = asked(&all).or(asked(&acts(&mut core, &mut host)));
    assert!(!core.in_turn() && core.open_calls().is_empty());
    // The work runs on: that is not quiet, and its end is nobody's.
    assert!(!host.is_quiet(&core));
    assert!(!host.ended(&mut core, no, End::Done(None)));
    while let Some(up_to) = wanted {
        host.committed(&mut core, up_to);
        wanted = asked(&acts(&mut core, &mut host));
    }
    assert!(host.is_quiet(&core));
}

/// A host that asks again, with the model asked for the first time: its want and what came with it.
fn asks_again(retry: Retry) -> (Core<String>, Host<String>, WantNo) {
    let options = Options { wait: true, ..Options::default() };
    let recorder = Box::new(crate::creature::protocol::NoRecorder);
    let mut core = Core::new(ResumePoint::default(), recorder, Texts::default(), options);
    let mut host = Host::new(Words::plain(), false).with_retry(Some(retry));
    say(&mut core, &mut host, 1);
    let ask = given(&acts(&mut core, &mut host)).unwrap();
    (core, host, ask)
}

fn say(core: &mut Core<String>, host: &mut Host<String>, tag: u64) {
    let (kind, sender, when) = (EventKind::Person, "user".into(), When::Shared);
    let event = Input::Event { tag, content: "go".into(), kind, sender, when };
    host.step(core, vec![event]).unwrap();
}

/// The number of the request that is wanted.
fn given(acts: &[Act<String>]) -> Option<WantNo> {
    acts.iter().find_map(|act| match act {
        Act::Give { no, want: Want::AskModel { .. }, .. } => Some(*no),
        _ => None,
    })
}

/// The line drops; what follows.
fn drops(core: &mut Core<String>, host: &mut Host<String>, ask: WantNo) -> Vec<Act<String>> {
    let end = End::Failed { why: String::new(), temporary: true };
    host.because(ask, "the line is down");
    assert!(host.ended(core, ask, end));
    acts(core, host)
}

fn again(acts: &[Act<String>]) -> Option<(TimerNo, Duration)> {
    acts.iter().find_map(|act| match act {
        Act::RequestFailed { again, .. } => *again,
        _ => None,
    })
}

#[test]
fn a_model_that_does_not_answer_is_asked_again_after_longer_and_longer_pauses_until_it_is_too_long()
{
    let seconds = Duration::from_secs;
    let retry = Retry { first: seconds(2), longest: seconds(9), in_all: seconds(32) };
    let (mut core, mut host, mut ask) = asks_again(retry);
    let mut pauses = Vec::new();
    let last = loop {
        let after = drops(&mut core, &mut host, ask);
        let Some((timer, pause)) = again(&after) else {
            break after;
        };
        pauses.push(pause.as_secs());
        assert!(core.in_turn() && host.needs(timer));
        host.woke(&mut core, timer);
        ask = given(&acts(&mut core, &mut host)).unwrap();
    };
    assert_eq!(pauses, [2, 4, 8, 9, 9]);
    let over = last.iter().find_map(|act| match act {
        Act::TurnOver { how, why } => Some((*how, why.clone().unwrap())),
        _ => None,
    });
    assert_eq!(over.unwrap(), (TurnEnd::Failed, "the line is down (asked 6 times)".into()));
}

#[test]
fn an_answer_a_word_and_a_stop_end_the_wait() {
    let (mut core, mut host, ask) = asks_again(Retry::default());
    let (first, pause) = again(&drops(&mut core, &mut host, ask)).unwrap();
    assert_eq!(pause, Duration::from_secs(1));
    // Somebody speaks: it is asked at once, and the timer is for nothing.
    say(&mut core, &mut host, 2);
    let ask = given(&acts(&mut core, &mut host)).unwrap();
    assert!(!host.needs(first));
    let (second, pause) = again(&drops(&mut core, &mut host, ask)).unwrap();
    assert_eq!(pause, Duration::from_secs(2));
    // It answers with a call, and the pauses begin anew.
    host.woke(&mut core, second);
    let ask = given(&acts(&mut core, &mut host)).unwrap();
    let done = Input::ModelDone { request: 3, instead: None, ask_again: true };
    host.answer(&mut core, ask, done).unwrap();
    let ask = given(&acts(&mut core, &mut host)).unwrap();
    let (third, pause) = again(&drops(&mut core, &mut host, ask)).unwrap();
    assert_eq!(pause, Duration::from_secs(1));
    host.step(&mut core, vec![Input::StopTurn(StopFor::Nothing)])
        .unwrap();
    let after = acts(&mut core, &mut host);
    let is_over =
        |act: &Act<String>| matches!(act, Act::TurnOver { how: TurnEnd::Stopped, why: None });
    assert!(after.iter().any(is_over) && !host.needs(third));
    assert!(host.is_quiet(&core));
}
