//! Whole turns, written out: what goes in, and what the core wants then.

use super::{Core, Options, Texts};
use crate::creature::conversation::{Block, Message, Piece, Role};
use crate::creature::protocol::{Input, NoRecorder, Notice, ResumePoint, Want};
use crate::creature::vocab::testing::{text, Text};
use crate::creature::vocab::{
    CallEnd, Decision, EventKind, Named, Run, StopFor, ToolCall, TurnEnd, WaitEnd, When, Work,
};

use Input::*;

const ALL: Options = Options {
    compose: true,
    wrap_up: true,
    wait: true,
    choose: false,
    background_on_message: true,
    retry_on_message: true,
};

struct Turn(Core<Text>);

fn turn(options: Options) -> Turn {
    let words = Texts {
        background_text: text("goes on"),
        stopped_text: text("stopped"),
        halfway_text: text("halfway"),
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
        Want::MayCall { question, tool_call: said } => format!("may {question} {}", said.id),
        Want::Cancel(Work::Wait(request)) => format!("stop waiting {request}"),
        Want::ComposeMessages { events, now_in_background: moved, cut_requests: cut, .. } => {
            let events: Vec<_> = events.into_iter().map(|one| one.content.0).collect();
            let cut: Vec<_> = cut.into_iter().map(|one| one.0).collect();
            format!("write {events:?} moved {moved:?} cut {cut:?}")
        }
        Want::ChooseEvents { at, events, .. } => {
            let events: Vec<_> = events.iter().map(|one| one.event).collect();
            format!("choose {} {events:?}", at.name())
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
        Want::Tell(Notice::AnswerTakenBack(request)) => format!("taken back {request}"),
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
    let (content, sender) = (text(&format!("event {tag}")), "user".to_string());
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
    let run = Run {
        name: "tool".into(),
        args: text(""),
        ordered,
        background,
        notify: true,
        after: vec![],
    };
    ModelCalled { request, tool_call: said, decision: Some(Decision::Run(run)) }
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
    let ModelCalled { tool_call: said, .. } = wrote(request, id, "") else {
        unreachable!()
    };
    ModelCalled { request, tool_call: said, decision: None }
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
fn a_stop_takes_the_question_about_a_call_back_and_the_call_was_stopped() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([said(1, "I "), unsure(1, "a"), said(1, "look"), whole(1)], &["may 1 a"])
        // The request is over already, so only the question is left.
        .step(
            [StopTurn(StopFor::Nothing)],
            &["no question 1", "over Stopped", "event 1 Stopped"],
        )
        .step([allowed(1, "")], &[])
        .reads(&["user: event 1", "model: I +a look", "tool: stopped for a"]);
    // Whatever stands behind it was stopped too, also what was allowed.
    turn.step([says(2)], &["began", "ask 2 heard"])
        .step(
            [wrote(2, "b", ""), unsure(2, "c"), unsure(2, "d")],
            &["call 1", "may 2 c", "may 3 d"],
        )
        .step([allowed(3, "")], &[])
        .step(
            [StopTurn(StopFor::Nothing)],
            &[
                "stop ask 2",
                "no question 2",
                "stop call 1",
                "over Stopped",
                "event 2 Stopped",
            ],
        )
        .step([result(1), says(3)], &["began", "ask 3 heard"])
        .reads(&[
            "user: event 1",
            "model: I +a look",
            "tool: stopped for a",
            "user: event 2",
            "model: +b +c +d",
            "tool: stopped for c",
            "tool: stopped for d",
            "tool: result 1 for b",
            "user: event 3",
        ]);
    // A request that fails has never asked, and another line hears nothing of it.
    let fails = ModelFailed { request: 3, temporary: false, instead: None, forget: false };
    turn.step(
        [unsure(3, "e"), fails],
        &["may 4 e", "no question 4", "over Failed", "event 3 Failed"],
    );
    let line = turn.0.line().clone();
    let pieces = vec![Piece::Old { from: 0, to: Some(1) }];
    let other = SwitchLine { from: line, pieces, any_origin: false, keep_turn: false };
    turn.step([says(4)], &["began", "ask 4 heard"])
        .step([wrote(4, "f", ""), unsure(4, "")], &["call 2", "may 5 "]);
    turn.step(
        [other],
        &[
            "stop ask 4",
            "no question 5",
            "stop call 2",
            "over Stopped",
            "event 4 Stopped",
            "line",
        ],
    )
    .step([result(2), says(5)], &["began", "ask 5 heard"])
    .reads(&["user: event 1", "user: event 5"]);
}

#[test]
fn half_an_answer_that_is_taken_back_is_told() {
    let failed = |request, forget| ModelFailed { request, temporary: true, instead: None, forget };
    let mut turn = turn(Options { wait: true, ..Options::default() });
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([said(1, "Hel"), failed(1, true)], &["taken back 1", "wait 1"])
        .reads(&["user: event 1"]);
    // Nothing was said, so nothing is taken back.
    turn.step([WaitOver { request: 1, why: WaitEnd::Time }], &["ask 2"])
        .step([failed(2, true)], &["wait 2"]);
    turn.step([WaitOver { request: 2, why: WaitEnd::Time }], &["ask 3"])
        .step([said(3, "Hel"), failed(3, false)], &["wait 3"])
        .reads(&["user: event 1", "model: Hel"]);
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
        "user: [tool has ended] result 1",
    ]);
}

