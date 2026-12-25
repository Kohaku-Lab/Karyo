//! From the rows of a name to where it stands.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::creature::conversation::{Line, Message, Role};
use crate::creature::protocol::{HalfAnswer, OpenCall, ResumePoint, UnreadEvent};
use crate::creature::session::log::Session;
use crate::creature::storage::StorageError;
use crate::creature::vocab::{
    CallEnd, Content, EventKind, Named, Reader, RowNo, Run, ToolCall, When,
};

/// Messages by the line they stand on.
type Lines<M> = HashMap<RowNo, Vec<Arc<M>>>;

impl Session {
    /// Where this name stands, by its rows.
    pub fn resume_point<C: Content>(&self, name: &str) -> Result<ResumePoint<C>, StorageError> {
        match read(self, Some(name), name)? {
            Found::ResumePoint(standing) => Ok(*standing),
            // A line that another name began.
            Found::Elsewhere => match read(self, None, name)? {
                Found::ResumePoint(standing) => Ok(*standing),
                Found::Elsewhere => Err(StorageError("a line of the session is missing".into())),
            },
        }
    }
}

enum Found<C> {
    ResumePoint(Box<ResumePoint<C>>),
    /// A line is made of one that the rows read do not have.
    Elsewhere,
}

/// The fields of a map by their names.
struct Fields<'a>(HashMap<&'a str, Reader<'a>>);

impl<'a> Fields<'a> {
    fn of(mut from: Reader<'a>) -> Option<Self> {
        let count = from.map()?;
        let mut fields = HashMap::with_capacity(count);
        for _ in 0..count {
            fields.insert(from.str()?, Reader(from.value()?));
        }
        Some(Fields(fields))
    }

    fn at(&self, name: &str) -> Option<Reader<'a>> {
        self.0.get(name).copied()
    }

    fn str(&self, name: &str) -> Option<&'a str> {
        self.at(name)?.str()
    }

    fn no(&self, name: &str) -> Option<RowNo> {
        self.at(name)?.uint()
    }

    fn nos(&self, name: &str) -> Vec<RowNo> {
        self.at(name).and_then(nos).unwrap_or_default()
    }

    /// A list of texts; empty when there is none.
    fn strs(&self, name: &str) -> Vec<String> {
        let read = |mut from: Reader<'_>| -> Option<Vec<String>> {
            (0..from.list()?)
                .map(|_| from.str().map(str::to_string))
                .collect()
        };
        self.at(name).and_then(read).unwrap_or_default()
    }

    /// None when it has no such field. A word of a later version means the next best.
    fn word<T: Named>(&self, name: &str) -> Option<T> {
        Some(T::named(self.str(name)?).unwrap_or(T::ELSE))
    }

    /// Parts of an answer, each with the number of calls before it.
    fn parts<C: Content>(&self, name: &str) -> Option<Vec<(usize, C)>> {
        let Some(mut all) = self.at(name) else {
            return Some(Vec::new());
        };
        let count = all.list()?;
        let mut part = || {
            let mut one = Reader(all.value()?);
            (one.list()? == 2).then_some(())?;
            Some((one.uint()? as usize, C::unpack(one.0)?))
        };
        (0..count).map(|_| part()).collect()
    }

    fn content<C: Content>(&self, name: &str) -> Option<C> {
        C::unpack(self.at(name)?.0)
    }

    fn is(&self, name: &str) -> bool {
        self.at(name).and_then(|mut value| value.bool()) == Some(true)
    }

    fn called<C: Content>(&self) -> Option<ToolCall<C>> {
        let (id, name) = (self.str("id")?.into(), self.str("name")?.into());
        Some(ToolCall { id, name, args: self.content("args")?, extra: self.content("extra") })
    }

    fn run<C: Content>(&self) -> Option<Run<C>> {
        Some(Run {
            name: self.str("name")?.into(),
            args: self.content("args")?,
            ordered: self.is("ordered"),
            background: self.is("background"),
            notify: self.is("notify"),
            after: self.strs("after"),
        })
    }

    fn message<C: Content>(&self) -> Option<Message<C>> {
        let mut calls = Vec::new();
        if let Some(mut all) = self.at("calls") {
            for _ in 0..all.list()? {
                calls.push(Fields::of(Reader(all.value()?))?.called()?);
            }
        }
        Some(Message {
            role: self.word::<Role>("role")?,
            said: match self.content("content") {
                Some(content) => vec![(0, content)],
                None => self.parts("blocks")?,
            },
            calls,
            call_rows: self.nos("call_rows"),
            tool_call_id: self.str("tool_call_id").map(str::to_string),
            source_rows: self.nos("source_rows"),
        })
    }
}

