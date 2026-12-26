//! One thing in, a list of wants out.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::Arc;

use super::asking::{Asking, Piece};
use super::course::{Course, Stops};
use super::keeping::Keeping;
use super::Misuse;
use crate::creature::conversation::{Line, Message};
use crate::creature::protocol::{Input, Notice, Recorder, ResumePoint, Row, Want};
use crate::creature::vocab::{CallEnd, CallNo, Content, RowNo, Run, StopFor, Tag, ToolCall};

/// What a step wants, in its order.
pub type Wants<C> = Vec<Want<C>>;

/// How many of the last inputs a [`Misuse`] shows.
const REMEMBERED: usize = 24;

/// Which wants the host carries out. Without them the core goes on by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// `ComposeMessages`; without it each event is a message, with its sender in front unless
    /// that is `user`.
    pub compose: bool,
    /// `WrapUpTurn`; without it a turn just ends.
    pub wrap_up: bool,
    /// `WaitForModel`; without it a broken answer ends the turn.
    pub wait: bool,
    /// `ChooseEvents`; without it a turn takes all that may join it, and one that keeps its
    /// own turn alone.
    pub choose: bool,
    /// Whether the words of a person move the running calls to the background. A sub-agent has
    /// nobody who would wait.
    pub background_on_message: bool,
    /// Whether the words of a person end a `WaitForModel`, and the model is asked again.
    pub retry_on_message: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            compose: false,
            wrap_up: false,
            wait: false,
            choose: false,
            background_on_message: true,
            retry_on_message: true,
        }
    }
}

/// What the model reads as the answer to a call that has no result.
#[derive(Clone, Debug)]
pub struct Texts<C> {
    /// It goes on in the background. Not used with `Options::compose`.
    pub background_text: C,
    /// It was stopped before it began, or before somebody said whether it may.
    pub stopped_text: C,
    /// It was stopped while it ran, and said nothing of its own. Only a loop knows of that: the
    /// `Kernel`, or a `Host`.
    pub halfway_text: C,
    /// The program ended while it ran, or the conversation came back to it later.
    pub lost_text: C,
}

impl Default for Texts<String> {
    fn default() -> Self {
        Texts {
            background_text: "[it goes on, and its end is told later]".into(),
            stopped_text: "[stopped]".into(),
            halfway_text: "[stopped while it ran: it may have done some of its work]".into(),
            lost_text: "[cut off: it may have done some of its work]".into(),
        }
    }
}

/// What somebody asked for, with the rows of the events in it.
#[derive(Clone)]
pub(super) struct Request<C> {
    pub rows: Vec<RowNo>,
    pub content: C,
}

/// Where an event comes from.
pub(super) struct Source<C> {
    pub tag: Option<Tag>,
    /// The call whose end it is, if the program has not begun anew since.
    pub call: Option<CallNo>,
    /// How that call ended; None for what is no end of a call.
    pub how: Option<CallEnd>,
    /// What the model calls it.
    pub call_id: Option<String>,
    pub sender: String,
    /// None: the wish to answer once more.
    pub content: Option<C>,
    pub row: RowNo,
    /// Whether a message holds it.
    pub written: bool,
    /// The message that holds it, or that of the call whose end it is.
    pub message: Option<Arc<Message<C>>>,
    /// What is answered once more, when it is that wish.
    pub ask_again: Vec<Request<C>>,
}

/// What belongs to a call that is not answered yet.
pub(super) struct Running<C> {
    pub id: String,
    pub name: String,
    pub row: RowNo,
    /// How it runs, until the host was told.
    pub run: Option<Run<C>>,
    /// The message of the model that has it.
    pub message: Option<Arc<Message<C>>>,
    /// Its result, the row of that, and how it ended.
    pub result: Option<(C, RowNo, CallEnd)>,
    /// Whether the conversation has no answer to it yet.
    pub unanswered: bool,
}

/// The answer to a call. `how`: how it ended; None when it goes on.
pub(super) struct Answer<C> {
    pub call: CallNo,
    pub id: String,
    pub name: String,
    pub content: C,
    pub row: RowNo,
    pub how: Option<CallEnd>,
}

/// What the host is making words for.
#[derive(Default)]
pub(super) struct Composing {
    pub events: Vec<u64>,
    pub now_in_background: Vec<CallNo>,
    /// Whether they are to name requests that were cut off.
    pub names_cut: bool,
}

