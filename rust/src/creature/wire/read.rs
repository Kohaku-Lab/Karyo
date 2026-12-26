//! Inputs and options out of bytes.

use std::collections::HashMap;
use std::time::Duration;

use super::raw::Raw;
use super::shelf::KeptRow;
use crate::creature::conversation::{Line, Piece, Role};
use crate::creature::core::Core;
use crate::creature::host::{End, Retry, TimerNo, WantNo, PATIENCE};
use crate::creature::packed::read::Fields;
use crate::creature::protocol::Input;
use crate::creature::vocab::{
    CallEnd, Content, Decision, EventKind, Named, Reader, RowNo, Run, StopFor, Tag, ToolCall,
    TurnEnd, Value, WaitEnd, When,
};

/// Why something cannot be read.
pub type Why = String;

/// The words by which the host names events, and the numbers that a core has for them.
#[derive(Default)]
pub struct Tags {
    numbers: HashMap<String, Tag>,
    names: HashMap<Tag, String>,
    last: Tag,
}

impl Tags {
    pub fn number(&mut self, name: &str) -> Tag {
        if let Some(known) = self.numbers.get(name) {
            return *known;
        }
        let new = self.unnamed();
        self.numbers.insert(name.into(), new);
        self.names.insert(new, name.into());
        new
    }

    fn unnamed(&mut self) -> Tag {
        self.last += 1;
        self.last
    }

    /// 0, which no event has, when nobody knows the name.
    fn known(&self, name: &str) -> Tag {
        self.numbers.get(name).copied().unwrap_or(0)
    }

    fn all_known(&self, names: Vec<&str>) -> Vec<Tag> {
        names.into_iter().map(|name| self.known(name)).collect()
    }

    pub fn name(&self, tag: Tag) -> Option<&str> {
        self.names.get(&tag).map(String::as_str)
    }

    pub fn forget(&mut self, tag: Tag) -> Option<String> {
        let name = self.names.remove(&tag)?;
        self.numbers.remove(&name);
        Some(name)
    }
}

/// A map from the host. What is missing or nil is told apart from what is wrong.
pub struct Given<'a> {
    what: String,
    fields: Fields<'a>,
}

impl<'a> Given<'a> {
    pub fn new(what: &str, bytes: &'a [u8]) -> Result<Self, Why> {
        let fields = Fields::of(Reader(bytes))
            .ok_or_else(|| format!("{what} is no map with texts as names"))?;
        Ok(Given { what: what.into(), fields })
    }

    fn wrong(&self, name: &str, wanted: &str) -> Why {
        format!("{}: {name:?} is not {wanted}", self.what)
    }

