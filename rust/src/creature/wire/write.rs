//! Wants and what is there, as bytes.

use std::time::Duration;

use super::raw::Raw;
use super::read::Tags;
use super::shelf::{KeptRow, Shelf};
use crate::creature::conversation::Line;
use crate::creature::host::{Act, WantNo};
use crate::creature::packed::write::{called, message, nos, run, Fields};
use crate::creature::protocol::{Notice, ResumePoint, TurnEvent, Want};
use crate::creature::vocab::{Content, Named, Packer, RowNo, Work};

/// What the wants speak of besides.
pub struct Around<'a> {
    pub line: &'a Line<Raw>,
    pub line_no: u64,
    pub tags: &'a mut Tags,
    pub shelf: Option<&'a Shelf>,
    /// The rows that the host was asked for last, and the last that it got with them.
    pub asked: &'a mut (RowNo, RowNo),
    /// The number of the want, when the loop is here; else 0.
    pub want: WantNo,
}

pub fn messages(to: &mut Packer<'_>, line: &Line<Raw>) {
    to.list(line.messages().len());
    for one in line.messages() {
        let mut fields = Fields::new(to.0);
        message(&mut fields, one, None);
        if let Some(sender) = &one.sender {
            fields.str("sender", sender);
        }
        if let Some(how) = one.how {
            fields.str("how", how.name());
        }
        if let Some(id) = &one.call_id {
            fields.str("call_id", id);
        }
        fields.done();
    }
}

fn rows(to: &mut Packer<'_>, all: &[KeptRow]) {
    to.list(all.len());
    for (no, name, bytes) in all {
        let mut fields = Fields::new(to.0);
        fields.no("no", *no);
        fields.str("name", name);
        fields.field("bytes", |to| to.bin(bytes));
        fields.done();
    }
}

fn turn_event(fields: &mut Fields<'_>, one: &TurnEvent<Raw>, tags: &Tags) {
    fields.content("content", Some(&one.content));
    fields.str("sender", &one.sender);
    if let Some(tag) = one.tag.and_then(|tag| tags.name(tag)) {
        fields.str("tag", tag);
    }
    if let Some(call) = one.call {
        fields.no("call", call);
    }
    if let Some(how) = one.how {
        fields.str("how", how.name());
    }
}

/// False when there is nothing in it for the host.
pub fn want(to: &mut Vec<u8>, one: &Want<Raw>, around: &mut Around<'_>) -> bool {
    let is = |to, kind| Fields::of(to, kind);
    let mut fields;
    match one {
        Want::AskModel { request, new_input, half_answer } => {
            fields = is(to, "ask_model");
            fields.no("request", *request);
            fields.field("new_input", |to| to.bool(*new_input));
            fields.field("half_answer", |to| to.bool(*half_answer));
            fields.no("line", around.line_no);
            fields.field("messages", |to| messages(to, around.line));
        }
        Want::MayCall { question, tool_call } => {
            fields = is(to, "may_call");
            fields.no("question", *question);
            fields.field("tool_call", |to| called(to, tool_call));
        }
        Want::CallTool { call, id, run: how } => {
            fields = is(to, "call_tool");
            fields.no("call", *call);
            fields.str("id", id);
            fields.field("run", |to| run(to, how));
        }
        Want::Cancel(work) => {
            fields = is(to, "cancel");
            match work {
                Work::Ask(no) => fields.no("request", *no),
                Work::Call(no) => fields.no("call", *no),
                Work::Wait(no) => fields.no("wait", *no),
                Work::May(no) => fields.no("question", *no),
            }
        }
        Want::ComposeMessages { ticket, events, now_in_background, cut_requests, busy } => {
            fields = is(to, "compose_messages");
            fields.no("ticket", *ticket);
            fields.field("events", |to| {
                to.list(events.len());
                for one in events {
                    let mut fields = Fields::new(to.0);
                    turn_event(&mut fields, one, around.tags);
                    fields.done();
                }
            });
            fields.field("now_in_background", |to| nos(to, now_in_background));
            fields.field("cut_requests", |to| {
                to.list(cut_requests.len());
                cut_requests.iter().for_each(|one| one.pack(to.0));
            });
            fields.field("busy", |to| to.bool(*busy));
        }
        Want::ChooseEvents { ticket, at, events } => {
            fields = is(to, "choose_events");
            fields.no("ticket", *ticket);
            fields.str("at", at.name());
            fields.field("events", |to| {
                to.list(events.len());
                for one in events {
                    let mut fields = Fields::new(to.0);
                    fields.no("event", one.event);
                    turn_event(&mut fields, &one.what, around.tags);
                    fields.str("kind", one.kind.name());
                    fields.str("when", one.when.name());
                    fields.done();
                }
            });
        }
        Want::CommitRows(up_to) => {
            fields = is(to, "commit_rows");
            fields.no("up_to", *up_to);
            if let Some(shelf) = around.shelf {
                let last = shelf.owed(|all| fields.field("rows", |to| rows(to, all)));
                *around.asked = (*up_to, last.max(*up_to));
            }
        }
        Want::WrapUpTurn { ticket, how, background } => {
            fields = is(to, "wrap_up_turn");
            fields.no("ticket", *ticket);
            fields.str("how", how.name());
            fields.field("background", |to| nos(to, background));
        }
        Want::WaitForModel(request) => {
            fields = is(to, "wait_for_model");
            fields.no("request", *request);
        }
        Want::Tell(Notice::TurnBegan) => fields = is(to, "turn_began"),
        Want::Tell(Notice::CallWaits { call, behind }) => {
            fields = is(to, "call_waits");
            fields.no("call", *call);
            fields.no("behind", *behind);
        }
        Want::Tell(Notice::CallInBackground { call, still_blocks }) => {
            fields = is(to, "call_in_background");
            fields.no("call", *call);
            fields.field("still_blocks", |to| to.bool(*still_blocks));
        }
        Want::Tell(Notice::TurnOver(how)) => {
            fields = is(to, "turn_over");
            fields.str("how", how.name());
        }
        Want::Tell(Notice::EventSettled { tag, how }) => {
            // Who gave it no name cannot be told of it.
            let Some(name) = around.tags.forget(*tag) else {
                return false;
            };
            fields = is(to, "event_settled");
            fields.str("tag", &name);
            fields.str("how", how.name());
        }
        Want::Tell(Notice::LineSwitched(_)) => {
            fields = is(to, "line_switched");
            fields.no("line", around.line_no);
        }
        Want::Tell(Notice::AnswerTakenBack(request)) => {
            fields = is(to, "answer_taken_back");
            fields.no("request", *request);
        }
    }
    if around.want != 0 {
        fields.no("want", around.want);
    }
    fields.done();
    true
}

