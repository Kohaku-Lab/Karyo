//! Whole turns, written out: what goes in, and what the core wants then.

use super::{Core, Options, Texts};
use crate::creature::conversation::{Block, Message, Piece, Role};
use crate::creature::protocol::{Input, NoRecorder, Notice, ResumePoint, Want};
use crate::creature::vocab::testing::{text, Text};
use crate::creature::vocab::{
    CallEnd, Decision, EventKind, Run, StopFor, ToolCall, TurnEnd, WaitEnd, When, Work,
};

use Input::*;

const ALL: Options =
    Options { compose: true, wrap_up: true, wait: true, background_on_message: true };

struct Turn(Core<Text>);

fn turn(options: Options) -> Turn {
    let words = Texts {
        background_text: text("goes on"),
        stopped_text: text("stopped"),
        lost_text: text("cut off"),
    };
    Turn(Core::new(ResumePoint::default(), Box::new(NoRecorder), words, options))
}

/// A want in few words.
fn short(want: Want<Text>) -> String {
    match want {
        Want::AskModel { request, new_input: heard, half_answer: half } => {
            let (heard, half) = (["", " heard"][heard as usize], ["", " half"][half as usize]);
            format!("ask {request}{heard}{half}")
        }
        Want::CallTool { call, .. } => format!("call {call}"),
        Want::Cancel(Work::Ask(request)) => format!("stop ask {request}"),
        Want::Cancel(Work::Call(call)) => format!("stop call {call}"),
        Want::Cancel(Work::May(question)) => format!("no question {question}"),
        Want::MayCall { question, call: said } => format!("may {question} {}", said.id),
        Want::Cancel(Work::Wait(request)) => format!("stop waiting {request}"),
        Want::ComposeMessages { events, now_in_background: moved, cut_requests: cut, .. } => {
            let events: Vec<_> = events.into_iter().map(|one| one.content.0).collect();
            let cut: Vec<_> = cut.into_iter().map(|one| one.0).collect();
            format!("write {events:?} moved {moved:?} cut {cut:?}")
        }
        Want::CommitRows(row) => format!("commit {row}"),
        Want::WrapUpTurn { how, background: owes, .. } => format!("finish {how:?} owes {owes:?}"),
        Want::WaitForModel(request) => format!("wait {request}"),
        Want::Tell(Notice::TurnBegan) => "began".into(),
        Want::Tell(Notice::CallWaits { call, behind }) => format!("{call} behind {behind}"),
        Want::Tell(Notice::CallInBackground { call, .. }) => format!("{call} moves"),
        Want::Tell(Notice::TurnOver(how)) => format!("over {how:?}"),
        Want::Tell(Notice::EventSettled { tag, how }) => format!("event {tag} {how:?}"),
        Want::Tell(Notice::LineSwitched(_)) => "line".into(),
    }
}

impl Turn {
    /// These things happen, and the last of them leads to `wants`.
    #[track_caller]
    fn step<const N: usize>(&mut self, all: [Input<Text>; N], wants: &[&str]) -> &mut Self {
        let got = self.0.step_all(all).unwrap();
        assert_eq!(got.into_iter().map(short).collect::<Vec<_>>(), wants);
        self
    }

    /// The conversation, each message as `role: words`, a call as its id.
    #[track_caller]
    fn reads(&self, expected: &[&str]) {
        let brief = |one: &Message<Text>| {
            let block = |one: Block<Text>| match one {
                Block::Said(said) => said.0.trim().to_string(),
                Block::Call(call) => format!("+{}", call.id),
            };
            let said = one.blocks().map(block).collect::<Vec<_>>().join(" ");
            let answers = one
                .tool_call_id
                .as_ref()
                .map_or(String::new(), |id| format!(" for {id}"));
            let role = match one.role {
                Role::System => "system",
                Role::User => "user",
                Role::Assistant => "model",
                Role::Tool => "tool",
            };
            format!("{role}: {said}{answers}")
        };
        let read: Vec<_> = self
            .0
            .line()
            .messages()
            .iter()
            .map(|one| brief(one))
            .collect();
        assert_eq!(read, expected);
    }
}

