//! A host that reports in any order it may, people who press anything at any time, and a
//! program that is killed at any moment. Whatever happens, the promises of the kernel hold.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use common::*;
use karyo::creature::conversation::{Message, Piece, Role};
use karyo::creature::core::{Core, Options};
use karyo::creature::protocol::*;
use karyo::creature::session::Session;
use karyo::creature::storage::{Item, MemoryStorage, Storage};
use karyo::creature::vocab::*;

const NAME: &str = "agent";

/// What the host has seen of the present life of the program.
#[derive(Default)]
struct Seen {
    /// The calls of each answer that were to run, in their order.
    written: BTreeMap<RequestNo, Vec<String>>,
    alive: BTreeSet<Tag>,
    /// The ids of the calls by their numbers, as far as the kernel has given them.
    ids: BTreeMap<CallNo, String>,
    /// The ordered calls by their ids: the request, and which call of all it is.
    ordered: BTreeMap<String, (RequestNo, u64)>,
    /// Ordered calls that the calls behind them have to wait for.
    in_the_way: BTreeSet<String>,
    /// What the host will say when the kernel asks about a call.
    unsure: BTreeMap<String, Decision<Text>>,
    open: bool,
}

struct Host {
    kernel: Core<Text>,
    storage: Arc<MemoryStorage>,
    session: Session,
    options: Options,
    dice: Dice,
    seen: Seen,
    /// What the host still has to report.
    owes: Vec<Input<Text>>,
    asking: Option<RequestNo>,
    running: BTreeSet<CallNo>,
    commits: Option<RowNo>,
    /// How often of ten the disk refuses.
    refuses: u64,
    /// The rows that it refused last, while the host has not decided.
    refused: Option<RowNo>,
    /// Up to here the host goes on without the disk.
    skipped: RowNo,
    next_tag: Tag,
    next_id: u64,
    /// Every message that a person or a program sent, and whether somebody said that it is
    /// dropped.
    sent: BTreeMap<String, bool>,
    said_by: BTreeMap<Tag, (String, EventKind)>,
    closed: bool,
    /// Everything is to come to its end.
    closing: bool,
    log: Vec<String>,
}

fn opened(storage: &Arc<MemoryStorage>, options: Options) -> (Session, Core<Text>) {
    let session = Session::open(storage.clone()).unwrap();
    let standing = session.resume_point(NAME).unwrap();
    let writer = session.writer(NAME).unwrap();
    let kernel = Core::new(standing, Box::new(writer), words(), options);
    (session, kernel)
}

impl Host {
    fn new(seed: u64) -> Self {
        let mut dice = Dice::new(seed);
        let (compose, wrap_up) = (dice.one_in(2), dice.one_in(2));
        let refuses = dice.of(&[0, 0, 1, 5, 10]);
        let (wait, background_on_message) = (dice.one_in(2), !dice.one_in(4));
        let (choose, retry_on_message) = (dice.one_in(3), !dice.one_in(3));
        let options =
            Options { compose, wrap_up, wait, choose, background_on_message, retry_on_message };
        let storage = Arc::new(MemoryStorage::default());
        let (session, kernel) = opened(&storage, options);
        Host {
            kernel,
            storage,
            session,
            options,
            dice,
            seen: Seen::default(),
            owes: Vec::new(),
            asking: None,
            running: BTreeSet::new(),
            commits: None,
            refuses,
            refused: None,
            skipped: 0,
            next_tag: 0,
            next_id: 0,
            sent: BTreeMap::new(),
            said_by: BTreeMap::new(),
            closed: false,
            closing: false,
            log: Vec::new(),
        }
    }

    fn fail(&self, why: &str) -> ! {
        let shown = std::env::var("LOG")
            .ok()
            .and_then(|many| many.parse().ok())
            .unwrap_or(60);
        let last = self.log.len().saturating_sub(shown);
        println!("{}", self.log[last..].join("\n"));
        for one in self.kernel.line().messages() {
            println!("  | {:?} {:?} {:?} {:?}", one.role, one.said, one.call_rows, one.source_rows);
        }
        panic!("{why}")
    }

    fn step(&mut self, happened: Input<Text>) {
        self.step_all(vec![happened]);
    }

