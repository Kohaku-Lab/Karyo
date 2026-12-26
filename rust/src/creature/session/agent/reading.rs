//! From the rows of a name to where it stands.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::creature::conversation::{Line, Message, Role};
use crate::creature::packed::read::{nos, Fields};
use crate::creature::protocol::{HalfAnswer, OpenCall, ResumePoint, UnreadEvent};
use crate::creature::session::log::Session;
use crate::creature::storage::StorageError;
use crate::creature::vocab::{CallEnd, Content, EventKind, Reader, RowNo, Run, ToolCall, When};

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

struct Call<C> {
    said: ToolCall<C>,
    run: Option<Run<C>>,
    ended: Option<Ended<C>>,
}

struct Ended<C> {
    row: RowNo,
    how: CallEnd,
    content: C,
    no_wake: bool,
}

/// What a row tells of whoever reads of it in a message.
struct Told {
    /// None: the user.
    sender: Option<String>,
    how: Option<CallEnd>,
    call_id: Option<String>,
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
    /// What the messages that hold these rows tell of.
    told: HashMap<RowNo, Told>,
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
        self.tells(no, kind, &fields);
        match kind {
            "message" => {
                let mut one: Message<C> = fields.message()?;
                self.is_told(&mut one);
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
                let said = Fields::of(fields.at("tool_call")?)?.called()?;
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
                let no_wake = fields.is("no_wake");
                if let Some(call) = self.calls.get_mut(&fields.no("call")?) {
                    call.ended = Some(Ended { row: no, how, content, no_wake });
                }
            }
            _ => {}
        }
        Some(())
    }

    /// Remember who said what stands in this row, or which call it is about.
    fn tells(&mut self, no: RowNo, kind: &str, fields: &Fields<'_>) {
        let one = match kind {
            "event" => {
                let sender = fields.str("sender").filter(|sender| *sender != "user");
                Some(Told { sender: sender.map(String::from), how: None, call_id: None })
            }
            // Until its end is known it was lost.
            "call" => {
                let call = fields.at("tool_call").and_then(Fields::of);
                let text = |name| call.as_ref()?.str(name).map(String::from);
                let call_id = text("id").filter(|id| !id.is_empty());
                Some(Told { sender: text("name"), how: Some(CallEnd::Stopped), call_id })
            }
            "call_ended" => {
                let call = fields.no("call").and_then(|call| self.told.get(&call));
                call.map(|call| Told {
                    sender: call.sender.clone(),
                    how: fields.word("how"),
                    call_id: call.call_id.clone(),
                })
            }
            _ => None,
        };
        self.told.extend(one.map(|one| (no, one)));
    }

    /// What a message tells of, by the one row that it holds.
    fn is_told(&self, one: &mut Message<C>) {
        let ([row], false) = (&one.source_rows[..], one.role == Role::Assistant) else {
            return;
        };
        if let Some(told) = self.told.get(row) {
            one.how = told.how;
            if one.role == Role::User {
                (one.sender, one.call_id) = (told.sender.clone(), told.call_id.clone());
            }
        }
    }

    fn new_line(&mut self, no: RowNo, own: bool, fields: &Fields<'_>) -> Option<()> {
        let of = fields.no("from")?;
        let mut pieces = fields.at("pieces")?;
        let mut messages = Vec::new();
        for _ in 0..pieces.list()? {
            let piece = Reader(pieces.value()?);
            let Some(places) = nos(piece) else {
                let mut one = Fields::of(piece)?.message()?;
                self.is_told(&mut one);
                messages.push(Arc::new(one));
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
        // The end of a call without an id comes as an event.
        let has_id = |row: &&RowNo| {
            self.calls
                .get(row)
                .is_some_and(|one| !one.said.id.is_empty())
        };
        let mut waits: HashSet<RowNo> = self.half.iter().filter(has_id).copied().collect();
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
                (Some(end), true) => {
                    point.ended_calls.push((row, end.row, end.content, end.how));
                }
                (None, waited_for) if waited_for || notify => {
                    if let Some(run) = run {
                        let (name, background, rerun) = (said.name, !waited_for, false);
                        point
                            .open_calls
                            .push(OpenCall { row, name, run, background, rerun });
                    }
                }
                (Some(end), false) if notify && !self.heard.contains(&end.row) => {
                    let Ended { row: at, how, content, no_wake } = end;
                    let (call, sender) = (Some((row, how)), said.name);
                    let when = if no_wake { When::NoWake } else { When::Shared };
                    let (tag, row, kind) = (None, at, EventKind::Other);
                    self.unread
                        .insert(at, UnreadEvent { tag, row, call, sender, content, kind, when });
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
        told: HashMap::new(),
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