fn nos(mut from: Reader<'_>) -> Option<Vec<RowNo>> {
    (0..from.list()?).map(|_| from.uint()).collect()
}

struct Call<C> {
    said: ToolCall<C>,
    run: Option<Run<C>>,
    ended: Option<(RowNo, CallEnd, C)>,
}

struct Reading<C> {
    lines: Lines<Message<C>>,
    /// The line in use.
    line: RowNo,
    in_turn: bool,
    unread: BTreeMap<RowNo, UnreadEvent<C>>,
    calls: BTreeMap<RowNo, Call<C>>,
    /// The calls whose answer is not whole yet, and what the model had said before the last.
    half: Vec<RowNo>,
    text: Vec<(usize, C)>,
    /// The ends of calls that a message holds, or that nobody is to hear of.
    heard: HashSet<RowNo>,
    /// The words of events and ends of calls, for the messages that say the same.
    words: HashMap<RowNo, C>,
    /// The rows of calls and of their ends.
    of_calls: HashSet<RowNo>,
    /// What a stop left unfinished: not told yet, and told.
    cut: (Vec<RowNo>, Vec<RowNo>),
    elsewhere: bool,
}

impl<C: Content> Reading<C> {
    /// Take in a row. None: it cannot be read. `own`: it is of the name that is asked for.
    fn row(&mut self, no: RowNo, own: bool, bytes: &[u8]) -> Option<()> {
        let fields = Fields::of(Reader(bytes))?;
        let kind = fields.str("type")?;
        if matches!(kind, "event" | "call_ended") {
            self.words.insert(no, fields.content("content")?);
        }
        if matches!(kind, "call" | "call_ended") {
            self.of_calls.insert(no);
        }
        match kind {
            "message" => {
                let mut one: Message<C> = fields.message()?;
                if let Some(row) = fields.no("content_row") {
                    one.said = self
                        .words
                        .get(&row)
                        .map(|words| (0, words.clone()))
                        .into_iter()
                        .collect();
                    self.elsewhere |= one.said.is_empty();
                }
                if own {
                    for row in &one.source_rows {
                        self.unread.remove(row);
                        self.heard.insert(*row);
                    }
                    if one.role == Role::Assistant {
                        self.half.clear();
                    }
                }
                self.lines
                    .entry(fields.no("line")?)
                    .or_default()
                    .push(Arc::new(one));
            }
            "line" => self.new_line(no, own, &fields)?,
            _ if !own => {}
            "event" => {
                let unread = UnreadEvent {
                    tag: None,
                    row: no,
                    call: None,
                    sender: fields.str("sender")?.into(),
                    content: self.words.get(&no)?.clone(),
                    kind: fields.word::<EventKind>("kind")?,
                    when: fields.word::<When>("when")?,
                };
                self.unread.insert(no, unread);
            }
            "events_dropped" => {
                for row in fields.nos("events") {
                    self.unread.remove(&row);
                    self.heard.insert(row);
                }
            }
            "requests_cut" => self.cut = (fields.nos("events"), fields.nos("told")),
            "turn_began" => self.in_turn = true,
            "turn_over" => {
                self.in_turn = false;
                self.cut.1.clear();
            }
            "call" => {
                let said = Fields::of(fields.at("call")?)?.called()?;
                let run = match fields.at("run") {
                    Some(run) => Some(Fields::of(run)?.run()?),
                    None => None,
                };
                if self.half.is_empty() {
                    self.text.clear();
                }
                self.text.extend(fields.parts("text_before")?);
                self.half.push(no);
                self.calls.insert(no, Call { said, run, ended: None });
            }
            "call_ended" => {
                let (how, content) = (fields.word("how")?, self.words.get(&no)?.clone());
                if let Some(call) = self.calls.get_mut(&fields.no("call")?) {
                    call.ended = Some((no, how, content));
                }
            }
            _ => {}
        }
        Some(())
    }

    fn new_line(&mut self, no: RowNo, own: bool, fields: &Fields<'_>) -> Option<()> {
        let of = fields.no("from")?;
        let mut pieces = fields.at("pieces")?;
        let mut messages = Vec::new();
        for _ in 0..pieces.list()? {
            let piece = Reader(pieces.value()?);
            let Some(places) = nos(piece) else {
                messages.push(Arc::new(Fields::of(piece)?.message()?));
                continue;
            };
            let [from, to] = places[..] else {
                return None;
            };
            let Some(old) = self.lines.get(&of) else {
                self.elsewhere = true;
                continue;
            };
            messages.extend_from_slice(old.get(from as usize..to as usize)?);
        }
        self.lines.insert(no, messages);
        if own {
            self.line = no;
            self.half.clear();
        }
        Some(())
    }