    fn step_all(&mut self, all: Vec<Input<Text>>) {
        for one in &all {
            self.log
                .push(format!("{one:?}").chars().take(200).collect());
            self.note(one);
        }
        match self.kernel.step_all(all) {
            Ok(wants) => {
                for (call, id, _) in self.kernel.open_calls() {
                    self.seen.ids.insert(call, id.to_string());
                }
                self.carry_out(wants);
            }
            Err((misuse, _)) => self.fail(&misuse.to_string()),
        }
        self.look();
    }

    /// Nobody waits for this call any more.
    fn passes(&mut self, call: CallNo) {
        if let Some(id) = self.seen.ids.get(&call) {
            self.seen.in_the_way.remove(id);
        }
    }

    fn note(&mut self, happened: &Input<Text>) {
        match happened {
            Input::MoveToBackground(call) | Input::UnblockBehind(call) | Input::StopCall(call) => {
                self.passes(*call);
            }
            Input::ToolResult { call, how, .. } => {
                if *how != CallEnd::IgnoredStop {
                    self.running.remove(call);
                }
                self.passes(*call);
            }
            Input::StopAll => {
                let calls: Vec<CallNo> = self.running.iter().copied().collect();
                calls.into_iter().for_each(|call| self.passes(call));
                self.note(&Input::StopTurn(StopFor::Nothing));
            }
            Input::StopTurn(_)
            | Input::DropEvent { tag: _, stop_turn: true }
            | Input::SwitchLine { .. } => {
                let runs = |call: &CallNo| self.seen.ids.get(call).cloned();
                let running: BTreeSet<String> = self.running.iter().filter_map(runs).collect();
                self.seen.in_the_way.retain(|id| running.contains(id));
            }
            _ => {}
        }
    }

    /// What holds after every step.
    fn look(&self) {
        let messages = self.kernel.line().messages();
        let mut open: Vec<&str> = Vec::new();
        for one in messages {
            match &one.tool_call_id {
                Some(id) => match open.iter().position(|other| other == id) {
                    Some(0) => drop(open.remove(0)),
                    // A stopped call that goes on is answered behind the others.
                    Some(at) => drop(open.remove(at)),
                    None => self.fail("an answer to nothing"),
                },
                None if !open.is_empty() => self.fail("a message between a call and its answer"),
                None => open.extend(one.calls.iter().map(|call| call.id.as_str())),
            }
        }
        if self.asking.is_some() && !open.is_empty() {
            self.fail("the model is asked behind a call without an answer");
        }
    }