    fn at(&self, name: &str) -> Option<Reader<'a>> {
        self.fields
            .at(name)
            .filter(|value| value.0.first() != Some(&0xc0))
    }

    /// What is there has to be such a value.
    fn read<T>(
        &self,
        name: &str,
        wanted: &str,
        read: impl FnOnce(Reader<'a>) -> Option<T>,
    ) -> Result<Option<T>, Why> {
        let Some(value) = self.at(name) else {
            return Ok(None);
        };
        read(value)
            .map(Some)
            .ok_or_else(|| self.wrong(name, wanted))
    }

    pub fn number(&self, name: &str) -> Result<Option<u64>, Why> {
        self.read(name, "a counting number", |mut value| value.uint())
    }

    fn no(&self, name: &str) -> Result<u64, Why> {
        self.number(name)?.ok_or_else(|| self.wrong(name, "there"))
    }

    pub fn is(&self, name: &str, otherwise: bool) -> Result<bool, Why> {
        let found = self.read(name, "true or false", |mut value| value.bool())?;
        Ok(found.unwrap_or(otherwise))
    }

    pub fn text(&self, name: &str) -> Result<Option<&'a str>, Why> {
        self.read(name, "a text", |mut value| value.str())
    }

    fn must_text(&self, name: &str) -> Result<&'a str, Why> {
        self.text(name)?.ok_or_else(|| self.wrong(name, "there"))
    }

    fn word<T: Named>(&self, name: &str, otherwise: T) -> Result<T, Why> {
        match self.text(name)? {
            Some(word) => {
                T::named(word).ok_or_else(|| self.wrong(name, "a word that is known here"))
            }
            None => Ok(otherwise),
        }
    }

    /// A content may be anything, nil too.
    fn content(&self, name: &str) -> Result<Raw, Why> {
        let value = self
            .fields
            .at(name)
            .ok_or_else(|| self.wrong(name, "there"))?;
        Raw::unpack(value.0).ok_or_else(|| self.wrong(name, "a value"))
    }

    pub fn some_content(&self, name: &str) -> Result<Option<Raw>, Why> {
        self.at(name).map(|_| self.content(name)).transpose()
    }

    /// The items of a list; none when there is no list.
    pub fn list(&self, name: &str) -> Result<Vec<&'a [u8]>, Why> {
        Ok(self.read(name, "a list", items)?.unwrap_or_default())
    }

    fn contents(&self, name: &str) -> Result<Vec<Raw>, Why> {
        let read = |bytes: &&[u8]| Raw::unpack(bytes).ok_or_else(|| self.wrong(name, "a value"));
        self.list(name)?.iter().map(read).collect()
    }

    pub fn numbers(&self, name: &str) -> Result<Vec<u64>, Why> {
        let read = |bytes: &&[u8]| {
            let number = Reader(bytes).uint();
            number.ok_or_else(|| self.wrong(name, "a list of counting numbers"))
        };
        self.list(name)?.iter().map(read).collect()
    }

    fn texts(&self, name: &str) -> Result<Vec<&'a str>, Why> {
        let read = |bytes: &&'a [u8]| {
            let text = Reader(bytes).str();
            text.ok_or_else(|| self.wrong(name, "a list of texts"))
        };
        self.list(name)?.iter().map(read).collect()
    }

    fn part(&self, name: &str) -> Result<Given<'a>, Why> {
        let value = self.at(name).ok_or_else(|| self.wrong(name, "there"))?;
        Given::new(&format!("{}: {name}", self.what), value.0)
    }

    fn tool_call(&self) -> Result<ToolCall<Raw>, Why> {
        let one = self.part("tool_call")?;
        Ok(ToolCall {
            id: one.must_text("id")?.into(),
            name: one.must_text("name")?.into(),
            args: one.content("args")?,
            extra: one.some_content("extra")?,
        })
    }

    /// A run that has no `name` or no `args` takes those of the call as the model `wrote` it.
    fn decision(&self, wrote: Option<&ToolCall<Raw>>) -> Result<Decision<Raw>, Why> {
        let one = self.part("decision")?;
        if one.fields.at("refuse").is_some() {
            return Ok(Decision::Refuse(one.content("refuse")?));
        }
        let run = one.part("run")?;
        let name = match (run.at("name"), wrote) {
            (None, Some(call)) => call.name.clone(),
            _ => run.must_text("name")?.into(),
        };
        let args = match (run.fields.at("args"), wrote) {
            (None, Some(call)) => call.args.clone(),
            _ => run.content("args")?,
        };
        Ok(Decision::Run(Run {
            name,
            args,
            ordered: run.is("ordered", false)?,
            background: run.is("background", false)?,
            notify: run.is("notify", true)?,
            after: run.texts("after")?.into_iter().map(String::from).collect(),
        }))
    }

    /// `retry`: true, or a map with the times that are to be others, in milliseconds.
    pub fn retry(&self) -> Result<Option<Retry>, Why> {
        let usual = Retry::default();
        match self.at("retry").map(|mut value| value.bool()) {
            None | Some(Some(false)) => return Ok(None),
            Some(Some(true)) => return Ok(Some(usual)),
            Some(None) => {}
        }
        let one = self.part("retry")?;
        let time = |name, usual| {
            let given = one.number(name)?;
            Ok::<_, Why>(given.map_or(usual, Duration::from_millis))
        };
        Ok(Some(Retry {
            first: time("first", usual.first)?,
            longest: time("longest", usual.longest)?,
            in_all: time("in_all", usual.in_all)?,
        }))
    }

    /// The rows that the host has kept; None when it wants no session.
    pub fn rows(&self) -> Result<Option<Vec<KeptRow>>, Why> {
        if self.at("rows").is_none() {
            return Ok(None);
        }
        let read = |bytes: &[u8]| -> Result<KeptRow, Why> {
            let row = Given::new("a row", bytes)?;
            let bytes = row.read("bytes", "bytes", |mut value| match value.any()? {
                Value::Bin(bytes) => Some(bytes.to_vec()),
                _ => None,
            })?;
            let bytes = bytes.ok_or_else(|| row.wrong("bytes", "there"))?;
            Ok((row.no("no")?, row.text("name")?.unwrap_or_default().into(), bytes))
        };
        self.list("rows")?
            .into_iter()
            .map(read)
            .collect::<Result<_, _>>()
            .map(Some)
    }
}

/// The values of a list, each with its own bytes. Nothing may stand behind it.
pub fn items(mut from: Reader<'_>) -> Option<Vec<&[u8]>> {
    let count = from.list()?;
    let mut all = Vec::with_capacity(count.min(16));
    for _ in 0..count {
        all.push(from.value()?);
    }
    from.0.is_empty().then_some(all)
}

