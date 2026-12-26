//! The calls of the model: who runs when, and who waits for whom.

use super::state::{Course, Phase};
use super::Act;
use crate::creature::calls::{Started, WaitedBy};
use crate::creature::vocab::{CallEnd, CallNo, When};

impl Course {
    /// The model wrote a call. Returns its number.
    pub fn called(
        &mut self,
        ordered: bool,
        background: bool,
        notify: bool,
        refused: bool,
        after: Vec<CallNo>,
    ) -> CallNo {
        let call = self
            .calls
            .add(self.request, ordered, notify, refused, after);
        if !refused && background {
            self.goes_to_background(call, true);
            self.now_in_background.push(call);
        } else {
            self.answer.had_calls = true;
        }
        match (refused, self.calls.is_waiting(call)) {
            (true, _) => {}
            (false, true) => self.start_ready(self.request),
            (false, false) => self.acts.push(Act::Start(call)),
        }
        call
    }

    /// Calls of an answer from before the program began, whose results are still awaited.
    pub fn reopen(&mut self, count: usize) -> Vec<CallNo> {
        self.phase = Phase::RunningCalls;
        self.answer.had_calls = true;
        (0..count)
            .map(|_| self.calls.add(self.request, false, true, false, Vec::new()))
            .collect()
    }

    /// A call in the background from before the program began, whose end is still awaited.
    pub fn reopen_in_background(&mut self) -> CallNo {
        let call = self.calls.add(self.request, false, true, false, Vec::new());
        self.calls.move_to_background(call, true);
        call
    }

    pub(super) fn start_ready(&mut self, answer: u64) {
        for turned in self.calls.start_ready(answer) {
            self.acts.push(match turned {
                Started::Runs(call) => Act::Start(call),
                Started::Waits { call, behind } => Act::CallWaits { call, behind },
            });
        }
    }

    /// Go on if this was the last call that the turn waited for.
    fn look_on(&mut self) {
        match self.phase {
            Phase::RunningCalls => self.after_calls(),
            Phase::Failing => self.after_failing(),
            _ => {}
        }
    }

    fn goes_to_background(&mut self, call: CallNo, unblock: bool) {
        self.apart.retain(|one| *one != call);
        self.calls.move_to_background(call, unblock);
        if self.calls.get(call).is_some_and(|call| call.notify) {
            self.turn.background.push(call);
        }
    }

    pub fn move_to_background(&mut self, call: CallNo) {
        let bound = |call: &crate::creature::calls::Call| {
            call.waited_by == WaitedBy::Turn && !call.is_over()
        };
        let Some(answer) = self
            .calls
            .get(call)
            .filter(|call| bound(call))
            .map(|one| one.answer)
        else {
            return;
        };
        if !matches!(self.phase, Phase::Answering | Phase::WaitingForModel | Phase::RunningCalls) {
            return;
        }
        self.goes_to_background(call, true);
        self.now_in_background.push(call);
        self.acts
            .push(Act::CallInBackground { call, still_blocks: false });
        self.start_ready(answer);
        self.look_on();
    }

    /// Move to the background all that the turn waits for. The calls behind another still wait
    /// for it: `git add` ends before the `git commit` after it.
    pub(super) fn move_all(&mut self) {
        for call in self
            .calls
            .select(|call| call.waited_by == WaitedBy::Turn && !call.is_over())
        {
            self.goes_to_background(call, false);
            self.now_in_background.push(call);
            let still_blocks = self.calls.blocks(call);
            self.acts.push(Act::CallInBackground { call, still_blocks });
        }
    }

    pub fn unblock_behind(&mut self, call: CallNo) {
        self.calls.unblock_behind(call);
        // Those behind it are of its own answer, or of the present one if its line was left.
        let answer = self.calls.get(call).map(|call| call.answer);
        for answer in answer
            .into_iter()
            .chain((answer != Some(self.request)).then_some(self.request))
        {
            self.start_ready(answer);
        }
    }

    pub fn ended(&mut self, call: CallNo, how: CallEnd) {
        let is_hushed = self.is_hushed(call);
        self.hushed.retain(|one| *one != call);
        let Some(was) = self.calls.end(call, how) else {
            return;
        };
        match was.waited_by {
            WaitedBy::Background if !was.notify || self.closed => {}
            WaitedBy::Background => {
                let event = self.own(if is_hushed {
                    When::NoWake
                } else {
                    When::Shared
                });
                self.acts.push(Act::Reports { event, call, how });
            }
            WaitedBy::Line if self.phase == Phase::Idle => self.take_ended(),
            _ => {}
        }
        self.start_ready(if was.waited_by == WaitedBy::Nobody {
            self.request
        } else {
            was.answer
        });
        if was.waited_by == WaitedBy::Turn {
            self.look_on();
        }
    }
}