    fn carry_out(&mut self, wants: Vec<Want<Text>>) {
        for want in wants {
            self.log.push(format!("    {want:?}"));
            match want {
                Want::AskModel { request, .. } => {
                    if self.asking.replace(request).is_some() {
                        self.fail("two requests at once");
                    }
                }
                Want::MayCall { question, tool_call: said } => {
                    match self.seen.unsure.remove(&said.id) {
                        Some(decision) => self.owes.push(Input::CallDecided { question, decision }),
                        None => self.fail("a question about a call that was decided"),
                    }
                }
                Want::Cancel(Work::May(_)) => {}
                Want::CallTool { call, id, run: label } => {
                    self.seen.ids.insert(call, id.clone());
                    if !self.running.insert(call) {
                        self.fail("a call runs twice");
                    }
                    if label
                        .after
                        .iter()
                        .any(|id| self.seen.in_the_way.contains(id))
                    {
                        self.fail("a call starts before one that it names");
                    }
                    if let (true, Some((request, at))) = (label.ordered, self.seen.ordered.get(&id))
                    {
                        let before = |other: &String| {
                            let Some((of, place)) = self.seen.ordered.get(other) else {
                                return false;
                            };
                            of == request && place < at
                        };
                        if self.seen.in_the_way.iter().any(before) {
                            self.fail("a call starts before the one it has to wait for");
                        }
                    }
                    if id.is_empty() {
                        continue;
                    }
                    let (id, mut there) = (id.as_bytes(), false);
                    let mut look = |_, _: &str, row: &[u8]| {
                        there |= row.windows(id.len()).any(|part| part == id);
                    };
                    self.storage.rows(0, &mut look).unwrap();
                    if !there && !self.is_skipped(id) {
                        self.fail("a call starts that is not on disk");
                    }
                }
                Want::Cancel(Work::Ask(request)) => {
                    if self.asking.take() != Some(request) {
                        self.fail("a request is stopped that does not run");
                    }
                }
                Want::Cancel(Work::Call(call)) => {
                    if !self.running.contains(&call) {
                        self.fail("a call is stopped that does not run");
                    }
                }
                Want::Cancel(Work::Wait(_)) => {}
                Want::ComposeMessages { ticket, events, now_in_background: moved, .. } => {
                    let said: Vec<String> = events.into_iter().map(|one| one.content.0).collect();
                    let said_here = said.clone();
                    // One message for all, or one for each.
                    let messages = match self.dice.one_in(2) {
                        true if !said.is_empty() => vec![Text(said.join("+"))],
                        _ => said.into_iter().map(Text).collect(),
                    };
                    let answers = vec![text("beside"); moved.len()];
                    let drop_events = self.dice.one_in(12);
                    let messages = if drop_events { Vec::new() } else { messages };
                    if drop_events {
                        for one in &said_here {
                            self.sent
                                .entry(one.clone())
                                .and_modify(|dropped| *dropped = true);
                        }
                    }
                    self.owes.push(Input::MessagesComposed {
                        ticket,
                        messages,
                        background_texts: answers,
                        drop_events,
                        also: vec![],
                        ask_anyway: false,
                    });
                }
                Want::ChooseEvents { ticket, events, .. } => {
                    if events.is_empty() {
                        self.fail("nothing to choose from");
                    }
                    let all = self.closing || self.dice.one_in(3);
                    let mut chosen: Vec<u64> = events.iter().map(|one| one.event).collect();
                    chosen.retain(|_| all || self.dice.one_in(2));
                    if self.dice.one_in(4) {
                        chosen.reverse();
                    }
                    self.owes
                        .push(Input::EventsChosen { ticket, events: chosen });
                }
                Want::WrapUpTurn { ticket, .. } => self.owes.push(Input::TurnWrappedUp(ticket)),
                Want::WaitForModel(request) => {
                    let by = self
                        .dice
                        .of(&[WaitEnd::Time, WaitEnd::NewModel, WaitEnd::GaveUp]);
                    self.owes.push(Input::WaitOver { request, why: by });
                }
                Want::CommitRows(row) => {
                    if self.commits.replace(row).is_some() {
                        self.fail("two commits at once");
                    }
                }
                Want::Tell(Notice::TurnBegan) => {
                    if std::mem::replace(&mut self.seen.open, true) {
                        self.fail("two turns at once");
                    }
                }
                Want::Tell(Notice::TurnOver(_)) => self.seen.open = false,
                Want::Tell(Notice::CallInBackground { call, still_blocks }) if !still_blocks => {
                    self.passes(call);
                }
                Want::Tell(Notice::EventSettled { tag, how }) => {
                    if !self.seen.alive.remove(&tag) {
                        self.fail("an event is settled twice");
                    }
                    let (said, kind) = self.said_by[&tag].clone();
                    if how == TurnEnd::Dropped
                        || how == TurnEnd::Stopped && kind == EventKind::Drive
                    {
                        // The end of a call is no message that somebody sent.
                        self.sent.entry(said).and_modify(|dropped| *dropped = true);
                    }
                }
                Want::Tell(_) => {}
            }
        }
    }

    /// Write what waits into the messages too.
    fn adds(&mut self, answer: &mut Input<Text>) {
        let Input::MessagesComposed { messages, also, .. } = answer else {
            return;
        };
        if messages.is_empty() || !self.dice.one_in(6) {
            return;
        }
        *also = self.kernel.waiting_events();
        // What a stop has put back stands in the conversation already.
        let written = self.messages();
        also.retain(|tag| !written.contains(&self.said_by[tag].0));
        for tag in also {
            let said = &self.said_by[tag].0;
            match messages[0].0.contains('+') {
                true => messages[0].0 += &format!("+{said}"),
                false => messages.push(Text(said.clone())),
            }
        }
    }