#[test]
fn the_words_of_a_person_move_the_running_calls() {
    let mut turn = turn(ALL);
    turn.step([says(1)], &["write [\"event 1\"] moved [] cut []"])
        .step(
            [MessagesComposed {
                ticket: 1,
                messages: vec![text("one")],
                background_texts: vec![],
                drop_events: false,
                also: vec![],
                ask_anyway: false,
            }],
            &["began", "ask 1 heard"],
        )
        .step([wrote(1, "a", ""), whole(1)], &["call 1"])
        .step([says(2)], &["1 moves", "write [\"event 2\"] moved [1] cut []"])
        .step(
            [MessagesComposed {
                ticket: 2,
                messages: vec![text("two")],
                background_texts: vec![text("runs")],
                drop_events: false,
                also: vec![],
                ask_anyway: false,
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
        [MessagesComposed {
            ticket: 1,
            messages: vec![text("one")],
            background_texts: vec![],
            drop_events: false,
            also: vec![],
            ask_anyway: false,
        }],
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
        [MessagesComposed {
            ticket: 2,
            messages: vec![],
            background_texts: vec![text("runs")],
            drop_events: false,
            also: vec![],
            ask_anyway: false,
        }],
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
        turn.step(
            [SwitchLine { from: of, pieces, any_origin: false, keep_turn: false }],
            &["line"],
        );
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
            [MessagesComposed {
                ticket: 1,
                messages: vec![text("one")],
                background_texts: vec![],
                drop_events: false,
                also: vec![],
                ask_anyway: false,
            }],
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
                ModelFailed { request: 1, temporary: true, instead: None, forget: false },
            ],
            &["wait 1"],
        )
        .step([WaitOver { request: 1, why: WaitEnd::Time }], &["ask 2 half"])
        .step(
            [ModelFailed { request: 2, temporary: true, instead: None, forget: false }],
            &["wait 2"],
        )
        .step(
            [WaitOver { request: 2, why: WaitEnd::GaveUp }],
            &["over Failed", "event 1 Failed"],
        );
}

#[test]
fn a_model_that_is_not_asked_ends_the_turn_as_the_host_says() {
    for how in [
        TurnEnd::Ok,
        TurnEnd::Refused,
        TurnEnd::Failed,
        TurnEnd::Suspended,
    ] {
        let mut turn = turn(Options::default());
        let (over, event) = (format!("over {how:?}"), format!("event 1 {how:?}"));
        turn.step([says(1)], &["began", "ask 1 heard"])
            .step([ModelNotAsked { request: 1, how }], &[&over, &event]);
    }
}

#[test]
fn a_host_that_says_so_waits_on_when_a_person_speaks() {
    let options = Options { wait: true, retry_on_message: false, ..Options::default() };
    let mut turn = turn(options);
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step(
            [ModelFailed { request: 1, temporary: true, instead: None, forget: false }],
            &["wait 1"],
        )
        .step([says(2)], &[])
        .step([WaitOver { request: 1, why: WaitEnd::Time }], &["ask 2 heard"]);
    turn.reads(&["user: event 1", "user: event 2"]);
}

#[test]
fn an_edit_begins_at_once_and_only_its_first_ordered_call_waits() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([wrote(1, "a", "ordered"), whole(1)], &["call 1"]);
    let (of, pieces) = (turn.0.line().clone(), vec![Piece::Old { from: 0, to: Some(0) }]);
    turn.step(
        [
            SwitchLine { from: of, pieces, any_origin: false, keep_turn: false },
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
        drop_events: false,
        also: vec![],
        ask_anyway: false,
    };
    let runs = MessagesComposed {
        ticket: 2,
        messages: vec![],
        background_texts: vec![text("runs")],
        drop_events: false,
        also: vec![],
        ask_anyway: false,
    };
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
            SwitchLine { from: of, pieces, any_origin: false, keep_turn: false },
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
        [SwitchLine {
            from: of.clone(),
            pieces: pieces.clone(),
            any_origin: false,
            keep_turn: false,
        }],
        &["line"],
    )
    // The line it was made for is left: a second one comes too late.
    .step([SwitchLine { from: of, pieces, any_origin: false, keep_turn: false }], &[])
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
        [SwitchLine { from: of, pieces, any_origin: false, keep_turn: false }],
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
        ModelNotAsked { request: 1, how: TurnEnd::Refused },
        ModelNotAsked { request: 1, how: TurnEnd::Dropped },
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
        drop_events: false,
        also: vec![],
        ask_anyway: false,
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

fn chosen(ticket: u64, events: &[u64]) -> Input<Text> {
    EventsChosen { ticket, events: events.to_vec() }
}

#[test]
fn the_host_chooses_what_a_turn_takes_and_when() {
    let mut turn =
        turn(Options { choose: true, background_on_message: false, ..Options::default() });
    turn.step([says(1), says(2)], &["choose idle [1, 2]"])
        // What comes meanwhile is not among them, and nothing opens without the host.
        .step([says(3)], &[])
        .step([chosen(1, &[])], &["choose idle [1, 2, 3]"])
        .step([chosen(2, &[2])], &["began", "ask 1 heard"]);
    turn.step([wrote(1, "a", "")], &["call 1"])
        .step([whole(1), result(1)], &["choose calls [1, 3]"])
        // Too late, and twice.
        .step([chosen(2, &[1])], &[])
        .step([chosen(4, &[3, 1])], &["ask 2 heard"])
        .step([chosen(4, &[1])], &[]);
    // At the end of a turn nothing is offered that was to wake nobody.
    turn.step(
        [comes(4, When::NoWake), comes(5, When::OwnTurn), whole(2)],
        &["choose end [4, 5]"],
    );
    turn.step([DropEvent { tag: 5, stop_turn: false }], &["event 5 Dropped"])
        .step([chosen(6, &[5])], &["over Ok", "event 2 Ok", "event 3 Ok", "event 1 Ok"]);
    turn.reads(&[
        "user: event 2",
        "model: +a",
        "tool: result 1 for a",
        "user: event 3",
        "user: event 1",
    ]);
}

#[test]
fn a_choice_that_is_owed_holds_up_no_stop_no_edit_and_no_end() {
    let options = Options { choose: true, ..Options::default() };
    let mut one = turn(options);
    one.step([says(1)], &["choose idle [1]"])
        .step([comes(2, When::First)], &["began", "ask 1 heard"]);
    one.step([said(1, "yes"), whole(1)], &["choose end [1]"])
        .step(
            [StopTurn(StopFor::Nothing)],
            &["over Stopped", "event 2 Stopped", "choose idle [1]"],
        )
        .step([PauseTurns, chosen(5, &[1])], &[])
        .step([ResumeTurns], &["choose idle [1]"]);
    assert!(one.0.in_turn());
    one.step([Close { stop: true }], &["event 1 Dropped"]);
    assert!(!one.0.in_turn());
}

#[test]
fn a_call_names_those_it_waits_for() {
    let behind = |id: &str, after: &[&str]| {
        let after = after.iter().map(|id| id.to_string()).collect();
        let run = Run { after, ..Run::new("tool", text("")) };
        ModelCalled {
            request: 1,
            tool_call: ToolCall::new(id, "tool", text("")),
            decision: Some(Decision::Run(run)),
        }
    };
    let mut turn = turn(Options { background_on_message: false, ..Options::default() });
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([wrote(1, "a", ""), wrote(1, "b", "")], &["call 1", "call 2"]);
    turn.step([behind("c", &["a", "b"])], &["3 behind 1"])
        .step([behind("d", &["c"])], &["4 behind 3"]);
    assert!(turn.0.step(behind("e", &["d", "x"])).is_err(), "there is no such call");
    turn.step([whole(1), result(1)], &["3 behind 2"])
        .step([result(2)], &["call 3"])
        .step([result(3)], &["call 4"])
        .step([result(4)], &["ask 2"]);
}

#[test]
fn an_edit_while_the_end_of_a_left_call_is_written_down_opens_no_turn_for_it() {
    let mut turn = turn(Options { compose: true, ..Options::default() });
    turn.step([says(1)], &["write [\"event 1\"] moved [] cut []"])
        .step([wrote_down(1, &["event 1"])], &["began", "ask 1 heard"]);
    turn.step([wrote(1, "a", "background")], &["call 1"])
        .step([whole(1)], &["write [] moved [1] cut []"]);
    let moved = MessagesComposed {
        ticket: 2,
        messages: vec![],
        background_texts: vec![text("goes on")],
        drop_events: false,
        also: vec![],
        ask_anyway: false,
    };
    turn.step([moved], &["over Ok", "event 1 Ok"])
        .step([result(1)], &["write [\"result 1\"] moved [] cut []"]);
    let from = turn.0.line().clone();
    let pieces = vec![Piece::Old { from: 0, to: Some(1) }];
    turn.step(
        [SwitchLine { from, pieces, any_origin: false, keep_turn: false }],
        &["over Stopped", "line"],
    );
    turn.step([wrote_down(3, &["result 1"])], &[]);
    assert!(!turn.0.in_turn());
}

#[test]
fn what_the_host_leaves_out_moves_no_calls() {
    let mut turn = turn(Options { choose: true, ..Options::default() });
    turn.step([says(1)], &["choose idle [1]"])
        .step([chosen(1, &[1])], &["began", "ask 1 heard"])
        .step([wrote(1, "a", ""), wrote(1, "b", ""), says(2)], &["call 1", "call 2"])
        // The host is asked once the answer is whole, and once for each new word.
        .step([whole(1)], &["choose running [2]"])
        .step([says(3)], &[])
        .step([chosen(3, &[])], &["choose running [2, 3]"])
        .step([chosen(4, &[])], &[])
        .step([result(1)], &[])
        .step([says(4)], &["choose running [2, 3, 4]"])
        // The calls are over before the host has said a word.
        .step([result(2)], &["choose calls [2, 3, 4]"])
        .step([chosen(5, &[2])], &[])
        .step([chosen(6, &[3])], &["ask 2 heard"]);
    turn.reads(&[
        "user: event 1",
        "model: +a +b",
        "tool: result 1 for a",
        "tool: result 2 for b",
        "user: event 3",
    ]);
}

#[test]
fn what_the_host_takes_while_calls_run_sends_them_to_the_background() {
    let mut turn = turn(Options { choose: true, ..Options::default() });
    turn.step([says(1)], &["choose idle [1]"])
        .step([chosen(1, &[1])], &["began", "ask 1 heard"])
        .step([wrote(1, "a", ""), whole(1)], &["call 1"])
        .step([says(2)], &["choose running [2]"])
        .step([chosen(3, &[2])], &["1 moves", "ask 2 heard"]);
    turn.reads(&[
        "user: event 1",
        "model: +a",
        "tool: goes on for a",
        "user: event 2",
    ]);
}

#[test]
fn words_that_are_held_move_no_calls_until_they_are_released() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([wrote(1, "a", ""), whole(1)], &["call 1"])
        .step([HoldEvents { let_waiting_join: false }, says(2)], &[])
        .step([ReleaseEvents], &["1 moves", "ask 2 heard"]);
}

