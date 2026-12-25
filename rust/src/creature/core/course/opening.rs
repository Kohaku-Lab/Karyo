//! Events that come, and the turn that takes them.

use super::state::{Answer, Course, Phase, Then, Turn};
use super::Act;
use crate::creature::queue::QueuedEvent;
use crate::creature::vocab::{EventKind, RequestNo, TicketNo, TurnEnd, WaitEnd, When, Work};

impl Course {
    /// Returns the number of the event.
    pub fn came(&mut self, kind: EventKind, sender: String, when: When) -> u64 {
        let event = self.new_event();
        if self.closed {
            self.acts.push(Act::Settle { event, how: TurnEnd::Dropped });
            return event;
        }
        self.queue
            .put(QueuedEvent::new(event, kind, Some(sender), when));
        if kind == EventKind::Person {
            match self.phase {
                Phase::WaitingForModel => {
                    self.acts.push(Act::Cancel(Work::Wait(self.request)));
                    self.wait_over(self.request, WaitEnd::Person);
                }
                Phase::RunningCalls => self.after_calls(),
                _ => {}
            }
        }
        event
    }

    /// The end of the line is to be answered, before everything that waits.
    pub fn ask_again(&mut self) -> u64 {
        let event = self.new_event();
        self.queue
            .put(QueuedEvent::new(event, EventKind::Other, None, When::First));
        event
    }

    /// The end of a call that ran in the background, or that a restart lost.
    pub fn own(&mut self, when: When) -> u64 {
        let event = self.new_event();
        self.queue
            .put(QueuedEvent::new(event, EventKind::Other, None, when));
        event
    }

    /// Open the next turn if one can.
    pub fn open_next(&mut self) {
        let shut = self.paused || self.closed || self.holds_all || self.holds_new.is_some();
        // A model cannot read on behind a call without an answer.
        let opens = self.phase == Phase::Idle && !shut && !self.calls.blocks_line();
        if !opens || self.queue.is_empty() {
            return;
        }
        let events = self.queue.claim();
        let Some(first) = events.first() else {
            return;
        };
        let mut turn = Turn {
            shares_opening: !first.alone && !first.own_turn(),
            shut: first.kind == EventKind::Startup,
            ..Turn::default()
        };
        if first.when == When::First {
            turn.after = first.age;
        }
        self.turn = turn;
        self.answer = Answer::default();
        let cut = self.tell_cut(&events);
        self.turn.owed.append(&mut self.owed_before);
        self.new_input = false;
        self.take(events, Vec::new(), cut, false, true, Then::Ask);
    }

    /// The unfinished requests, when a person among `events` is there to have them named.
    fn tell_cut(&mut self, events: &[QueuedEvent]) -> Vec<u64> {
        let ask_again = events.first().is_some_and(|one| one.when == When::First);
        if ask_again || !events.iter().any(|one| one.kind == EventKind::Person) {
            return Vec::new();
        }
        let cut = std::mem::take(&mut self.cut);
        self.turn.owed.extend(&cut);
        cut
    }

    fn take(
        &mut self,
        events: Vec<QueuedEvent>,
        now_in_background: Vec<u64>,
        cut: Vec<u64>,
        busy: bool,
        opening: bool,
        then: Then,
    ) {
        self.new_input |= events.iter().any(|one| !Self::is_own(one));
        self.ticket += 1;
        self.phase = Phase::Composing { opening, then };
        let named = events.iter().map(|one| one.no).collect();
        self.turn.events.extend(events);
        self.acts.push(Act::Compose {
            ticket: self.ticket,
            events: named,
            now_in_background,
            cut_requests: cut,
            busy,
        });
    }

    /// Take what waits into the running turn; false when there is nothing.
    pub(super) fn claim_more(&mut self, not_only_aside: bool, opening: bool) -> bool {
        let events = self.claim(not_only_aside);
        if events.is_empty() {
            return false;
        }
        let busy = !opening && self.turn.answered < self.turn.events.len();
        let cut = match opening && !self.cut.is_empty() && self.turn.after == 0 {
            true => self.tell_cut(&events),
            false => Vec::new(),
        };
        self.answer.joined = true;
        let now_in_background = std::mem::take(&mut self.now_in_background);
        self.take(events, now_in_background, cut, busy, opening, Then::Ask);
        true
    }

    /// Go on, but have the calls that go to the background answered before.
    pub(super) fn go(&mut self, then: Then) {
        if !self.now_in_background.is_empty() {
            let now_in_background = std::mem::take(&mut self.now_in_background);
            return self.take(Vec::new(), now_in_background, Vec::new(), false, false, then);
        }
        match then {
            Then::Ask => self.ask_model(),
            Then::End(how) => self.end(how),
        }
    }

    /// The end of a call was read by the model.
    pub fn has_heard(&mut self, call: u64) {
        self.turn
            .background
            .retain(|background| *background != call);
    }

    /// The words are in the conversation.
    pub fn composed(&mut self, ticket: TicketNo) {
        let Phase::Composing { opening, then } = self.phase else {
            return;
        };
        if ticket != self.ticket {
            return;
        }
        self.turn.composed = self.turn.events.len();
        let ends_well = then == Then::End(TurnEnd::Ok);
        let shares = !opening || self.turn.shares_opening;
        if shares && (then == Then::Ask || ends_well) && self.claim_more(ends_well, opening) {
            return;
        }
        if opening {
            self.answer = Answer::default();
            self.acts.push(Act::TurnBegan);
        }
        self.go(if self.turn.stopped {
            Then::End(TurnEnd::Stopped)
        } else {
            then
        });
    }

    pub(super) fn ask_model(&mut self) {
        self.phase = Phase::Asked;
        self.request += 1;
        let (new_input, half_answer) = (std::mem::take(&mut self.new_input), self.goes_on());
        self.acts
            .push(Act::AskModel { request: self.request, new_input, half_answer });
    }

    /// Whether the next answer continues the half one before it. A person who said something
    /// meanwhile gets an answer of their own.
    fn goes_on(&self) -> bool {
        let answer = &self.answer;
        match answer.woken {
            None => false,
            Some(WaitEnd::Person) => answer.said && !answer.had_calls && !answer.joined,
            Some(_) => answer.said,
        }
    }

    pub fn is_current(&self, request: RequestNo) -> bool {
        request == self.request && matches!(self.phase, Phase::Asked | Phase::Answering)
    }
}