fn comes(tag: u64, when: When) -> Input<Text> {
    let (content, sender) = (text(&format!("event {tag}")), "ann".to_string());
    Event { tag, content, kind: EventKind::Person, sender, when }
}

fn says(tag: u64) -> Input<Text> {
    comes(tag, When::Shared)
}

fn said(request: u64, words: &str) -> Input<Text> {
    ModelSaid { request, content: text(words) }
}

/// `how`: `ordered`, `background`, or nothing.
fn wrote(request: u64, id: &str, how: &str) -> Input<Text> {
    let said = ToolCall::new(id, "tool", text(""));
    let (ordered, background) = (how.contains("ordered"), how.contains("background"));
    let run = Run { name: "tool".into(), args: text(""), ordered, background, notify: true };
    ModelCalled { request, call: said, decision: Some(Decision::Run(run)) }
}

fn whole(request: u64) -> Input<Text> {
    ModelDone { request, instead: None, ask_again: false }
}

fn result(call: u64) -> Input<Text> {
    ToolResult { call, content: text(&format!("result {call}")), how: CallEnd::Ok }
}

#[test]
fn a_question_and_its_answer() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([said(1, "so "), said(1, "it is"), whole(1)], &["over Ok", "event 1 Ok"])
        .reads(&["user: event 1", "model: so it is"]);
}

#[test]
fn calls_start_while_the_model_writes_and_are_answered_in_its_order() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([wrote(1, "a", "ordered")], &["call 1"])
        .step([wrote(1, "b", "ordered")], &["2 behind 1"])
        .step([wrote(1, "c", "")], &["call 3"])
        .step([result(3)], &[])
        .step([result(1)], &["call 2"])
        .step([whole(1)], &[])
        .step([result(2)], &["ask 2"])
        .reads(&[
            "user: event 1",
            "model: +a +b +c",
            "tool: result 1 for a",
            "tool: result 2 for b",
            "tool: result 3 for c",
        ]);
}

/// A call that the host has not decided about.
fn unsure(request: u64, id: &str) -> Input<Text> {
    let ModelCalled { call: said, .. } = wrote(request, id, "") else {
        unreachable!()
    };
    ModelCalled { request, call: said, decision: None }
}

/// `how` as for `wrote`; `no` refuses.
fn allowed(question: u64, how: &str) -> Input<Text> {
    let ModelCalled { decision: Some(runs), .. } = wrote(1, "", how) else {
        unreachable!()
    };
    CallDecided {
        question,
        decision: if how == "no" {
            Decision::Refuse(text("no"))
        } else {
            runs
        },
    }
}

#[test]
fn what_stands_behind_an_undecided_call_waits_for_it() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([said(1, "I "), unsure(1, "a")], &["may 1 a"])
        .step([said(1, "look"), unsure(1, "b"), whole(1)], &["may 2 b"])
        .step([allowed(2, "")], &[])
        .step([allowed(1, "no")], &["call 2"])
        .step([allowed(1, ""), result(2)], &["ask 2"])
        .reads(&[
            "user: event 1",
            "model: I +a look +b",
            "tool: no for a",
            "tool: result 2 for b",
        ]);
}

#[test]
fn a_stop_takes_the_question_about_a_call_back() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([said(1, "I "), unsure(1, "a"), said(1, "look"), whole(1)], &["may 1 a"])
        // The request is over already, so only the question is left.
        .step(
            [StopTurn(StopFor::Nothing)],
            &["no question 1", "over Stopped", "event 1 Stopped"],
        )
        .step([allowed(1, "")], &[])
        .reads(&["user: event 1", "model: I look"]);
}

#[test]
fn a_call_in_the_background_tells_its_end_later() {
    let mut turn = turn(Options { wrap_up: true, ..Options::default() });
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([wrote(1, "a", "background"), whole(1)], &["call 1", "finish Ok owes [1]"])
        .step([TurnWrappedUp(3)], &["over Ok", "event 1 Ok"])
        .reads(&["user: event 1", "model: +a", "tool: goes on for a"]);
    turn.step([result(1)], &["began", "ask 2"]);
    turn.reads(&[
        "user: event 1",
        "model: +a",
        "tool: goes on for a",
        "user: result 1",
    ]);
}

