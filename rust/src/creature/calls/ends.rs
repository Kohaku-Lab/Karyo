//! How calls end, and who hears of it.

use super::{Call, Calls, Stage, WaitedBy};
use crate::creature::vocab::{CallEnd, CallNo};

impl Calls {
    /// A call is over. Returns it as it was, or None when that is known already.
    pub fn end(&mut self, no: CallNo, how: CallEnd) -> Option<Call> {
        let was = self.get(no)?.clone();
        match was.stage {
            Stage::Abandoned => {
                self.remove(no);
                return None;
            }
            Stage::Ended(_) => return None,
            _ => {}
        }
        let heard = matches!(was.waited_by, WaitedBy::Turn | WaitedBy::Line);
        match self.get_mut(no) {
            Some(call) if heard => (call.stage, call.passed) = (Stage::Ended(how), true),
            Some(call) if how == CallEnd::IgnoredStop => {
                (call.stage, call.passed) = (Stage::Abandoned, true)
            }
            _ => self.remove(no),
        }
        Some(was)
    }

    /// Whether it ends without the host, because it never ran.
    pub fn is_waiting(&self, no: CallNo) -> bool {
        self.get(no)
            .is_some_and(|call| matches!(call.stage, Stage::Waiting(_)))
    }

    /// The calls that are over and that the conversation waits for, as the model wrote them.
    /// Each is given once.
    pub fn take_ended(&mut self) -> Vec<(CallNo, CallEnd)> {
        let mut found = Vec::new();
        self.all.retain_mut(|call| {
            let Stage::Ended(how) = call.stage else {
                return true;
            };
            found.push((call.no, how));
            call.stage = Stage::Abandoned;
            how == CallEnd::IgnoredStop
        });
        found
    }

    pub fn blocks_turn(&self) -> bool {
        self.all
            .iter()
            .any(|call| call.waited_by == WaitedBy::Turn && !call.is_over())
    }

    /// Whether the conversation cannot go on yet.
    pub fn blocks_line(&self) -> bool {
        self.all
            .iter()
            .any(|call| call.waited_by == WaitedBy::Line && call.stage != Stage::Abandoned)
    }

    /// Have no turn wait for the calls of this one; they are answered as they end.
    pub fn release_from_turn(&mut self) {
        for call in self
            .all
            .iter_mut()
            .filter(|call| call.waited_by == WaitedBy::Turn)
        {
            call.waited_by = WaitedBy::Line;
        }
    }

    /// Nobody hears of this call any more. Returns whether it is still to be cancelled.
    pub fn abandon(&mut self, no: CallNo) -> bool {
        let Some(call) = self.get_mut(no) else {
            return false;
        };
        let (over, was_stopped) = (call.is_over(), call.waited_by == WaitedBy::Line);
        call.waited_by = WaitedBy::Nobody;
        if over {
            self.remove(no);
        }
        !over && !was_stopped
    }

    /// The calls that `wanted` names, in the order of the calls.
    pub fn select(&self, wanted: impl Fn(&Call) -> bool) -> Vec<CallNo> {
        self.all
            .iter()
            .filter(|call| wanted(call))
            .map(|call| call.no)
            .collect()
    }

    fn remove(&mut self, no: CallNo) {
        self.all.retain(|call| call.no != no);
    }
}
