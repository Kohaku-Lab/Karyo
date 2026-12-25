//! One request after the other, until the model has nothing left to do.

use super::state::{Answer, Course, Phase, Then};
use super::Act;
use crate::creature::calls::{Call, WaitedBy};
use crate::creature::queue::QueuedEvent;
use crate::creature::vocab::{
    Boundary, CallNo, EventKind, RequestNo, TicketNo, TurnEnd, WaitEnd, When,
};

impl Course {
    /// The first piece of the answer is there.
    pub fn begun(&mut self) {
        if self.phase == Phase::Asked {
            self.answer = Answer::default();
            self.phase = Phase::Answering;
        }
    }

    pub fn not_asked(&mut self, request: RequestNo, how: TurnEnd) {
        if self.phase == Phase::Asked && request == self.request {
            if how == TurnEnd::Ok {
                self.has_answered();
            }
            self.go(Then::End(how));
        }
    }

    /// The answer is whole and in the conversation.
    pub fn answered(&mut self, ask_again: bool) {
        self.answer.ask_again = ask_again;
        self.collect();
    }

    /// The request failed. `said`: a part of the answer is there. `waits`: the host waits for
    /// the service.
    pub fn failed(&mut self, said: bool, waits: bool) {
        self.answer.said = said;
        if waits {
            self.phase = Phase::WaitingForModel;
            return self.acts.push(Act::WaitForModel(self.request));
        }
        self.settle_calls();
    }

    pub fn wait_over(&mut self, request: RequestNo, by: WaitEnd) {
        if self.phase != Phase::WaitingForModel || request != self.request {
            return;
        }
        if by == WaitEnd::GaveUp {
            return self.settle_calls();
        }
        self.answer.woken = Some(by);
        self.collect();
    }

    /// Wait for the calls of the answer.
    fn collect(&mut self) {
        self.phase = Phase::RunningCalls;
        self.after_calls();
    }

    /// End the turn as failed once the calls of its answer have ended.
    fn settle_calls(&mut self) {
        self.phase = Phase::Failing;
        self.after_failing();
    }

    pub(super) fn after_failing(&mut self) {
        if !self.calls.blocks_turn() {
            self.take_ended();
            self.go(Then::End(TurnEnd::Failed));
        }
    }

    /// Go on once the turn waits for no call any more.
    pub(super) fn after_calls(&mut self) {
        let (moves, chooses) = (self.options.background_on_message, self.options.choose);
        if moves && !chooses && self.hears_person() {
            self.move_all();
        }
        if self.calls.blocks_turn() {
            let asks = moves && chooses && self.person_spoke && self.offered.is_none();
            if asks && self.hears_person() {
                self.offer(Boundary::Running);
                self.offered = Some(self.ticket);
            }
            return;
        }
        self.offered = None;
        self.take_ended();
        let answer = &self.answer;
        let asks_again = answer.had_calls || answer.ask_again || answer.woken.is_some();
        if !asks_again {
            self.has_answered();
        }
        let joins = match self.options.choose {
            true => self.offer_more(asks_again),
            false => self.claim_more(!asks_again, false),
        };
        if !joins {
            self.go(if asks_again {
                Then::Ask
            } else {
                Then::End(TurnEnd::Ok)
            });
        }
    }

    /// Nobody waits for an answer to what the turn has taken in any more.
    fn has_answered(&mut self) {
        if self.turn.answered == 0 && !self.turn.owed.is_empty() {
            self.acts.push(Act::Cut);
        }
        self.turn.answered = self.turn.events.len();
    }

    /// Give the conversation the answers that are there, in the order of the calls.
    pub(super) fn take_ended(&mut self) {
        // Nothing stands between a stopped call and its answer.
        let is_open =
            |one: &Call| matches!(one.waited_by, WaitedBy::Turn | WaitedBy::Line) && !one.is_over();
        let mut open = self.calls.select(is_open);
        open.retain(|call| !self.apart.contains(call));
        let is_late = self.phase == Phase::Idle || !open.is_empty();
        for (call, how) in self.calls.take_ended() {
            let at = self.apart.iter().position(|one| *one == call);
            if at.map(|at| self.apart.remove(at)).is_none() || is_late {
                self.acts.push(Act::Answer { call, how });
                continue;
            }
            let event = self.new_event();
            let one = QueuedEvent::new(event, EventKind::Other, None, When::Shared);
            self.ended_apart.push(one);
            self.acts.push(Act::Reports { event, call, how });
        }
    }

    /// The model reads of the end of this call with the next messages.
    pub fn tells_apart(&mut self, call: CallNo) {
        if self
            .calls
            .get(call)
            .is_some_and(|one| one.waited_by == WaitedBy::Turn)
        {
            self.apart.push(call);
        }
    }

    pub(super) fn end(&mut self, how: TurnEnd) {
        self.phase = Phase::WrappingUp(how);
        self.offered = None;
        self.ticket += 1;
        let background = self.turn.background.clone();
        self.acts
            .push(Act::WrapUp { ticket: self.ticket, how, background });
    }

    pub fn wrapped_up(&mut self, ticket: TicketNo) {
        let Phase::WrappingUp(how) = self.phase else {
            return;
        };
        if ticket != self.ticket {
            return;
        }
        self.phase = Phase::Idle;
        self.is_news = true;
        self.acts.push(Act::TurnOver(how));
        let turn = std::mem::take(&mut self.turn);
        for one in &turn.events {
            self.acts.push(Act::Settle { event: one.no, how });
        }
        self.take_ended();
        if self.closed {
            self.drop_waiting();
        }
    }

    pub(super) fn drop_waiting(&mut self) {
        for one in self.queue.remove(|_| true) {
            self.acts
                .push(Act::Settle { event: one.no, how: TurnEnd::Dropped });
        }
    }
}