/// `[from, to]` of the line, without `to` up to its end, or a new message.
fn piece(bytes: &[u8]) -> Result<Piece<Raw>, Why> {
    let wrong = || String::from("a piece is no message and no [from, to]");
    let mut from = Reader(bytes);
    match Reader(bytes).any() {
        Some(Value::List(count @ 1..=2)) => {
            from.any();
            let place = |from: &mut Reader<'_>| from.uint()?.try_into().ok();
            let begins = place(&mut from).ok_or_else(wrong)?;
            let ends = match count {
                2 if from.0 != [0xc0] => Some(place(&mut from).ok_or_else(wrong)?),
                _ => None,
            };
            Ok(Piece::Old { from: begins, to: ends })
        }
        Some(Value::Map(_)) => {
            let fields = Fields::of(from).ok_or_else(wrong)?;
            let role = fields.str("role").ok_or_else(wrong)?;
            Role::named(role).ok_or_else(|| format!("nobody knows a role {role:?}"))?;
            let mut one = fields.message().ok_or_else(wrong)?;
            // As a door has told it.
            (one.sender, one.how) = (fields.str("sender").map(String::from), fields.word("how"));
            one.call_id = fields.str("call_id").map(String::from);
            Ok(Piece::New(one))
        }
        _ => Err(wrong()),
    }
}

/// What a program says to a loop.
pub enum Said {
    Input(Input<Raw>),
    /// `why`: what a request failed of, or why it is not made.
    Answer(WantNo, Input<Raw>, Option<String>),
    Taken(WantNo),
    Started(WantNo, Duration),
    /// With its content, when that is a text: what the work failed of.
    Ended(WantNo, End<Raw>, Option<String>),
    Woke(TimerNo),
    Committed(RowNo),
    NotCommitted(RowNo),
    CommitAgain,
    SkipCommit,
    Save,
}

/// The same as `input`, with what only a loop understands.
pub fn said(bytes: &[u8], tags: &mut Tags, core: &Core<Raw>, line_no: u64) -> Result<Said, Why> {
    let mut one = Given::new("an input", bytes)?;
    let kind = one.must_text("type")?;
    one.what = kind.into();
    Ok(match kind {
        "answer" => {
            let what = one.at("input").ok_or_else(|| one.wrong("input", "there"))?;
            let input = input(what.0, tags, core, line_no)?;
            Said::Answer(one.no("want")?, input, one.text("why")?.map(String::from))
        }
        "taken" => Said::Taken(one.no("want")?),
        "started" => {
            let patience = one.number("patience")?.map(Duration::from_millis);
            Said::Started(one.no("want")?, patience.unwrap_or(PATIENCE))
        }
        "ended" => {
            let content = one.some_content("content")?;
            let why = one.text("content").ok().flatten().map(String::from);
            let how = match one.word("how", CallEnd::Ok)? {
                CallEnd::Ok => End::Done(content),
                CallEnd::Stopped => End::Cancelled,
                CallEnd::Error => End::Failed {
                    why: content.unwrap_or_else(|| Raw::Text(String::new())),
                    temporary: one.is("temporary", false)?,
                },
                _ => return Err(one.wrong("how", "ok, error or stopped")),
            };
            Said::Ended(one.no("want")?, how, why)
        }
        "woke" => Said::Woke(one.no("timer")?),
        "save" => Said::Save,
        "rows_committed" => Said::Committed(one.no("up_to")?),
        "rows_not_committed" => Said::NotCommitted(one.no("up_to")?),
        "commit_again" => Said::CommitAgain,
        "skip_commit" => Said::SkipCommit,
        _ => Said::Input(input(bytes, tags, core, line_no)?),
    })
}

