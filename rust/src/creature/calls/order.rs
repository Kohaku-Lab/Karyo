//! Which call runs when.

use super::{Call, Stage, WaitedBy};
use crate::creature::vocab::{CallEnd, CallNo};

/// What a change of the order leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Started {
    Runs(CallNo),
    Waits { call: CallNo, behind: CallNo },
}

/// All calls that are not over, or not answered yet.
#[derive(Clone, Debug, Default)]
pub struct Calls {
    pub(super) all: Vec<Call>,
    pub(super) last: CallNo,
}

impl Calls {
    /// A call that the model wrote in `answer`. One that is refused has ended with that.
    /// `after`: earlier calls of this answer that it waits for.
    pub fn add(
        &mut self,
        answer: u64,
        ordered: bool,
        notify: bool,
        refused: bool,
        after: Vec<CallNo>,
    ) -> CallNo {
        self.last += 1;
        let stage = match (refused, ordered || !after.is_empty()) {
            (true, _) => Stage::Ended(CallEnd::Refused),
            // Whose turn it is, `start_ready` says.
            (false, true) => Stage::Waiting(self.last),
            (false, false) => Stage::Running,
        };
        let (no, passed) = (self.last, refused);
        self.all.push(Call {
            no,
            answer,
            ordered,
            after,
            notify,
            stage,
            waited_by: WaitedBy::Turn,
            passed,
        });
        no
    }

    /// Let those calls of one answer run whose turn it is. An ordered call that a line left
    /// behind still runs goes before all of them.
    pub fn start_ready(&mut self, answer: u64) -> Vec<Started> {
        let in_the_way =
            |call: &&Call| call.waited_by == WaitedBy::Nobody && call.ordered && !call.passed;
        let mut first = self.all.iter().rfind(in_the_way).map(|call| call.no);
        let mut turned = Vec::new();
        let open: Vec<CallNo> = self.select(|call| !call.passed);
        let of_it = |call: &&mut Call| call.answer == answer && call.waited_by != WaitedBy::Nobody;
        for call in self.all.iter_mut().filter(of_it) {
            if let Stage::Waiting(behind) = call.stage {
                let named = || call.after.iter().copied().find(|no| open.contains(no));
                match first.filter(|_| call.ordered).or_else(named) {
                    None => {
                        call.stage = Stage::Running;
                        turned.push(Started::Runs(call.no));
                    }
                    Some(no) if no != behind => {
                        call.stage = Stage::Waiting(no);
                        turned.push(Started::Waits { call: call.no, behind: no });
                    }
                    Some(_) => {}
                }
            }
            if call.ordered && !call.passed && first.is_none() {
                first = Some(call.no);
            }
        }
        turned
    }

    /// Have no turn wait for it. With `unblock` the calls behind it do not either.
    pub fn move_to_background(&mut self, no: CallNo, unblock: bool) {
        if let Some(call) = self.get_mut(no) {
            call.waited_by = WaitedBy::Background;
            call.passed |= unblock;
        }
    }

    /// The calls behind this one wait no longer.
    pub fn unblock_behind(&mut self, no: CallNo) {
        if let Some(call) = self.get_mut(no) {
            call.passed = true;
        }
    }

    /// Whether other calls have to wait for this one until it is over.
    pub fn blocks(&self, no: CallNo) -> bool {
        let waits =
            |call: &Call| matches!(call.stage, Stage::Waiting(_)) && call.after.contains(&no);
        self.get(no)
            .is_some_and(|call| !call.passed && (call.ordered || self.all.iter().any(waits)))
    }

    pub fn get(&self, no: CallNo) -> Option<&Call> {
        self.all.iter().find(|call| call.no == no)
    }

    /// The number of the last call there was.
    pub fn last(&self) -> CallNo {
        self.last
    }

    pub(super) fn get_mut(&mut self, no: CallNo) -> Option<&mut Call> {
        self.all.iter_mut().find(|call| call.no == no)
    }
}