    /// Whether the host goes on although the row with this id is not on disk.
    fn is_skipped(&self, id: &[u8]) -> bool {
        let mut found = false;
        let mut look = |no, _: &str, row: &[u8]| {
            found |= no <= self.skipped && row.windows(id.len()).any(|part| part == id);
        };
        self.session.rows(None, 0, &mut look).unwrap();
        found
    }

    /// Something of what the host owes, in any order.
    fn work(&mut self) -> bool {
        let writes = self.asking.is_some() as usize;
        let commits = self.commits.is_some() as usize;
        let running: Vec<CallNo> = self.running.iter().copied().collect();
        let decides = self.refused.is_some() as usize;
        let choices = self.owes.len() + writes + commits + running.len() + decides;
        if choices == 0 {
            return false;
        }
        let mut at = self.dice.roll(choices as u64) as usize;
        if at < self.owes.len() {
            let mut one = self.owes.remove(at);
            self.adds(&mut one);
            self.step(one);
            return true;
        }
        at -= self.owes.len();
        if at < running.len() {
            let how = self.dice.of(&[
                CallEnd::Ok,
                CallEnd::Error,
                CallEnd::Stopped,
                CallEnd::IgnoredStop,
            ]);
            self.next_id += 1;
            let said = format!("<end {}>", self.next_id);
            // It is told once, or never when an edit has left it behind.
            self.sent.insert(said.clone(), true);
            let content = Text(said);
            self.step(Input::ToolResult { call: running[at], content, how });
        } else if at == choices - self.owes.len() - 1 && decides == 1 {
            let row = self.refused.take().unwrap();
            if self.dice.one_in(3) {
                self.skipped = row;
                self.step(Input::SkipCommit);
            } else {
                self.refuses = self.refuses.saturating_sub(self.dice.roll(3));
                self.step(Input::CommitAgain);
            }
        } else if at == running.len() && commits == 1 {
            let row = self.commits.take().unwrap();
            if self.dice.roll(10) < self.refuses {
                self.refused = Some(row);
                self.step(Input::RowsNotCommitted(row));
                return true;
            }
            self.session.commit(row).unwrap();
            self.step(Input::RowsCommitted(row));
        } else {
            self.write();
        }
        true
    }

    /// The model writes on.
    fn write(&mut self) {
        let Some(request) = self.asking else { return };
        let one = match self.dice.roll(14) {
            0..=2 => {
                // What begins with a star is another part of the answer.
                let content = text(self.dice.of(&["so ", "so ", "*thought"]));
                return self.step(Input::ModelSaid { request, content });
            }
            3..=7 => return self.call(request),
            8 => {
                let instead = self.dice.one_in(2).then(|| text("what stays"));
                Input::ModelFailed { request, temporary: false, instead, forget: request % 2 == 0 }
            }
            9 => Input::ModelFailed {
                request,
                temporary: true,
                instead: None,
                forget: request % 2 == 0,
            },
            10 => Input::ModelDone { request, instead: None, ask_again: true },
            11 => Input::ModelDone { request, instead: Some(text("other")), ask_again: false },
            _ => Input::ModelDone { request, instead: None, ask_again: false },
        };
        self.asking = None;
        self.step(one);
    }

    /// A call that stands in the text of the answer and has no id.
    fn call_in_text(&mut self, request: RequestNo) {
        let (name, args, after) = ("tool".to_string(), text("args"), Vec::new());
        let (background, notify) = (self.dice.one_in(4), !self.dice.one_in(4));
        let decision = match self.dice.one_in(6) {
            true => Decision::Refuse(text("no")),
            false => Decision::Run(Run { name, args, ordered: false, background, notify, after }),
        };
        let tool_call = ToolCall::new("", "tool", text("args"));
        self.step(Input::ModelCalled { request, tool_call, decision: Some(decision) });
    }

