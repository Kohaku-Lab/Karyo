//! What cuts a turn or a call short.

use super::state::{Course, Phase, Then};
use super::Act;
use crate::creature::calls::WaitedBy;
use crate::creature::queue::QueuedEvent;
use crate::creature::vocab::{CallEnd, CallNo, EventKind, TurnEnd, When, Work};

/// Which stop it is, by the numbers of events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stops {
    Nothing,
    Waiting,
    Event(u64),
}

impl Course {
    pub fn stop(&mut self, stops_for: Stops) {
        match stops_for {
            Stops::Event(event) => {
                if self.has_taken(event) || !self.queue.open_next_with(event) {
                    return;
                }
                self.note_cut();
            }
            Stops::Waiting => self.note_cut(),
            Stops::Nothing => {
                self.turn.owed.clear();
                self.forget_cut();
            }
        }
        for one in self.queue.remove(|one| one.kind == EventKind::Drive) {
            self.acts
                .push(Act::Settle { event: one.no, how: TurnEnd::Stopped });
        }
        self.interrupt();
    }

    /// Remember the requests that the turn has not answered.
    fn note_cut(&mut self) {
        let from = self.turn.answered.min(self.turn.events.len());
        let left: Vec<&QueuedEvent> = self.turn.events[from..]
            .iter()
            .filter(|one| one.kind != EventKind::Drive)
            .collect();
        if left.is_empty() {
            return;
        }
        let gone = &self.turn.not_needed;
        let of_others = |one: &&&QueuedEvent| {
            one.kind != EventKind::Startup && !Self::is_own(one) && !gone.contains(&one.no)
        };
        let mut cut = std::mem::take(&mut self.cut);
        if self.turn.answered == 0 {
            cut.append(&mut self.turn.owed);
        }
        cut.extend(left.iter().filter(of_others).map(|one| one.no));
        for event in cut {
            if !self.cut.contains(&event) {
                self.cut.push(event);
            }
        }
        self.acts.push(Act::Cut);
    }

    /// No message was written that could name these requests.
    pub fn not_told(&mut self, events: &[u64]) {
        self.turn.owed.retain(|one| !events.contains(one));
        self.cut.splice(..0, events.iter().copied());
    }

    fn forget_cut(&mut self) {
        self.cut.clear();
        self.acts.push(Act::Cut);
    }

    /// The requests that the next message of a person has to name.
    pub fn cut(&self) -> &[u64] {
        &self.cut
    }

    /// Those that the running turn was told of, until the model has answered.
    pub fn owed(&self) -> &[u64] {
        match self.turn.answered {
            0 if self.owed_before.is_empty() => &self.turn.owed,
            0 => &self.owed_before,
            _ => &[],
        }
    }

    /// Whether a later message may still have to name this request.
    pub fn is_cut(&self, event: u64) -> bool {
        [&self.cut, &self.turn.owed, &self.owed_before]
            .iter()
            .any(|all| all.contains(&event))
    }

    /// The end of the line is answered once more, and with it these requests.
    pub fn answers_again(&mut self, events: &[u64]) {
        if !events.is_empty() {
            self.cut.retain(|one| !events.contains(one));
            self.acts.push(Act::Cut);
        }
    }

    /// So many requests were cut before the program began, and so many of them the model had
    /// read of. Returns their numbers.
    pub fn cut_before(&mut self, cut: usize, owed: usize) -> Vec<u64> {
        self.cut = (0..cut).map(|_| self.new_event()).collect();
        self.owed_before = (0..owed).map(|_| self.new_event()).collect();
        [&self.cut[..], &self.owed_before].concat()
    }

    /// Drop an event that no turn has taken.
    pub fn drop_event(&mut self, event: u64) {
        if let Some(one) = self.queue.remove(|one| one.no == event).pop() {
            self.acts
                .push(Act::Settle { event: one.no, how: TurnEnd::Dropped });
        }
    }

    /// Drop it, or stop the turn that works on it.
    pub fn drop_event_or_stop(&mut self, event: u64) {
        self.drop_event(event);
        if self.has_taken(event) {
            self.turn.not_needed.push(event);
            self.stop_for(Some(event));
        }
    }

    /// Stop the turn, for nobody waits for its result.
    pub fn not_needed(&mut self) {
        if self.turn.events.iter().any(Self::is_own) {
            self.stop_for(None);
        }
    }

    /// Stop the turn because nobody waits for `gone`, or for the work that followed from an
    /// event. What others said to it and it has not answered opens the next one.
    fn stop_for(&mut self, gone: Option<u64>) {
        if matches!(self.phase, Phase::Idle | Phase::WrappingUp(_)) {
            return;
        }
        let answered = self.turn.answered;
        let (mut back, mut stays) = (Vec::new(), Vec::new());
        // What is not written yet would be written twice.
        let writes = matches!(self.phase, Phase::Composing { .. });
        let composed = self.turn.composed;
        let mut still_written = 0;
        for (at, one) in self.turn.events.drain(..).enumerate() {
            let waits = at >= answered && one.sender.is_some() && Some(one.no) != gone;
            if waits && !(writes && at >= composed) {
                back.push(one);
            } else {
                still_written += (at < composed) as usize;
                stays.push(one);
            }
        }
        (self.turn.events, self.turn.composed) = (stays, still_written);
        if !self.closed {
            self.queue.put_back(back);
        }
        self.interrupt();
    }

