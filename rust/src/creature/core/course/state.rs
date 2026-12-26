//! What is known of the running turn.

use super::super::step::Options;
use super::Act;
use crate::creature::calls::Calls;
use crate::creature::queue::{JoinLimits, Queue, QueuedEvent};
use crate::creature::vocab::{CallNo, RequestNo, TicketNo, TurnEnd, WaitEnd, When};

/// What follows when the words are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    Ask,
    End(TurnEnd),
}

/// What the core waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// An event.
    Idle,
    /// The words of what the turn takes.
    Composing {
        opening: bool,
        then: Then,
    },
    /// The word which events the turn takes. `asks_again`: the model is asked in any case.
    Choosing {
        asks_again: bool,
    },
    /// The first piece of the answer, or the word that the model is not asked.
    Asked,
    Answering,
    /// The service of the model.
    WaitingForModel,
    /// The calls of the answer.
    RunningCalls,
    /// The calls of an answer that broke; then the turn ends as failed.
    Failing,
    WrappingUp(TurnEnd),
}

#[derive(Clone, Debug, Default)]
pub struct Turn {
    /// The events it has taken.
    pub events: Vec<QueuedEvent>,
    /// How many of them the model has answered in full.
    pub answered: usize,
    /// How many of them are in the conversation.
    pub composed: usize,
    /// Whether others may join while it opens.
    pub shares_opening: bool,
    /// Whether nothing at all may join it.
    pub shut: bool,
    /// Events older than this wait for the next turn.
    pub after: u64,
    pub stopped: bool,
    /// Requests it was told to return to.
    pub owed: Vec<u64>,
    /// Events of it that nobody waits for any more.
    pub not_needed: Vec<u64>,
    /// Calls in the background whose end it has not read.
    pub background: Vec<CallNo>,
}

/// What the present answer leads to.
#[derive(Clone, Copy, Debug, Default)]
pub struct Answer {
    /// Whether the turn waited for a call of it.
    pub had_calls: bool,
    /// Whether the host has something for the model to read.
    pub ask_again: bool,
    /// Whether it broke off after some text.
    pub said: bool,
    /// What ended the wait for the service, if there was one.
    pub woken: Option<WaitEnd>,
    /// Whether an event joined after it.
    pub joined: bool,
}

#[derive(Clone, Debug)]
pub struct Course {
    pub(super) options: Options,
    /// The host was asked with this ticket what the next turn opens with, or what the running
    /// one takes although calls of it still run.
    pub(super) offered: Option<TicketNo>,
    /// A person has spoken, or their words may be heard now, since the host was asked last.
    pub(super) person_spoke: bool,
    /// Whether there may be something to open a turn with that the host was not asked about.
    pub(super) is_news: bool,
    pub(super) phase: Phase,
    pub(super) turn: Turn,
    pub(super) answer: Answer,
    pub(super) request: RequestNo,
    pub(super) ticket: TicketNo,
    pub(super) queue: Queue,
    pub(super) calls: Calls,
    pub(super) last_event: u64,
    /// Calls that went to the background and of which the model has not read so.
    pub(super) now_in_background: Vec<CallNo>,
    /// Calls without an id, and the events of their ends that no message has yet.
    pub(super) apart: Vec<CallNo>,
    pub(super) ended_apart: Vec<QueuedEvent>,
    /// Calls that were stopped with everything else: their ends open no turn.
    pub(super) hushed: Vec<CallNo>,
    /// Whether something was said since the last request.
    pub(super) new_input: bool,
    pub(super) paused: bool,
    pub(super) closed: bool,
    pub(super) holds_all: bool,
    /// The age of the last event before a hold of what is new.
    pub(super) holds_new: Option<u64>,
    /// Requests that a stop left unfinished.
    pub(super) cut: Vec<u64>,
    /// Such that the model has read of, when the program ended before it answered.
    pub(super) owed_before: Vec<u64>,
    pub(super) acts: Vec<Act>,
}

impl Course {
    pub fn new(options: Options) -> Self {
        Course {
            options,
            offered: None,
            person_spoke: false,
            is_news: true,
            phase: Phase::Idle,
            turn: Turn::default(),
            answer: Answer::default(),
            request: 0,
            ticket: 0,
            queue: Queue::default(),
            calls: Calls::default(),
            last_event: 0,
            now_in_background: Vec::new(),
            apart: Vec::new(),
            ended_apart: Vec::new(),
            hushed: Vec::new(),
            new_input: false,
            paused: false,
            closed: false,
            holds_all: false,
            holds_new: None,
            cut: Vec::new(),
            owed_before: Vec::new(),
            acts: Vec::new(),
        }
    }

    pub fn acts(&mut self) -> Vec<Act> {
        std::mem::take(&mut self.acts)
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn request(&self) -> RequestNo {
        self.request
    }

    pub fn ticket(&self) -> TicketNo {
        self.ticket
    }

    pub fn calls(&self) -> &Calls {
        &self.calls
    }

    /// Whether a turn runs, or the host chooses what one opens with.
    pub fn in_turn(&self) -> bool {
        self.phase != Phase::Idle || self.offered.is_some()
    }

    pub fn last_event(&self) -> u64 {
        self.last_event
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// The events that no turn has taken, oldest first.
    pub fn waiting(&self) -> Vec<u64> {
        self.queue.waiting().into_iter().map(|one| one.no).collect()
    }

    /// Whether nothing waits that opens a turn.
    pub fn nothing_opens(&self) -> bool {
        self.queue.is_empty()
    }

    pub fn has_taken(&self, event: u64) -> bool {
        self.turn.events.iter().any(|one| one.no == event)
    }

    pub fn wake_for(&mut self, events: &[u64]) {
        self.queue.wake_for(events);
        self.may_be_heard();
    }

    pub fn dont_wake_for(&mut self, events: &[u64]) {
        self.queue.dont_wake_for(events);
    }

    pub fn hold(&mut self, let_waiting_join: bool) {
        match let_waiting_join {
            true => self.holds_new = Some(self.queue.now()),
            false => self.holds_all = true,
        }
    }

    pub fn release(&mut self) {
        (self.holds_all, self.holds_new) = (false, None);
        self.may_be_heard();
    }

    /// What waited for the host's word may join or open a turn now.
    fn may_be_heard(&mut self) {
        (self.is_news, self.person_spoke) = (true, true);
        if self.phase == Phase::RunningCalls {
            self.after_calls();
        }
    }

    pub fn pause(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub(super) fn new_event(&mut self) -> u64 {
        self.is_news = true;
        self.last_event += 1;
        self.last_event
    }

    /// What may join the running turn now.
    pub(super) fn claim(&mut self, not_only_aside: bool) -> Vec<QueuedEvent> {
        match self.limits(not_only_aside) {
            Some(limits) => self.queue.claim_more(limits),
            None => Vec::new(),
        }
    }

    /// Whether the turn would hear words of a person now.
    pub(super) fn hears_person(&self) -> bool {
        let limits = self.limits(true);
        limits.is_some_and(|limits| self.queue.person_may_join(limits))
    }

    /// What of the queue may join the running turn; None when nothing may.
    fn limits(&self, not_only_aside: bool) -> Option<JoinLimits> {
        let shut = self.turn.shut || self.turn.stopped || self.holds_all;
        let (before, after) = (self.holds_new, self.turn.after);
        (!shut).then_some(JoinLimits { before, after, not_only_aside })
    }

    /// Whether the event is the end of a call.
    pub(super) fn is_own(one: &QueuedEvent) -> bool {
        one.sender.is_none() && one.when != When::First
    }
}