/// The calls of a model that writes them into its text have no ids.
fn in_text(turn: &mut Turn) {
    turn.step([says(1)], &["write [\"event 1\"] moved [] cut []"])
        .step([wrote_down(1, &["event 1"])], &["began", "ask 1 heard"])
        .step([said(1, "I look"), wrote(1, "", ""), wrote(1, "", "")], &["call 1", "call 2"]);
}

#[test]
fn the_ends_of_calls_without_an_id_make_one_message_with_what_joined() {
    let mut turn = turn(Options { compose: true, ..Options::default() });
    in_text(&mut turn);
    turn.step([whole(1), result(2)], &[])
        .step([result(1)], &["write [\"result 1\", \"result 2\"] moved [] cut []"])
        .step([wrote_down(2, &["both"])], &["ask 2"]);
    turn.reads(&["user: event 1", "model: I look", "user: both"]);
}

#[test]
fn a_call_without_an_id_goes_to_the_background_in_the_words_of_the_host() {
    let mut turn = turn(Options { compose: true, ..Options::default() });
    in_text(&mut turn);
    turn.step([whole(1), result(1)], &[]).step(
        [says(2)],
        &[
            "2 moves",
            "write [\"result 1\", \"event 2\"] moved [2] cut []",
        ],
    );
    let words = MessagesComposed {
        ticket: 2,
        messages: vec![text("one ended, one goes on"), text("event 2")],
        background_texts: vec![text("")],
        drop_events: false,
        also: vec![],
        ask_anyway: false,
    };
    turn.step([words], &["ask 2 heard"]);
    turn.reads(&[
        "user: event 1",
        "model: I look",
        "user: one ended, one goes on",
        "user: event 2",
    ]);
}