/// The core of one agent.
pub struct Core<C: Content> {
    pub(super) course: Course,
    pub(super) line: Line<C>,
    pub(super) options: Options,
    pub(super) texts: Texts<C>,
    /// What the session had, until the first step.
    pub(super) resume: Option<Box<ResumePoint<C>>>,
    /// What the model has said in the present answer, each part with the number of calls before
    /// it, and what it has called.
    pub(super) said: Vec<(usize, C)>,
    pub(super) wrote: Vec<(CallNo, RowNo, ToolCall<C>)>,
    /// What of it waits for a decision.
    pub(super) asking: Asking<C>,
    pub(super) events: BTreeMap<u64, Source<C>>,
    /// What the requests said that a stop left unfinished.
    pub(super) cut: BTreeMap<u64, Vec<Request<C>>>,
    /// The rows of these as they were last written: not told yet, and told.
    pub(super) cut_rows: (Vec<RowNo>, Vec<RowNo>),
    /// Rows that messages take although nobody asked for anything there: of calls that ended
    /// beside a turn.
    pub(super) of_calls: HashSet<RowNo>,
    pub(super) tags: HashMap<Tag, u64>,
    pub(super) running: BTreeMap<CallNo, Running<C>>,
    /// Answers to calls that are not in the conversation yet.
    pub(super) answers: Vec<Answer<C>>,
    pub(super) composing: Composing,
    /// An event the turn makes way for as soon as it is there.
    pub(super) makes_way_for: Option<Tag>,
    pub(super) keeping: Keeping<C>,
    pub(super) wants: Wants<C>,
    pub(super) lately: VecDeque<(&'static str, u64)>,
}

impl<C: Content> Core<C> {
    pub fn new(
        resume: ResumePoint<C>,
        record: Box<dyn Recorder<C> + Send + Sync>,
        texts: Texts<C>,
        options: Options,
    ) -> Self {
        Core {
            course: Course::new(options),
            line: resume.line.clone(),
            options,
            texts,
            resume: Some(Box::new(resume)),
            said: Vec::new(),
            wrote: Vec::new(),
            asking: Asking::default(),
            events: BTreeMap::new(),
            cut: BTreeMap::new(),
            cut_rows: Default::default(),
            of_calls: HashSet::new(),
            tags: HashMap::new(),
            running: BTreeMap::new(),
            answers: Vec::new(),
            composing: Composing::default(),
            makes_way_for: None,
            keeping: Keeping::new(record),
            wants: Vec::new(),
            lately: VecDeque::with_capacity(REMEMBERED),
        }
    }

    /// Go on by itself with what was not done when the program ended: events that wait, a turn
    /// that had not ended, the end of a call that was lost. Without it the model hears of that
    /// with the next turn.
    pub fn start(&mut self) -> Wants<C> {
        let had_a_turn = self.resume.as_ref().is_some_and(|one| one.in_turn);
        let lost = self.settle_in();
        self.course.wake_for(&lost);
        if had_a_turn && !self.in_turn() && self.course.nothing_opens() && self.line.owes_answer() {
            self.ask_again();
        }
        self.run()
    }

    /// Take in one thing that happened. A thing that cannot have happened changes nothing;
    /// one that merely comes too late is ignored.
    pub fn step(&mut self, input: Input<C>) -> Result<Wants<C>, Misuse> {
        self.take_in(0, input)?;
        Ok(self.run())
    }

    /// Take in several things of one moment. A turn opens after the last of them, so that all
    /// can share it. When one does not fit, those before it hold, and their wants come with
    /// the error.
    pub fn step_all(
        &mut self,
        input: impl IntoIterator<Item = Input<C>>,
    ) -> Result<Wants<C>, (Misuse, Wants<C>)> {
        self.settle_in();
        for (at, one) in input.into_iter().enumerate() {
            if let Err(misuse) = self.take_in(at, one) {
                return Err((misuse, self.run()));
            }
        }
        Ok(self.run())
    }

    pub fn texts(&self) -> &Texts<C> {
        &self.texts
    }

    pub fn line(&self) -> &Line<C> {
        &self.line
    }

    /// Put a message behind the line while no turn runs, such as a system prompt.
    pub fn add(&mut self, one: Message<C>) -> Result<(), crate::creature::conversation::LineError> {
        self.line.add(one, self.keeping.record())
    }

    /// Whether a turn runs, or the host chooses what one opens with. Without one, calls may still run in the background.
    pub fn in_turn(&self) -> bool {
        self.course.in_turn()
    }

    /// The tags of the events that no turn has taken, oldest first. What was there before the
    /// program began has none.
    pub fn waiting_events(&self) -> Vec<Tag> {
        let tag = |event: &u64| self.events.get(event).and_then(|source| source.tag);
        self.course.waiting().iter().filter_map(tag).collect()
    }

    /// The calls that run or wait: the number, the id that the model gave, and the name.
    pub fn open_calls(&self) -> Vec<(CallNo, &str, &str)> {
        let open = |call: &&CallNo| {
            self.course
                .calls()
                .get(**call)
                .is_some_and(|c| !c.is_over())
        };
        let of = self.running.iter().filter(|(call, _)| open(call));
        of.map(|(call, one)| (*call, one.id.as_str(), one.name.as_str()))
            .collect()
    }