    /// End the turn as soon as nothing of it is under way in the host.
    pub(super) fn interrupt(&mut self) {
        if matches!(self.phase, Phase::Idle | Phase::WrappingUp(_)) {
            return;
        }
        self.turn.stopped = true;
        self.offered = None;
        if matches!(self.phase, Phase::Composing { .. }) {
            return;
        }
        self.stop_asking();
        for call in self
            .calls
            .select(|call| call.waited_by == WaitedBy::Turn && !call.is_over())
        {
            self.cancel(call);
        }
        self.start_ready(self.request);
        self.take_ended();
        self.calls.release_from_turn();
        self.go(Then::End(TurnEnd::Stopped));
    }

    fn stop_asking(&mut self) {
        match self.phase {
            Phase::Asked => self.acts.push(Act::Cancel(Work::Ask(self.request))),
            Phase::Answering => {
                self.acts
                    .extend([Act::Cancel(Work::Ask(self.request)), Act::CloseAnswer]);
            }
            Phase::WaitingForModel => self.acts.push(Act::Cancel(Work::Wait(self.request))),
            _ => {}
        }
    }

    /// Have a call end. One that never started has ended with that.
    fn cancel(&mut self, call: CallNo) {
        if self.calls.is_waiting(call) {
            self.acts.push(Act::NeverRan(call));
            self.calls.end(call, CallEnd::Stopped);
        } else {
            self.acts.push(Act::Cancel(Work::Call(call)));
        }
    }

    pub fn stop_call(&mut self, call: CallNo) {
        if self.calls.is_waiting(call) {
            self.acts.push(Act::NeverRan(call));
            self.ended(call, CallEnd::Stopped);
        } else if self.calls.get(call).is_some_and(|call| !call.is_over()) {
            self.acts.push(Act::Cancel(Work::Call(call)));
        }
    }

    /// Stop the calls that no turn waits for, too.
    pub fn stop_background(&mut self) {
        let behind = |call: &crate::creature::calls::Call| {
            call.waited_by == WaitedBy::Background && !call.is_over()
        };
        let calls = self.calls.select(behind);
        self.hushed.extend(&calls);
        // The last first, so that none starts because the one before it is gone.
        for call in calls.into_iter().rev() {
            self.stop_call(call);
        }
    }

    /// Whether the end of this call opens no turn.
    pub fn is_hushed(&self, call: CallNo) -> bool {
        self.hushed.contains(&call)
    }

    /// The conversation goes on elsewhere: the turn ends, and so do the calls it leaves
    /// behind. `gone` are those that ran in the background, `unheard` the events of their ends.
    pub fn leave(&mut self, gone: &[CallNo], unheard: &[u64]) {
        self.stop_asking();
        self.now_in_background.clear();
        self.owed_before.clear();
        self.forget_cut();
        let left = |call: &crate::creature::calls::Call| {
            call.waited_by != WaitedBy::Background || gone.contains(&call.no)
        };
        // The last first, so that none starts because the one before it is gone.
        for call in self.calls.select(left).into_iter().rev() {
            if self.calls.is_waiting(call) {
                self.acts.push(Act::NeverRan(call));
                self.calls.end(call, CallEnd::Stopped);
            }
            if self.calls.abandon(call) {
                self.acts.push(Act::Cancel(Work::Call(call)));
            }
        }
        self.apart.retain(|call| self.calls.get(*call).is_some());
        let ended = std::mem::take(&mut self.ended_apart).into_iter();
        self.queue
            .put_back(ended.filter(|one| !unheard.contains(&one.no)).collect());
        self.queue.remove(|one| unheard.contains(&one.no));
        self.turn.background.retain(|call| !gone.contains(call));
        if matches!(self.phase, Phase::Idle | Phase::WrappingUp(_)) {
            return;
        }
        let unwritten = self
            .turn
            .events
            .split_off(self.turn.composed.min(self.turn.events.len()));
        if !self.closed {
            // A wish to answer the old line once more has nothing left to answer.
            let is_wish = |one: &QueuedEvent| one.sender.is_none() && one.when == When::First;
            let waits = |one: &QueuedEvent| !is_wish(one) && !unheard.contains(&one.no);
            self.queue
                .put_back(unwritten.into_iter().filter(waits).collect());
        }
        self.turn.stopped = true;
        self.end(TurnEnd::Stopped);
    }

    pub fn close(&mut self, stop: bool) {
        self.closed = true;
        self.offered = None;
        if stop {
            for call in self
                .calls
                .select(|call| call.waited_by == WaitedBy::Background)
                .into_iter()
                .rev()
            {
                self.stop_call(call);
            }
            self.interrupt();
        }
        if self.phase == Phase::Idle {
            self.drop_waiting();
        }
    }
}