    fn resume_point(mut self) -> Option<ResumePoint<C>> {
        let messages = self.lines.remove(&self.line).unwrap_or_default();
        let mut point =
            ResumePoint { line: Line::read(self.line, messages).ok()?, ..ResumePoint::default() };
        // A call that the line answers although it goes on has run in the background.
        let on_line: Vec<RowNo> = point
            .line
            .messages()
            .iter()
            .flat_map(|one| one.call_rows.iter().copied())
            .collect();
        point.of_calls = point
            .line
            .messages()
            .iter()
            .filter(|one| one.role == Role::User)
            .flat_map(|one| one.source_rows.iter().copied())
            .filter(|row| self.of_calls.contains(row))
            .collect();
        let last = point
            .line
            .messages()
            .iter()
            .rfind(|one| !one.calls.is_empty());
        let mut waits: HashSet<RowNo> = self.half.iter().copied().collect();
        if let Some(last) = last {
            let open = point.line.open_calls();
            let pairs = last.calls.iter().zip(&last.call_rows);
            waits.extend(
                pairs
                    .filter(|(call, _)| open.contains(&call.id))
                    .map(|(_, row)| *row),
            );
        }
        if !self.half.is_empty() {
            let calls = self
                .half
                .iter()
                .filter_map(|row| Some((*row, self.calls.get(row)?)));
            let calls = calls.map(|(row, call)| (row, call.said.clone())).collect();
            point.half_answer = Some(HalfAnswer { said: std::mem::take(&mut self.text), calls });
        }
        for row in on_line.into_iter().chain(self.half) {
            let Some(Call { said, run, ended }) = self.calls.remove(&row) else {
                continue;
            };
            // An answer names the row of the call itself when that is the last word on it.
            let notify = run.as_ref().is_some_and(|run| run.notify) && !self.heard.contains(&row);
            match (ended, waits.contains(&row)) {
                (Some((end, _, content)), true) => point.ended_calls.push((row, end, content)),
                (None, waited_for) if waited_for || notify => {
                    if let Some(run) = run {
                        let (name, background, rerun) = (said.name, !waited_for, false);
                        point
                            .open_calls
                            .push(OpenCall { row, name, run, background, rerun });
                    }
                }
                (Some((end, how, content)), false) if notify && !self.heard.contains(&end) => {
                    let (call, sender) = (Some((row, how)), said.name);
                    let (kind, when) = (EventKind::Other, When::Shared);
                    let (tag, row) = (None, end);
                    self.unread
                        .insert(end, UnreadEvent { tag, row, call, sender, content, kind, when });
                }

                _ => {}
            }
        }
        let words = |row: RowNo| Some((row, self.words.get(&row)?.clone()));
        point.in_turn = self.in_turn;
        point.cut_requests = self.cut.0.into_iter().filter_map(words).collect();
        point.told_requests = self.cut.1.into_iter().filter_map(words).collect();
        point.unread_events = self.unread.into_values().collect();
        Some(point)
    }
}

/// The row whose content a message says, when it has none of its own.
pub fn content_row(bytes: &[u8]) -> Option<RowNo> {
    Fields::of(Reader(bytes))?.no("content_row")
}

/// What a message says in parts, when calls or something else stand between.
pub fn blocks<C: Content>(bytes: &[u8]) -> Option<Vec<C>> {
    let parts = Fields::of(Reader(bytes))?.parts("blocks")?;
    Some(parts.into_iter().map(|(_, content)| content).collect())
}

/// The content in these bytes of a row.
pub fn content(bytes: &[u8]) -> Option<&[u8]> {
    Some(Fields::of(Reader(bytes))?.at("content")?.0)
}

/// Read the rows of `only`, or of all, for where `name` stands.
fn read<C: Content>(
    session: &Session,
    only: Option<&str>,
    name: &str,
) -> Result<Found<C>, StorageError> {
    let mut reading = Reading {
        lines: HashMap::new(),
        line: 0,
        in_turn: false,
        unread: BTreeMap::new(),
        calls: BTreeMap::new(),
        half: Vec::new(),
        text: Vec::new(),
        heard: HashSet::new(),
        words: HashMap::new(),
        of_calls: HashSet::new(),
        cut: Default::default(),
        elsewhere: false,
    };
    let mut broken = None;
    session.rows(only, 0, &mut |no, of, bytes| {
        if broken.is_none() && reading.row(no, of == name, bytes).is_none() {
            broken = Some(no);
        }
    })?;
    if reading.elsewhere {
        return Ok(Found::Elsewhere);
    }
    let unreadable = |no: RowNo| StorageError(format!("row {no} of the session cannot be read"));
    match broken {
        Some(no) => Err(unreadable(no)),
        None => reading
            .resume_point()
            .map(|standing| Found::ResumePoint(Box::new(standing)))
            .ok_or_else(|| unreadable(0)),
    }
}
