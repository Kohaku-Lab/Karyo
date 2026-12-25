//! The requests that a stop left unfinished, until the model has heard of them.

use std::collections::HashSet;

use super::step::Request;
use super::Core;
use crate::creature::conversation::Role;
use crate::creature::protocol::Row;
use crate::creature::vocab::{Content, RowNo};

impl<C: Content> Core<C> {
    /// What these events ask for.
    fn requests(&self, events: &[u64]) -> Vec<Request<C>> {
        let mut found = Vec::new();
        for event in events {
            match (self.events.get(event), self.cut.get(event)) {
                (Some(source), _) => match &source.content {
                    Some(content) => {
                        let rows = Vec::from_iter((source.row > 0).then_some(source.row));
                        found.push(Request { rows, content: content.clone() });
                    }
                    None => found.extend_from_slice(&source.ask_again),
                },
                (None, Some(requests)) => found.extend_from_slice(requests),
                (None, None) => {}
            }
        }
        found
    }

    /// The words of these requests, each once.
    pub(super) fn cut_words(&self, events: &[u64]) -> Vec<C> {
        let mut seen: Vec<RowNo> = Vec::new();
        let mut words = Vec::new();
        for one in self.requests(events) {
            if one.rows.is_empty() || one.rows.iter().any(|row| !seen.contains(row)) {
                seen.extend(one.rows);
                words.push(one.content);
            }
        }
        words
    }

    /// The turn of this event has ended, and a later message may have to name it.
    pub(super) fn is_cut_off(&mut self, event: u64) {
        let requests = self.requests(&[event]);
        self.cut.insert(event, requests);
    }

    /// Write down which requests are unfinished, if that has changed.
    pub(super) fn write_cut(&mut self) {
        let rows = |events: &[u64]| {
            let mut rows: Vec<RowNo> = Vec::new();
            for row in self.requests(events).into_iter().flat_map(|one| one.rows) {
                if !rows.contains(&row) {
                    rows.push(row);
                }
            }
            rows
        };
        let now = (rows(self.course.cut()), rows(self.course.owed()));
        if now != self.cut_rows {
            self.keep(Row::RequestsCut { events: &now.0, told: &now.1 });
            self.cut_rows = now;
        }
    }

    /// The end of the line is to be answered once more. What was asked there is asked again, so
    /// nobody has to name it.
    pub(super) fn asks_again(&mut self, event: u64) {
        let messages = self.line.messages().iter().rev();
        let last = messages.skip_while(|one| matches!(one.role, Role::Assistant | Role::Tool));
        let is_kept = self.line.row() > 0;
        let mut ask_again: Vec<Request<C>> = last
            .take_while(|one| one.role == Role::User)
            .filter_map(|one| {
                let rows = one
                    .source_rows
                    .iter()
                    .copied()
                    .filter(|row| !self.of_calls.contains(row));
                let (rows, content) = (Vec::from_iter(rows), one.content().cloned()?);
                (!is_kept || !rows.is_empty()).then_some(Request { rows, content })
            })
            .collect();
        ask_again.reverse();
        let asked = |cut: &&u64| {
            let mut rows = self
                .requests(&[**cut])
                .into_iter()
                .flat_map(|one| one.rows)
                .peekable();
            rows.peek().is_some()
                && rows.all(|row| ask_again.iter().any(|one| one.rows.contains(&row)))
        };
        let asked: Vec<u64> = self.course.cut().iter().filter(asked).copied().collect();
        if let Some(source) = self.events.get_mut(&event) {
            source.ask_again = ask_again;
        }
        self.course.answers_again(&asked);
    }

    /// Bring in what was cut before the program began. What is `unread` is heard for itself.
    pub(super) fn were_cut(
        &mut self,
        mut cut: Vec<(RowNo, C)>,
        told: Vec<(RowNo, C)>,
        unread: HashSet<RowNo>,
    ) {
        let rows = |all: &[(RowNo, C)]| all.iter().map(|(row, _)| *row).collect();
        self.cut_rows = (rows(&cut), rows(&told));
        cut.retain(|(row, _)| !unread.contains(row));
        let events = self.course.cut_before(cut.len(), told.len());
        for (event, (row, content)) in events.into_iter().zip(cut.into_iter().chain(told)) {
            self.cut
                .insert(event, vec![Request { rows: vec![row], content }]);
        }
        self.write_cut();
    }
}