    fn call(&mut self, request: RequestNo) {
        if self.dice.one_in(4) {
            return self.call_in_text(request);
        }
        self.next_id += 1;
        let id = format!("id{};", self.next_id);
        let said = ToolCall::new(id.clone(), "tool", text("args"));
        let unsure = self.dice.one_in(3);
        let (ordered, background) = (self.dice.one_in(2), self.dice.one_in(4));
        let decision = match self.dice.one_in(6) {
            true => Decision::Refuse(text("no")),
            false => {
                if ordered {
                    self.seen
                        .ordered
                        .insert(id.clone(), (request, self.next_id));
                }
                let before = self.seen.written.entry(request).or_default();
                let after: Vec<String> = match self.dice.one_in(3) {
                    true => before
                        .iter()
                        .filter(|_| self.dice.one_in(2))
                        .cloned()
                        .collect(),
                    false => Vec::new(),
                };
                before.push(id.clone());
                if !background {
                    self.seen.in_the_way.insert(id.clone());
                }
                let (name, args) = (said.name.clone(), text("args"));
                let notify = !self.dice.one_in(4);
                Decision::Run(Run { name, args, ordered, background, notify, after })
            }
        };
        if unsure {
            self.seen.unsure.insert(id, decision);
            return self.step(Input::ModelCalled { request, tool_call: said, decision: None });
        }
        self.step(Input::ModelCalled { request, tool_call: said, decision: Some(decision) });
    }

    fn says(&mut self, kind: EventKind, when: When) {
        let one = self.message(kind, when);
        self.step(one);
    }

    fn message(&mut self, kind: EventKind, when: When) -> Input<Text> {
        self.next_tag += 1;
        let (tag, sender) = (self.next_tag, self.dice.of(&["a", "b"]).to_string());
        self.seen.alive.insert(tag);
        self.sent.insert(format!("<no {tag}>"), false);
        self.said_by.insert(tag, (format!("<no {tag}>"), kind));
        let content = Text(format!("<no {tag}>"));
        Input::Event { tag, content, kind, sender, when }
    }

    /// Something that nobody expected.
    fn surprise(&mut self) {
        let any_tag = 1 + self.dice.roll(self.next_tag.max(1));
        let last = self.seen.ids.last_key_value().map_or(0, |(call, _)| *call);
        let any_call = 1 + self.dice.roll(last.max(1));
        let no_call = last == 0;
        let one = match self.dice.roll(27) {
            0..=8 => {
                let kinds = [
                    EventKind::Person,
                    EventKind::Person,
                    EventKind::Other,
                    EventKind::Drive,
                    EventKind::Startup,
                ];
                let whens = [
                    When::Shared,
                    When::Shared,
                    When::Shared,
                    When::OwnTurn,
                    When::NoWake,
                ];
                let kind = self.dice.of(&kinds);
                let when = if kind == EventKind::Startup {
                    When::Shared
                } else {
                    self.dice.of(&whens)
                };
                return self.says(kind, when);
            }
            9 if self.dice.one_in(3) => Input::StopAll,
            9 => Input::StopTurn(StopFor::Nothing),
            10 => Input::StopTurn(StopFor::Waiting),
            11 => Input::StopTurn(StopFor::Event(any_tag)),
            12 => Input::StopTurn(StopFor::NotNeeded),
            13 => Input::DropEvent { tag: any_tag, stop_turn: false },
            14 => Input::DropEvent { tag: any_tag, stop_turn: true },
            15 if !no_call => Input::MoveToBackground(any_call),
            16 if !no_call => Input::UnblockBehind(any_call),
            17 if !no_call => Input::StopCall(any_call),
            18 => Input::HoldEvents { let_waiting_join: self.dice.one_in(2) },
            19 => Input::ReleaseEvents,
            20 => Input::WakeFor(self.kernel.waiting_events()),
            21 => Input::PauseTurns,
            22 => Input::ResumeTurns,
            23 => Input::DontWakeFor(vec![any_tag]),
            24 => return self.edit(),
            25 => return self.summary(),
            _ => return self.kill(),
        };
        self.step(one);
    }