#[test]
fn a_stop_tells_what_has_ended_and_later_what_ends_after_it() {
    let mut turn = turn(Options { compose: true, ..Options::default() });
    in_text(&mut turn);
    turn.step([whole(1), result(1)], &[])
        .step(
            [StopTurn(StopFor::Nothing)],
            &["stop call 2", "write [\"result 1\"] moved [] cut []"],
        )
        .step([wrote_down(2, &["result 1"])], &["over Stopped", "event 1 Stopped"])
        // Nobody asks the model before the other one has ended.
        .step([says(2)], &[])
        .step([result(2)], &["write [\"event 2\"] moved [] cut []"]);
    turn.reads(&[
        "user: event 1",
        "model: I look",
        "user: result 1",
        "user: result 2",
    ]);
}

#[test]
fn an_event_without_a_message_opens_no_request_unless_the_line_owes_an_answer() {
    let mut turn = turn(Options { compose: true, ..Options::default() });
    let says_nothing = |ticket| MessagesComposed {
        ticket,
        messages: vec![],
        background_texts: vec![],
        drop_events: true,
        also: vec![],
        ask_anyway: false,
    };
    turn.step([says(1)], &["write [\"event 1\"] moved [] cut []"])
        .step([says_nothing(1)], &["began", "over Ok", "event 1 Ok"]);
    turn.0
        .add(Message::new(Role::User, text("written before")))
        .unwrap();
    turn.step([says(2)], &["write [\"event 2\"] moved [] cut []"])
        .step([says_nothing(3)], &["began", "ask 1 heard"]);
}