#[test]
fn the_words_of_a_person_move_the_running_calls() {
    let mut turn = turn(ALL);
    turn.step([says(1)], &["write [\"event 1\"] moved [] cut []"])
        .step(
            [
                MessagesComposed {
                    ticket: 1,
                    messages: vec![text("one")],
                    background_texts: vec![],
                },
            ],
            &["began", "ask 1 heard"],
        )
        .step([wrote(1, "a", ""), whole(1)], &["call 1"])
        .step([says(2)], &["1 moves", "write [\"event 2\"] moved [1] cut []"])
        .step(
            [MessagesComposed {
                ticket: 2,
                messages: vec![text("two")],
                background_texts: vec![text("runs")],
            }],
            &["ask 2 heard"],
        )
        .reads(&["user: one", "model: +a", "tool: runs for a", "user: two"]);
}

#[test]
fn a_moved_call_is_answered_at_its_place() {
    let mut turn = turn(ALL);
    turn.step([says(1)], &["write [\"event 1\"] moved [] cut []"]);
    turn.step(
        [MessagesComposed { ticket: 1, messages: vec![text("one")], background_texts: vec![] }],
        &["began", "ask 1 heard"],
    );
    turn.step(
        [
            wrote(1, "a", ""),
            wrote(1, "b", ""),
            wrote(1, "c", ""),
            whole(1),
        ],
        &["call 1", "call 2", "call 3"],
    )
    .step([result(1), result(3)], &[])
    .step([MoveToBackground(2)], &["2 moves", "write [] moved [2] cut []"])
    .step(
        [MessagesComposed { ticket: 2, messages: vec![], background_texts: vec![text("runs")] }],
        &["ask 2"],
    )
    .reads(&[
        "user: one",
        "model: +a +b +c",
        "tool: result 1 for a",
        "tool: runs for b",
        "tool: result 3 for c",
    ]);
}

#[test]
fn the_end_of_a_call_is_told_as_long_as_its_message_stands() {
    for keeps in [2, 1] {
        let mut turn = turn(Options::default());
        turn.step([says(1)], &["began", "ask 1 heard"]).step(
            [
                wrote(1, "a", "background"),
                result(1),
                HoldEvents { let_waiting_join: false },
                whole(1),
            ],
            &["call 1", "over Ok", "event 1 Ok"],
        );
        let (of, note) = (turn.0.line().clone(), Message::new(Role::User, text("a note")));
        let to = if keeps == 2 { None } else { Some(1) };
        let pieces = vec![Piece::Old { from: 0, to }, Piece::New(note)];
        turn.step([SwitchLine { from: of, pieces, any_origin: false }], &["line"]);
        turn.step([ReleaseEvents], if keeps == 2 { &["began", "ask 2"] } else { &[] });
    }
}

#[test]
fn a_sub_agent_has_nobody_whose_words_move_its_calls() {
    let mut turn = turn(Options { background_on_message: false, ..Options::default() });
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([wrote(1, "a", ""), whole(1)], &["call 1"])
        .step([says(2)], &[])
        .step([result(1)], &["ask 2 heard"]);
}

#[test]
fn a_stop_waits_for_nothing_and_leaves_no_call_without_an_answer() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step(
            [
                said(1, "I look"),
                wrote(1, "a", "ordered"),
                wrote(1, "b", "ordered"),
            ],
            &["call 1", "2 behind 1"],
        )
        .step(
            [StopTurn(StopFor::Nothing)],
            &[
                "stop ask 1",
                "stop call 1",
                "over Stopped",
                "event 1 Stopped",
            ],
        )
        // A model cannot read on behind a call without an answer.
        .step([says(2)], &[])
        .step([result(1)], &["began", "ask 2 heard"])
        .reads(&[
            "user: event 1",
            "model: I look +a +b",
            "tool: stopped for b",
            "tool: result 1 for a",
            "user: event 2",
        ]);
}

#[test]
fn a_message_that_makes_way_names_what_it_cut() {
    let mut turn = turn(ALL);
    turn.step([says(1)], &["write [\"event 1\"] moved [] cut []"])
        .step(
            [
                MessagesComposed {
                    ticket: 1,
                    messages: vec![text("one")],
                    background_texts: vec![],
                },
            ],
            &["began", "ask 1 heard"],
        )
        .step([says(2)], &[])
        .step([StopTurn(StopFor::Event(2))], &["stop ask 1", "finish Stopped owes []"])
        .step(
            [TurnWrappedUp(2)],
            &[
                "over Stopped",
                "event 1 Stopped",
                "write [\"event 2\"] moved [] cut [\"event 1\"]",
            ],
        );
}