/// One thing that happened. `line_no`: the line in use.
pub fn input(
    bytes: &[u8],
    tags: &mut Tags,
    core: &Core<Raw>,
    line_no: u64,
) -> Result<Input<Raw>, Why> {
    let mut one = Given::new("an input", bytes)?;
    let kind = one.must_text("type")?;
    one.what = kind.into();
    Ok(match kind {
        "event" => {
            let sender = one.text("sender")?.unwrap_or("user");
            let kind = match sender {
                "user" => EventKind::Person,
                _ => EventKind::Other,
            };
            let when = [
                (one.is("first", false)?, When::First),
                (one.is("own_turn", false)?, When::OwnTurn),
                (!one.is("wakes", true)?, When::NoWake),
            ];
            Input::Event {
                content: one.content("content")?,
                sender: sender.into(),
                kind: one.word("kind", kind)?,
                when: when
                    .into_iter()
                    .find(|(is_so, _)| *is_so)
                    .map_or(When::Shared, |(_, when)| when),
                tag: match one.text("tag")? {
                    Some(name) => tags.number(name),
                    None => tags.unnamed(),
                },
            }
        }
        "ask_again" => Input::AskAgain,
        "wake_for" | "dont_wake_for" => {
            let named = tags.all_known(one.texts("tags")?);
            match kind {
                "wake_for" => Input::WakeFor(named),
                _ => Input::DontWakeFor(named),
            }
        }
        "drop_event" => Input::DropEvent {
            tag: tags.known(one.must_text("tag")?),
            stop_turn: one.is("stop_turn", false)?,
        },
        "model_said" => {
            Input::ModelSaid { request: one.no("request")?, content: one.content("content")? }
        }
        "model_called" => {
            let tool_call = one.tool_call()?;
            let decision = match one.at("decision") {
                Some(_) => Some(one.decision(Some(&tool_call))?),
                None => None,
            };
            Input::ModelCalled { request: one.no("request")?, tool_call, decision }
        }
        "model_done" => Input::ModelDone {
            request: one.no("request")?,
            instead: one.some_content("instead")?,
            ask_again: one.is("ask_again", false)?,
        },
        "model_failed" => Input::ModelFailed {
            request: one.no("request")?,
            temporary: one.is("temporary", false)?,
            instead: one.some_content("instead")?,
            forget: one.is("forget", false)?,
        },
        "model_not_asked" => Input::ModelNotAsked {
            request: one.no("request")?,
            how: one.word("how", TurnEnd::Refused)?,
        },
        "call_decided" => {
            let question = one.no("question")?;
            // Of a call that is decided already the core does not take another decision.
            let gone = ToolCall::new("", "", Raw::Text(String::new()));
            let wrote = core.asked(question).map(|call| call.unwrap_or(&gone));
            Input::CallDecided { question, decision: one.decision(wrote)? }
        }
        "tool_result" => Input::ToolResult {
            call: one.no("call")?,
            content: one.content("content")?,
            how: one.word("how", CallEnd::Ok)?,
        },
        "messages_composed" => Input::MessagesComposed {
            ticket: one.no("ticket")?,
            messages: one.contents("messages")?,
            background_texts: one.contents("background_texts")?,
            drop_events: one.is("drop_events", false)?,
            also: tags.all_known(one.texts("also")?),
            ask_anyway: one.is("ask_anyway", false)?,
        },
        "events_chosen" => {
            Input::EventsChosen { ticket: one.no("ticket")?, events: one.numbers("events")? }
        }
        "turn_wrapped_up" => Input::TurnWrappedUp(one.no("ticket")?),
        "rows_committed" => Input::RowsCommitted(one.no("up_to")?),
        "rows_not_committed" => Input::RowsNotCommitted(one.no("up_to")?),
        "commit_again" => Input::CommitAgain,
        "skip_commit" => Input::SkipCommit,
        "wait_over" => {
            Input::WaitOver { request: one.no("request")?, why: one.word("why", WaitEnd::Time)? }
        }
        "stop_turn" => Input::StopTurn(match one.text("for_event")? {
            Some(name) => StopFor::Event(tags.number(name)),
            None if one.is("for_waiting", false)? => StopFor::Waiting,
            None if one.is("not_needed", false)? => StopFor::NotNeeded,
            None => StopFor::Nothing,
        }),
        "stop_call" => Input::StopCall(one.no("call")?),
        "stop_all" => Input::StopAll,
        "move_to_background" => Input::MoveToBackground(one.no("call")?),
        "unblock_behind" => Input::UnblockBehind(one.no("call")?),
        "switch_line" => {
            let pieces = one.list("pieces")?.into_iter().map(piece);
            Input::SwitchLine {
                pieces: pieces.collect::<Result<_, _>>()?,
                // Another number is a line that has been left: nothing happens.
                from: match one.number("line")? {
                    Some(meant) if meant != line_no => Line::default(),
                    _ => core.line().clone(),
                },
                any_origin: false,
                keep_turn: one.is("keep_turn", false)?,
            }
        }
        "hold_events" => Input::HoldEvents { let_waiting_join: one.is("let_waiting_join", false)? },
        "release_events" => Input::ReleaseEvents,
        "pause_turns" => Input::PauseTurns,
        "resume_turns" => Input::ResumeTurns,
        "close" => Input::Close { stop: one.is("stop", false)? },
        _ => return Err(format!("nobody knows an input {kind:?}")),
    })
}