    fn take_in(&mut self, at: usize, input: Input<C>) -> Result<(), Misuse> {
        self.settle_in();
        self.check(&input).map_err(|what| Misuse {
            what,
            at,
            lately: self.lately.iter().copied().collect(),
        })?;
        if self.lately.len() == REMEMBERED {
            self.lately.pop_front();
        }
        self.lately.push_back(input.brief());
        match input {
            Input::Event { tag, content, kind, sender, when } => {
                self.came(tag, content, kind, sender, when);
            }
            Input::AskAgain => self.ask_again(),
            Input::WakeFor(tags) => self.course.wake_for(&self.known(&tags)),
            Input::DontWakeFor(tags) => self.course.dont_wake_for(&self.known(&tags)),
            Input::DropEvent { tag, stop_turn: false } => {
                if let Some(event) = self.tags.get(&tag) {
                    self.course.drop_event(*event);
                }
            }
            Input::DropEvent { tag, stop_turn: true } => {
                if let Some(event) = self.tags.get(&tag) {
                    self.course.drop_event_or_stop(*event);
                }
            }
            Input::ModelSaid { request, content } if self.course.is_current(request) => {
                self.hears(Piece::Said(content));
            }
            Input::ModelCalled { request, tool_call: said, decision }
                if self.course.is_current(request) =>
            {
                self.hears(Piece::Called { question: 0, said, decision });
            }
            Input::ModelDone { request, instead, ask_again } if self.course.is_current(request) => {
                self.hears(Piece::Whole { instead, ask_again });
            }
            Input::ModelFailed { request, temporary: passes, instead, forget }
                if self.course.is_current(request) && !self.asking.is_whole() =>
            {
                self.course.begun();
                self.breaks_off(false);
                if let Some(content) = instead {
                    self.said = vec![(0, content)];
                } else if forget && self.wrote.is_empty() && !self.said.is_empty() {
                    self.said.clear();
                    self.tell(Notice::AnswerTakenBack(request));
                }
                let said = self.close_answer();
                self.course.failed(said, passes && self.options.wait);
            }
            Input::CallDecided { question, decision } => self.decided(question, decision),
            Input::ModelSaid { .. }
            | Input::ModelCalled { .. }
            | Input::ModelDone { .. }
            | Input::ModelFailed { .. } => {}
            Input::ModelNotAsked { request, how } => self.course.not_asked(request, how),
            Input::ToolResult { call, content, how } => self.ended(call, content, how),
            Input::MessagesComposed {
                ticket,
                messages,
                background_texts: answers,
                also,
                ask_anyway,
                ..
            } => {
                self.takes_also(ticket, &also);
                self.composed(ticket, messages, answers, ask_anyway)
            }
            Input::EventsChosen { ticket, events } => self.course.chosen(ticket, &events),
            Input::TurnWrappedUp(ticket) => self.course.wrapped_up(ticket),
            Input::RowsCommitted(row) => {
                let ready = self.keeping.committed(row);
                self.begin_calls(ready);
            }
            Input::RowsNotCommitted(row) => self.keeping.not_committed(row),
            Input::CommitAgain => self.keeping.commit_again(),
            Input::SkipCommit => {
                let ready = self.keeping.skip_commit();
                self.begin_calls(ready);
            }
            Input::WaitOver { request, why: by } => self.course.wait_over(request, by),
            Input::StopTurn(way) => self.stop(way),
            Input::StopCall(call) => self.course.stop_call(call),
            Input::StopAll => {
                self.stop(StopFor::Nothing);
                self.course.stop_background();
            }
            Input::MoveToBackground(call) => self.course.move_to_background(call),
            Input::UnblockBehind(call) => self.course.unblock_behind(call),
            Input::SwitchLine { from: of, pieces, any_origin, keep_turn } => {
                self.switch_line(of, &pieces, any_origin, keep_turn)
            }
            Input::HoldEvents { let_waiting_join } => self.course.hold(let_waiting_join),
            Input::ReleaseEvents => self.course.release(),
            Input::PauseTurns => self.course.pause(true),
            Input::ResumeTurns => self.course.pause(false),
            Input::Close { stop } => self.course.close(stop),
        }
        self.carry_out();
        Ok(())
    }

    pub(super) fn stop(&mut self, way: StopFor) {
        self.makes_way_for = None;
        match way {
            StopFor::Nothing => self.course.stop(Stops::Nothing),
            StopFor::Waiting => self.course.stop(Stops::Waiting),
            StopFor::NotNeeded => self.course.not_needed(),
            StopFor::Event(tag) => match self.tags.get(&tag) {
                Some(event) => self.course.stop(Stops::Event(*event)),
                None => self.makes_way_for = Some(tag),
            },
        }
    }

    /// Open a turn if one can, and give out what is wanted.
    fn run(&mut self) -> Wants<C> {
        self.course.open_next();
        self.carry_out();
        if let Some(row) = self.keeping.next_commit() {
            self.wants.push(Want::CommitRows(row));
        }
        std::mem::take(&mut self.wants)
    }

    pub(super) fn keep(&mut self, row: Row<'_, C>) -> RowNo {
        self.keeping.keep(row)
    }
}