#[test]
fn a_broken_answer_goes_on_where_it_broke() {
    let mut turn = turn(Options { wait: true, ..Options::default() });
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step(
            [
                said(1, "half of"),
                ModelFailed { request: 1, temporary: true },
            ],
            &["wait 1"],
        )
        .step([WaitOver { request: 1, why: WaitEnd::Time }], &["ask 2 half"])
        .step([ModelFailed { request: 2, temporary: true }], &["wait 2"])
        .step(
            [WaitOver { request: 2, why: WaitEnd::GaveUp }],
            &["over Failed", "event 1 Failed"],
        );
}

#[test]
fn a_model_that_is_not_asked_ends_the_turn() {
    for (held, how) in [(false, TurnEnd::Refused), (true, TurnEnd::Suspended)] {
        let mut turn = turn(Options::default());
        let (over, event) = (format!("over {how:?}"), format!("event 1 {how:?}"));
        turn.step([says(1)], &["began", "ask 1 heard"])
            .step([ModelNotAsked { request: 1, suspend: held }], &[&over, &event]);
    }
}

#[test]
fn an_edit_begins_at_once_and_only_its_first_ordered_call_waits() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([wrote(1, "a", "ordered"), whole(1)], &["call 1"]);
    let (of, pieces) = (turn.0.line().clone(), vec![Piece::Old { from: 0, to: Some(0) }]);
    turn.step(
        [
            SwitchLine { from: of, pieces, any_origin: false },
            comes(2, When::First),
        ],
        &[
            "stop call 1",
            "over Stopped",
            "event 1 Stopped",
            "line",
            "began",
            "ask 2 heard",
        ],
    )
    .step([wrote(2, "b", "ordered"), wrote(2, "c", "")], &["2 behind 1", "call 3"])
    .step([UnblockBehind(1)], &["call 2"])
    .step([result(1)], &[])
    .reads(&["user: event 2"]);
}

#[test]
fn an_edit_puts_back_what_was_not_written_yet() {
    let mut turn = turn(Options { compose: true, ..Options::default() });
    let written = |ticket, one: &str| MessagesComposed {
        ticket,
        messages: vec![text(one)],
        background_texts: vec![],
    };
    let runs =
        MessagesComposed { ticket: 2, messages: vec![], background_texts: vec![text("runs")] };
    let again = |request| ModelDone { request, instead: None, ask_again: true };
    turn.step([says(1)], &["write [\"event 1\"] moved [] cut []"])
        .step([written(1, "one")], &["began", "ask 1 heard"])
        .step(
            [wrote(1, "a", "background"), whole(1)],
            &["call 1", "write [] moved [1] cut []"],
        )
        .step([runs], &["over Ok", "event 1 Ok"])
        .step([result(1)], &["write [\"result 1\"] moved [] cut []"])
        .step([written(4, "it ended")], &["began", "ask 2"])
        .step([says(2), again(2)], &["write [\"event 2\"] moved [] cut []"])
        .step([written(5, "two")], &["ask 3 heard"])
        .step([says(3), again(3)], &["write [\"event 3\"] moved [] cut []"]);
    // Nobody waits for the turn any more, and somebody edits. What stands behind the edit goes
    // with it, what nobody has written yet is still to be read.
    let (of, pieces) = (turn.0.line().clone(), vec![Piece::Old { from: 0, to: Some(1) }]);
    let wants = [
        "event 2 Dropped",
        "over Stopped",
        "line",
        "write [\"event 3\"] moved [] cut []",
    ];
    turn.step(
        [
            StopTurn(StopFor::NotNeeded),
            SwitchLine { from: of, pieces, any_origin: false },
        ],
        &wants,
    );
}

