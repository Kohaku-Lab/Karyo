//! What a turn takes.

use std::collections::HashSet;

use super::{Queue, QueuedEvent};
use crate::creature::vocab::{EventKind, When};

/// What a running turn may take now.
#[derive(Clone, Copy, Debug, Default)]
pub struct JoinLimits {
    /// Events that came after this age stay.
    pub before: Option<u64>,
    /// Events older than this stay.
    pub after: u64,
    /// Nothing is taken when all of it was set aside.
    pub not_only_aside: bool,
}

impl Queue {
    /// What the next turn opens with: one event that keeps its turn, or all that may share
    /// one. Empty when nothing opens a turn.
    pub fn claim(&mut self) -> Vec<QueuedEvent> {
        if !self.opens_own_turn() {
            return self.claim_more(JoinLimits { not_only_aside: true, ..JoinLimits::default() });
        }
        let Some(first) = self.line.pop_front() else {
            return Vec::new();
        };
        let takes_along = !first.alone
            && matches!(first.kind, EventKind::Person | EventKind::Drive)
            && first.when != When::First;
        let mut run = vec![first];
        if takes_along {
            // What was set aside waits for a turn that is shared.
            run.extend(self.aside.extract_if(.., |one| one.when == When::NoWake));
        }
        run
    }

    /// What may join the running turn, oldest first.
    ///
    /// An event that keeps its own turn stays, with all its sender said after it, and one
    /// that came as the first stays with everything behind it.
    pub fn claim_more(&mut self, limits: JoinLimits) -> Vec<QueuedEvent> {
        let ages = self.joining(limits);
        self.take(&ages)
    }

    /// Whether words of a person are among what may join.
    pub fn person_may_join(&self, limits: JoinLimits) -> bool {
        let ages = self.joining(limits);
        let mut line = self.line.iter();
        line.any(|one| one.kind == EventKind::Person && ages.contains(&one.age))
    }

    /// The ages of what may join.
    fn joining(&self, limits: JoinLimits) -> HashSet<u64> {
        let nothing = self.line.is_empty() && (self.aside.is_empty() || limits.not_only_aside);
        if nothing || self.line.front().is_some_and(|one| one.alone) {
            return HashSet::new();
        }
        let mut ages = HashSet::new();
        let mut held: HashSet<&str> = HashSet::new();
        for one in self.waiting() {
            if one.when == When::First || limits.before.is_some_and(|mark| one.age > mark) {
                break;
            }
            let sender = one.sender.as_deref();
            if one.own_turn() || one.age < limits.after {
                held.extend(sender);
            } else if !sender.is_some_and(|sender| held.contains(sender)) {
                ages.insert(one.age);
            }
        }
        if limits.not_only_aside && !self.line.iter().any(|one| ages.contains(&one.age)) {
            return HashSet::new();
        }
        ages
    }
}