    /// Go back to a message, and say something else or have it answered again.
    fn edit(&mut self) {
        let line = self.kernel.line().clone();
        let ends: Vec<usize> = (0..=line.messages().len())
            .filter(|to| {
                line.grow_unrecorded(&[Piece::Old { from: 0, to: Some(*to) }])
                    .is_ok()
            })
            .collect();
        let to = self.dice.of(&ends);
        let (old, asked) = (line.messages().len(), self.asking);
        let owes = line
            .grow_unrecorded(&[Piece::Old { from: 0, to: Some(to) }])
            .unwrap()
            .owes_answer();
        let pieces = vec![Piece::Old { from: 0, to: Some(to) }];
        let mut all =
            vec![Input::SwitchLine { from: line, pieces, any_origin: false, keep_turn: false }];
        match self.dice.one_in(2) {
            true => all.push(self.message(EventKind::Person, When::First)),
            false if owes => all.push(Input::AskAgain),
            false => {}
        }
        self.step_all(all);
        if to < old && asked.is_some() && self.asking == asked {
            self.fail("the model still answers the line that was left");
        }
    }

    /// Put a summary in the place of the beginning, while the turn goes on.
    fn summary(&mut self) {
        if self.dice.one_in(2) {
            return self.other_words();
        }
        let line = self.kernel.line().clone();
        let total = line.messages().len();
        let from = self.dice.roll(total as u64 + 1) as usize;
        let summary = Piece::New(Message::new(Role::User, text("summary")));
        let pieces = vec![summary, Piece::Old { from, to: None }];
        if from == total || line.grow_unrecorded(&pieces).is_err() {
            return;
        }
        let asked = self.asking;
        self.step(Input::SwitchLine { from: line, pieces, any_origin: false, keep_turn: false });
        if self.asking != asked {
            self.fail("a summary stopped the turn");
        }
    }

    /// Change what some messages say, and perhaps take the last away, while the turn goes on.
    fn other_words(&mut self) {
        let line = self.kernel.line().clone();
        let mut pieces = Vec::new();
        for (at, one) in line.messages().iter().enumerate() {
            pieces.push(match self.dice.one_in(4) {
                true => Piece::New(one.changed(one.said.clone(), one.calls.clone())),
                false => Piece::Old { from: at, to: Some(at + 1) },
            });
        }
        let keep_turn = self.dice.one_in(2);
        if keep_turn && self.dice.one_in(2) {
            pieces.pop();
        }
        let new = line.grow_unrecorded(&pieces);
        if new.is_err() || new.unwrap().open_calls() != line.open_calls() {
            return;
        }
        let (asked, running) = (self.asking, self.running.clone());
        self.step(Input::SwitchLine { from: line, pieces, any_origin: false, keep_turn });
        if self.asking != asked || self.running != running {
            self.fail("other words stopped the turn");
        }
    }

    /// The program ends here, without a word, and begins again.
    fn kill(&mut self) {
        self.log.push("KILL".into());
        if self.dice.one_in(2) {
            self.session.commit(0).unwrap();
        }
        self.session = Session::open(self.storage.clone()).unwrap();
        self.seen = Seen::default();
        let mut standing = self.session.resume_point::<Text>(NAME).unwrap();
        for one in &mut standing.unread_events {
            self.next_tag += 1;
            one.tag = Some(self.next_tag);
            self.seen.alive.insert(self.next_tag);
            self.said_by
                .insert(self.next_tag, (one.content.0.clone(), one.kind));
        }
        for one in &mut standing.open_calls {
            one.rerun = self.dice.one_in(2);
        }
        let writer = Box::new(self.session.writer(NAME).unwrap());
        self.kernel = Core::new(standing, writer, words(), self.options);
        self.owes.clear();
        (self.asking, self.commits) = (None, None);
        (self.refused, self.skipped) = (None, 0);
        self.running.clear();
        let mut kept = String::new();
        self.session
            .rows(None, 0, &mut |_, _, bytes| kept += &String::from_utf8_lossy(bytes))
            .unwrap();
        self.sent.retain(|said, _| kept.contains(said.as_str()));
        let wants = self.kernel.start();
        self.carry_out(wants);
        self.look();
    }