#[test]
fn a_summary_leaves_the_running_turn_alone() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"]).step(
        [said(1, "yes"), whole(1), says(2)],
        &["over Ok", "event 1 Ok", "began", "ask 2 heard"],
    );
    let (of, short) = (turn.0.line().clone(), Message::new(Role::User, text("in short")));
    turn.step([wrote(2, "a", "")], &["call 1"]);
    let pieces = vec![Piece::New(short), Piece::Old { from: 2, to: None }];
    turn.step(
        [SwitchLine { from: of.clone(), pieces: pieces.clone(), any_origin: false }],
        &["line"],
    )
    // The line it was made for is left: a second one comes too late.
    .step([SwitchLine { from: of, pieces, any_origin: false }], &[])
    .step([whole(2), result(1)], &["ask 3"])
    .reads(&[
        "user: in short",
        "user: event 2",
        "model: +a",
        "tool: result 1 for a",
    ]);
}

#[test]
fn going_back_between_a_call_and_its_answer_closes_it() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([wrote(1, "a", ""), whole(1), result(1)], &["call 1", "ask 2"]);
    let (of, pieces) = (turn.0.line().clone(), vec![Piece::Old { from: 0, to: Some(2) }]);
    turn.step(
        [SwitchLine { from: of, pieces, any_origin: false }],
        &["stop ask 2", "over Stopped", "event 1 Stopped", "line"],
    )
    .reads(&["user: event 1", "model: +a", "tool: cut off for a"]);
}

#[test]
fn what_cannot_have_happened_changes_nothing() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([wrote(1, "a", "ordered")], &["call 1"]);
    turn.step([wrote(1, "b", "ordered")], &["2 behind 1"]);
    let faults = [
        says(1),
        whole(2),
        result(2),
        result(3),
        wrote(1, "a", ""),
        ModelNotAsked { request: 1, suspend: false },
        TurnWrappedUp(9),
    ];
    for one in faults {
        let name = one.brief();
        let misuse = turn.0.step(one).expect_err(name.0);
        assert_eq!(misuse.lately.last(), Some(&("ModelCalled", 1)), "{name:?}");
    }
    turn.step([whole(1), result(1), result(2)], &["call 2", "ask 2"]);
    // What comes too late is no fault.
    turn.step([said(1, "late"), result(1), whole(1)], &[]);
}

/// The host has written one message for each of these.
fn wrote_down(ticket: u64, all: &[&str]) -> Input<Text> {
    MessagesComposed {
        ticket,
        messages: all.iter().map(|one| text(one)).collect(),
        background_texts: vec![],
    }
}

#[test]
fn a_request_that_was_taken_back_is_not_named() {
    let mut turn = turn(Options { compose: true, ..Options::default() });
    turn.step([says(1)], &["write [\"event 1\"] moved [] cut []"])
        .step(
            [
                DropEvent { tag: 1, stop_turn: true },
                says(2),
                StopTurn(StopFor::Waiting),
            ],
            &[],
        )
        .step(
            [wrote_down(1, &["one"])],
            &[
                "began",
                "over Stopped",
                "event 1 Stopped",
                "write [\"event 2\"] moved [] cut []",
            ],
        );
}

#[test]
fn what_was_cut_off_is_named_by_the_next_message_that_is_written() {
    let mut turn = turn(Options { compose: true, ..Options::default() });
    let again = |request| ModelDone { request, instead: None, ask_again: true };
    turn.step([says(1)], &["write [\"event 1\"] moved [] cut []"])
        .step([wrote_down(1, &["one"])], &["began", "ask 1 heard"])
        .step([says(2), again(1)], &["write [\"event 2\"] moved [] cut []"])
        // Nobody waits for the first any more, so the second is to open a turn. It is in the
        // conversation already, and no message is written that could name the third.
        .step([wrote_down(2, &["two"])], &["ask 2 heard"])
        .step([says(3), again(2)], &["write [\"event 3\"] moved [] cut []"])
        .step(
            [
                DropEvent { tag: 1, stop_turn: true },
                StopTurn(StopFor::Waiting),
            ],
            &[],
        )
        .step(
            [wrote_down(3, &["three"])],
            &[
                "over Stopped",
                "event 1 Stopped",
                "event 3 Stopped",
                "began",
                "ask 3 heard",
            ],
        )
        .step([whole(3)], &["over Ok", "event 2 Ok"])
        .step([says(4)], &["write [\"event 4\"] moved [] cut [\"event 3\"]"]);
}
