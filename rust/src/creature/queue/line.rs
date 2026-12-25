//! The line of events, and changes of its order.

use std::collections::{HashSet, VecDeque};

use crate::creature::vocab::{EventKind, When};

/// One event that waits, or that a turn has taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedEvent {
    /// The number that whoever put it goes by.
    pub no: u64,
    pub kind: EventKind,
    /// Events of one sender are taken in their order. None: it is nobody's.
    pub sender: Option<String>,
    pub when: When,
    /// It was sent before all others and opens the next turn by itself.
    pub alone: bool,
    /// Its place among all events, by age.
    pub age: u64,
}

impl QueuedEvent {
    pub fn new(no: u64, kind: EventKind, sender: Option<String>, when: When) -> Self {
        QueuedEvent { no, kind, sender, when, alone: false, age: 0 }
    }

    /// Whether it shares its turn with nobody at the beginning.
    pub fn own_turn(&self) -> bool {
        matches!(self.when, When::OwnTurn | When::First) || self.kind == EventKind::Startup
    }
}

#[derive(Clone, Debug, Default)]
pub struct Queue {
    pub(super) line: VecDeque<QueuedEvent>,
    /// What waits without opening a turn, by age.
    pub(super) aside: Vec<QueuedEvent>,
    next_age: u64,
}

impl Queue {
    pub fn put(&mut self, mut one: QueuedEvent) {
        self.next_age += 1;
        one.age = self.next_age;
        match one.when {
            When::NoWake => self.aside.push(one),
            When::First => self.line.push_front(one),
            _ => self.line.push_back(one),
        }
    }

    /// Put taken events back before all others, but behind older ones that were put back before.
    pub fn put_back(&mut self, events: Vec<QueuedEvent>) {
        for mut one in events.into_iter().rev() {
            self.next_age += 1;
            one.age = self.next_age;
            let at = self
                .line
                .iter()
                .take_while(|other| other.no < one.no)
                .count();
            self.line.insert(at, one);
        }
    }

    /// Whether nothing waits that opens a turn.
    pub fn is_empty(&self) -> bool {
        self.line.is_empty()
    }

    /// The age of the event that came last.
    pub fn now(&self) -> u64 {
        self.next_age
    }

    /// Everything that waits, oldest first, as far as the line allows.
    pub fn waiting(&self) -> Vec<&QueuedEvent> {
        let mut found = Vec::with_capacity(self.line.len() + self.aside.len());
        let mut aside = self.aside.iter().peekable();
        for one in &self.line {
            while let Some(older) = aside.next_if(|other| other.age < one.age) {
                found.push(older);
            }
            found.push(one);
        }
        found.extend(aside);
        found
    }

    /// Whether a person waits whose words may join a turn.
    pub fn has_words_of_person(&self) -> bool {
        self.line
            .iter()
            .any(|one| one.kind == EventKind::Person && !one.own_turn())
    }

    /// Let this event open the next turn alone. False when it does not wait, or when one
    /// does that came as the first.
    pub fn open_next_with(&mut self, no: u64) -> bool {
        if self.line.iter().any(|one| one.when == When::First) {
            return false;
        }
        let Some(at) = self.line.iter().position(|one| one.no == no) else {
            return false;
        };
        if let Some(mut one) = self.line.remove(at) {
            one.alone = true;
            self.line.push_front(one);
        }
        true
    }

    /// Let events that wait open a turn, at the place their age gives them.
    pub fn wake_for(&mut self, nos: &[u64]) {
        let (wake_for, stays): (Vec<_>, Vec<_>) =
            self.aside.drain(..).partition(|one| nos.contains(&one.no));
        self.aside = stays;
        if wake_for.is_empty() {
            return;
        }
        let first = if self.opens_own_turn() {
            self.line.pop_front()
        } else {
            None
        };
        let mut line: Vec<_> = self.line.drain(..).chain(wake_for).collect();
        line.sort_by_key(|one| one.age);
        for one in line.iter_mut().filter(|one| one.when == When::NoWake) {
            one.when = When::Shared;
        }
        self.line = first.into_iter().chain(line).collect();
    }

    /// Let these events open no turn; the next one takes them along.
    pub fn dont_wake_for(&mut self, nos: &[u64]) {
        for one in self.aside.iter_mut().filter(|one| nos.contains(&one.no)) {
            one.when = When::Shared;
        }
        let (aside, line): (Vec<_>, Vec<_>) = self
            .line
            .drain(..)
            .partition(|one| nos.contains(&one.no) && !one.own_turn());
        self.line = line.into();
        self.aside.extend(aside);
        self.aside.sort_by_key(|one| one.age);
    }

    /// Take out everything that `gone` names, oldest first.
    pub fn remove(&mut self, gone: impl Fn(&QueuedEvent) -> bool) -> Vec<QueuedEvent> {
        let ages = self
            .waiting()
            .into_iter()
            .filter(|one| gone(one))
            .map(|one| one.age)
            .collect();
        self.take(&ages)
    }

    /// Whether the next turn is for one event that was put before all others.
    pub fn has_first(&self) -> bool {
        self.line
            .front()
            .is_some_and(|one| one.alone || one.when == When::First)
    }

    /// Whether this event waits without opening a turn.
    pub fn is_aside(&self, no: u64) -> bool {
        self.aside.iter().any(|one| one.no == no)
    }

    /// Take out these events, in the order in which they are named.
    pub fn pick(&mut self, nos: &[u64]) -> Vec<QueuedEvent> {
        let mut found = self.remove(|one| nos.contains(&one.no));
        found.sort_by_key(|one| nos.iter().position(|no| *no == one.no));
        found
    }

    pub(super) fn opens_own_turn(&self) -> bool {
        self.line
            .front()
            .is_some_and(|one| one.alone || one.own_turn())
    }

    pub(super) fn take(&mut self, ages: &HashSet<u64>) -> Vec<QueuedEvent> {
        if ages.is_empty() {
            return Vec::new();
        }
        let waiting = self.waiting();
        let order: Vec<u64> = waiting
            .iter()
            .map(|one| one.age)
            .filter(|age| ages.contains(age))
            .collect();
        let is_it = |one: &QueuedEvent| ages.contains(&one.age);
        let (mut taken, line): (Vec<_>, Vec<_>) = self.line.drain(..).partition(is_it);
        let (more, aside): (Vec<_>, Vec<_>) = self.aside.drain(..).partition(is_it);
        self.line = line.into();
        self.aside = aside;
        taken.extend(more);
        taken.sort_by_key(|one| order.iter().position(|age| *age == one.age));
        taken
    }
}