    /// Let everything come to its end.
    fn finish(&mut self) {
        self.closing = true;
        if self.dice.one_in(4) {
            let stop = self.dice.one_in(2);
            self.closed = true;
            self.step(Input::Close { stop });
        }
        self.step(Input::ResumeTurns);
        self.step(Input::ReleaseEvents);
        let mut has_said_all = self.closed;
        for _ in 0..3_000 {
            if self.work() {
                continue;
            }
            let waiting = self.kernel.waiting_events();
            if !self.kernel.in_turn() && waiting.is_empty() {
                if std::mem::replace(&mut has_said_all, true) {
                    break;
                }
                // The end of a call that was stopped with everything else is told with this.
                self.says(EventKind::Person, When::Shared);
                continue;
            }
            self.step(Input::WakeFor(waiting.clone()));
            if !self.kernel.in_turn() && self.kernel.waiting_events() == waiting {
                // What was set aside goes along with the next thing that comes.
                self.says(EventKind::Person, When::Shared);
                if !self.kernel.in_turn() {
                    self.fail("it hangs");
                }
            }
        }
        if self.kernel.in_turn() || !self.kernel.waiting_events().is_empty() {
            self.fail("it hangs");
        }
        if !self.seen.alive.is_empty() || self.seen.open {
            self.fail("somebody still waits for an event, or a turn has no end");
        }
        let open = self.kernel.line().open_calls();
        if !open.is_empty() && self.kernel.open_calls().is_empty() {
            self.fail("a call has no answer");
        }
        self.read_back();
        self.nothing_is_lost();
    }

    /// The rows alone tell where the agent stands.
    fn read_back(&self) {
        let standing = self.session.resume_point::<Text>(NAME).unwrap();
        let (read, is) = (standing.line.messages(), self.kernel.line().messages());
        if read.len() != is.len() || read.iter().zip(is).any(|(read, is)| read != is) {
            println!("read: {read:#?}");
            self.fail("the session has another conversation");
        }
        if !self.closed && !standing.unread_events.is_empty() {
            println!("unread: {:#?}", standing.unread_events);
            self.fail("the session has events that nobody read");
        }
    }

    /// All that stands in a message of any line.
    fn messages(&self) -> String {
        let (mut messages, mut rows) = (String::new(), BTreeMap::<u64, String>::new());
        self.session
            .rows(None, 0, &mut |no, _, bytes| {
                let row = String::from_utf8_lossy(bytes).into_owned();
                if row.contains("message") {
                    messages += says(bytes).map_or(row.as_str(), |other| rows[&other].as_str());
                }
                rows.insert(no, row);
            })
            .unwrap();
        messages
    }

    /// What was sent stands in a message of some line, once, or was taken back.
    fn nothing_is_lost(&self) {
        let messages = self.messages();
        let unread = self
            .session
            .resume_point::<Text>(NAME)
            .unwrap()
            .unread_events;
        for (said, dropped) in &self.sent {
            let times = messages.matches(said.as_str()).count();
            if times > 1 {
                self.fail(&format!("{said} was read {times} times"));
            }
            let waits = self.closed && unread.iter().any(|one| one.content.0 == *said);
            if times == 0 && !dropped && !waits {
                self.fail(&format!("{said} was lost"));
            }
        }
    }
}

/// The row whose content this message says, if it has none of its own.
fn says(row: &[u8]) -> Option<u64> {
    let mut row = Reader(row);
    let count = row.map()?;
    (0..count).find_map(|_| {
        let is_it = row.str()? == "content_row";
        let mut value = Reader(row.value()?);
        is_it.then(|| value.uint())?
    })
}

/// What the words for the next message of a person have to name, each request by itself.
fn names(kernel: &mut Core<Text>) -> Option<BTreeSet<String>> {
    let wants = kernel.step(Input::Event {
        tag: 1_000_000,
        content: text("on"),
        kind: EventKind::Person,
        sender: "a".into(),
        when: When::Shared,
    });
    wants.unwrap().into_iter().find_map(|want| match want {
        Want::ComposeMessages { cut_requests: cut, .. } => {
            // A message of several events is named as it stands, by its rows only the events.
            let is_event = |word: &&str| word.starts_with("<no");
            let words = cut.iter().flat_map(|one| match one.0.contains('+') {
                true => one.0.split('+').filter(is_event).collect(),
                false => vec![one.0.as_str()],
            });
            Some(words.map(str::to_string).collect())
        }
        _ => None,
    })
}

