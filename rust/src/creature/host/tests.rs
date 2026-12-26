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