#[test]
fn a_changed_message_still_has_its_calls() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([wrote(1, "a", "background"), whole(1)], &["call 1", "over Ok", "event 1 Ok"]);
    let from = turn.0.line().clone();
    let called = &from.messages()[1];
    let shorter = called.changed(vec![(0, text("shorter"))], called.calls.clone());
    let pieces = vec![
        Piece::Old { from: 0, to: Some(1) },
        Piece::New(shorter),
        Piece::Old { from: 2, to: None },
    ];
    turn.step([SwitchLine { from, pieces, any_origin: false, keep_turn: false }], &["line"])
        .step([says(2)], &["began", "ask 2 heard"])
        .step([said(2, "two"), whole(2)], &["over Ok", "event 2 Ok"]);
    let from = turn.0.line().clone();
    let pieces = vec![Piece::Old { from: 0, to: Some(3) }];
    turn.step([SwitchLine { from, pieces, any_origin: false, keep_turn: false }], &["line"])
        .step([result(1)], &["began", "ask 3"]);
}

#[test]
fn a_line_that_the_host_shortens_keeps_the_turn_that_asks() {
    let mut turn = turn(Options::default());
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([said(1, "one"), whole(1)], &["over Ok", "event 1 Ok"])
        .step([says(2)], &["began", "ask 2 heard"]);
    let from = turn.0.line().clone();
    let pieces = vec![Piece::New(Message::new(Role::User, text("short")))];
    turn.step([SwitchLine { from, pieces, any_origin: false, keep_turn: true }], &["line"])
        .step([said(2, "two"), whole(2)], &["over Ok", "event 2 Ok"]);
    turn.reads(&["user: short", "model: two"]);
}

#[test]
fn a_line_at_rest_may_bring_calls_that_nobody_runs() {
    let mut turn = turn(Options::default());
    let from = turn.0.line().clone();
    let call = ToolCall { id: "a".into(), name: "look".into(), args: text(""), extra: None };
    let pieces = vec![Piece::New(Message::of_model(vec![], vec![(0, call)]))];
    turn.step([SwitchLine { from, pieces, any_origin: false, keep_turn: true }], &["line"])
        .step([says(1)], &["began", "ask 1 heard"]);
    turn.reads(&["model: +a", "tool: cut off for a", "user: event 1"]);
}

#[test]
fn what_stays_of_a_failed_answer_is_what_the_host_says() {
    let mut turn = turn(Options::default());
    let failed =
        ModelFailed { request: 1, temporary: false, instead: Some(text("half")), forget: false };
    turn.step([says(1)], &["began", "ask 1 heard"])
        .step([said(1, "ha"), failed], &["over Failed", "event 1 Failed"]);
    turn.reads(&["user: event 1", "model: half"]);
}