/// The program ends while nothing runs. Then the next message names the same requests as if it
/// had not ended.
#[test]
fn a_restart_forgets_no_request_that_was_cut_off() {
    let mut named = 0;
    for seed in 1..=20_000 {
        let mut host = Host::new(seed);
        host.options.compose = true;
        (host.session, host.kernel) = opened(&host.storage, host.options);
        for _ in 0..40 + host.dice.roll(80) {
            if host.dice.one_in(4) || !host.work() {
                host.surprise();
            }
        }
        if host.dice.one_in(2) {
            host.step(Input::StopTurn(StopFor::Waiting));
        }
        host.step(Input::ResumeTurns);
        host.step(Input::ReleaseEvents);
        while host.kernel.in_turn() && host.work() {}
        let kernel = &mut host.kernel;
        if kernel.in_turn()
            || !kernel.waiting_events().is_empty()
            || !kernel.line().open_calls().is_empty()
            || !host.running.is_empty()
        {
            continue;
        }
        host.session.commit(0).unwrap();
        let storage = Arc::new(MemoryStorage::default());
        let copy = &mut |no, name: &str, bytes: &[u8]| {
            storage.write(&[Item::Row { no, name, bytes }]).unwrap();
        };
        host.storage.rows(0, copy).unwrap();
        let (_session, mut again) = opened(&storage, host.options);
        let (is, read) = (names(&mut host.kernel), names(&mut again));
        if is != read {
            println!("in one life: {is:?}\nread again: {read:?}\nwith the seed {seed}");
            host.fail("a restart changes what was cut off");
        }
        named += is.is_some_and(|is| !is.is_empty()) as usize;
    }
    assert!(named > 300, "only {named} had a request to name");
}

#[test]
fn whatever_happens_nothing_is_lost_and_everything_ends() {
    let from = std::env::var("SEED")
        .ok()
        .and_then(|seed| seed.parse().ok());
    let seeds = match from {
        Some(seed) => seed..=seed,
        None => 1..=20_000,
    };
    for seed in seeds {
        let run = std::panic::catch_unwind(|| {
            let mut host = Host::new(seed);
            let restless = 2 + host.dice.roll(12);
            for _ in 0..120 {
                if host.dice.one_in(restless) || !host.work() {
                    host.surprise();
                }
            }
            host.finish();
        });
        if let Err(why) = run {
            println!("with the seed {seed}");
            std::panic::resume_unwind(why);
        }
    }
}

/// Wherever the program ends, it can go on from there: every call gets an answer, everything
/// unread is read, and a turn comes to its end.
#[test]
fn it_goes_on_behind_every_row() {
    for seed in 1..=300 {
        let mut host = Host::new(seed);
        for _ in 0..80 {
            if host.dice.one_in(8) || !host.work() {
                host.surprise();
            }
        }
        host.session.commit(0).unwrap();
        let mut rows = Vec::new();
        let mut each =
            |no, name: &str, bytes: &[u8]| rows.push((no, name.to_string(), bytes.to_vec()));
        host.storage.rows(0, &mut each).unwrap();
        for count in 0..=rows.len() {
            let storage = Arc::new(MemoryStorage::default());
            let items: Vec<Item<'_>> = rows[..count]
                .iter()
                .map(|(no, name, bytes)| Item::Row { no: *no, name, bytes })
                .collect();
            storage.write(&items).unwrap();
            let (session, mut kernel) = opened(&storage, Options::default());
            let mut left = kernel.start();
            let mut steps = 0;
            while let Some(want) = left.pop() {
                let one = match want {
                    Want::AskModel { request, .. } => {
                        Input::ModelDone { request, instead: Some(text("so")), ask_again: false }
                    }
                    Want::CommitRows(row) => Input::RowsCommitted(session.commit(row).unwrap()),
                    _ => continue,
                };
                left.extend(kernel.step(one).unwrap());
                steps += 1;
                assert!(steps < 500, "seed {seed}, row {count}: it does not come to an end");
            }
            let waits = Input::Event {
                tag: 1,
                content: text("on"),
                kind: EventKind::Person,
                sender: "a".into(),
                when: When::Shared,
            };
            let wants = kernel.step(waits).unwrap();
            assert!(
                wants
                    .iter()
                    .any(|want| matches!(want, Want::AskModel { .. })),
                "{seed} {count}"
            );
            assert!(kernel.line().open_calls().is_empty() && kernel.waiting_events().is_empty());
        }
    }
}