/// What the loop has to say besides the wants of the core.
pub fn act(to: &mut Vec<u8>, one: &Act<Raw>) {
    let milliseconds = |after: &Duration| after.as_millis() as u64;
    let mut fields;
    match one {
        Act::Cancel(want) => {
            fields = Fields::of(to, "cancel");
            fields.no("want", *want);
        }
        Act::CommitRefused { up_to, again } => {
            fields = Fields::of(to, "commit_refused");
            fields.no("up_to", *up_to);
            if let Some((timer, after)) = again {
                fields.no("timer", *timer);
                fields.no("after", milliseconds(after));
            }
        }
        Act::RequestFailed { why, again } => {
            fields = Fields::of(to, "request_failed");
            fields.str("why", why);
            if let Some((timer, after)) = again {
                fields.no("timer", *timer);
                fields.no("after", milliseconds(after));
            }
        }
        Act::TurnOver { how, why } => {
            fields = Fields::of(to, "turn_over");
            fields.str("how", how.name());
            if let Some(why) = why {
                fields.str("why", why);
            }
        }
        Act::Wake { timer, after } => {
            fields = Fields::of(to, "wake");
            fields.no("timer", *timer);
            fields.no("after", milliseconds(after));
        }
        Act::Quiet(is_quiet) => {
            fields = Fields::of(to, "quiet");
            fields.field("is_quiet", |to| to.bool(*is_quiet));
        }
        // These are wants of the core.
        Act::Give { .. } | Act::Commit(_) | Act::Tell(_) => return,
    }
    fields.done();
}

/// Where the core goes on, for the host to look at before it does.
pub fn resume_point(point: &ResumePoint<Raw>, line_no: u64) -> Vec<u8> {
    let mut to = Vec::new();
    let mut fields = Fields::of(&mut to, "resume_point");
    fields.field("in_turn", |to| to.bool(point.in_turn));
    fields.no("line", line_no);
    fields.field("messages", |to| messages(to, &point.line));
    fields.field("open_calls", |to| {
        to.list(point.open_calls.len());
        for one in &point.open_calls {
            let mut fields = Fields::new(to.0);
            fields.no("row", one.row);
            fields.str("name", &one.name);
            fields.field("run", |to| run(to, &one.run));
            fields.field("background", |to| to.bool(one.background));
            fields.done();
        }
    });
    fields.field("unread_events", |to| {
        to.list(point.unread_events.len());
        for one in &point.unread_events {
            let mut fields = Fields::new(to.0);
            fields.no("row", one.row);
            fields.content("content", Some(&one.content));
            fields.str("sender", &one.sender);
            fields.str("kind", one.kind.name());
            fields.str("when", one.when.name());
            if let Some((_, how)) = one.call {
                fields.str("how", how.name());
            }
            fields.done();
        }
    });
    fields.done();
    to
}
