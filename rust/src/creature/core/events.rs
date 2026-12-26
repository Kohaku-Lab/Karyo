//! Events: where they come from and where they are written.

use std::sync::Arc;

use super::step::{Answer, Source};
use super::Core;
use crate::creature::conversation::{Message, Role};
use crate::creature::protocol::{Notice, Row, TurnEvent, WaitingEvent, Want};
use crate::creature::queue::QueuedEvent;
use crate::creature::vocab::{
    Boundary, Content, EventKind, RowNo, StopFor, Tag, TicketNo, TurnEnd, When,
};

/// An event as the model reads it when the host makes no words of its own.
fn words<C: Content>(one: &TurnEvent<C>) -> C {
    match one.how {
        Some(_) => one.content.headed(&format!("[{} has ended]", one.sender)),
        None if one.sender == "user" => one.content.clone(),
        None => one.content.headed(&format!("[{}]", one.sender)),
    }
}

impl<C: Content> Core<C> {
    /// The numbers of the events that these tags name.
    pub(super) fn known(&self, tags: &[Tag]) -> Vec<u64> {
        tags.iter()
            .filter_map(|tag| self.tags.get(tag))
            .copied()
            .collect()
    }

    pub(super) fn came(
        &mut self,
        tag: Tag,
        content: C,
        kind: EventKind,
        sender: String,
        when: When,
    ) {
        let row = self.keep(Row::Event { content: &content, sender: &sender, kind, when });
        let event = self.course.came(kind, sender.clone(), when);
        self.source(event, sender, Some(content), row, None);
        self.has_tag(event, tag);
        if self.makes_way_for == Some(tag) {
            self.stop(StopFor::Event(tag));
        }
    }

    pub(super) fn has_tag(&mut self, event: u64, tag: Tag) {
        if let Some(source) = self.events.get_mut(&event) {
            source.tag = Some(tag);
        }
        self.tags.insert(tag, event);
    }

    pub(super) fn ask_again(&mut self) {
        self.close_forgotten_calls();
        let event = self.course.ask_again();
        self.source(event, String::new(), None, 0, None);
    }

    pub(super) fn source(
        &mut self,
        event: u64,
        sender: String,
        content: Option<C>,
        row: RowNo,
        message: Option<Arc<Message<C>>>,
    ) {
        let (tag, call, how, call_id, written) = (None, None, None, None, false);
        self.events.insert(
            event,
            Source {
                tag,
                call,
                how,
                call_id,
                sender,
                content,
                row,
                written,
                message,
                ask_again: Vec::new(),
            },
        );
    }

    /// Ask the host which of these the turn takes.
    pub(super) fn offer(&mut self, ticket: TicketNo, at: Boundary, waiting: Vec<QueuedEvent>) {
        let offered = |one: QueuedEvent| {
            let source = self.events.get(&one.no)?;
            let (tag, call, how) = (source.tag, source.call, source.how);
            let (sender, content) = (source.sender.clone(), source.content.clone()?);
            let what = TurnEvent { tag, call, how, sender, content };
            Some(WaitingEvent { event: one.no, kind: one.kind, when: one.when, what })
        };
        let events = waiting.into_iter().filter_map(offered).collect();
        self.wants.push(Want::ChooseEvents { ticket, at, events });
    }

    /// The turn takes these events, and these calls go on in the background.
    pub(super) fn compose(
        &mut self,
        ticket: TicketNo,
        events: Vec<u64>,
        now_in_background: Vec<u64>,
        cut: Vec<u64>,
        busy: bool,
    ) {
        let mut heard = Vec::new();
        for event in events {
            let Some(source) = self.events.get(&event) else {
                continue;
            };
            if let Some(call) = source.call {
                self.course.has_heard(call);
            }
            if source.content.is_none() && source.how.is_none() {
                self.asks_again(event);
                continue;
            }
            let (Some(content), false) = (&source.content, source.written) else {
                continue;
            };
            let (tag, call, how) = (source.tag, source.call, source.how);
            let (sender, content) = (source.sender.clone(), content.clone());
            heard.push(TurnEvent { tag, call, how, sender, content });
            self.composing.events.push(event);
        }
        self.composing.now_in_background = now_in_background;
        self.composing.names_cut = !cut.is_empty();
        if heard.is_empty() {
            self.course.not_told(&cut);
        }
        if heard.is_empty() && self.composing.now_in_background.is_empty() {
            self.course.composed(ticket, true);
        } else if self.options.compose {
            let (cut, now_in_background) =
                (self.cut_words(&cut), self.composing.now_in_background.clone());
            self.wants.push(Want::ComposeMessages {
                ticket,
                events: heard,
                now_in_background,
                cut_requests: cut,
                busy,
            });
        } else {
            let messages = heard.iter().map(words).collect();
            let answers =
                vec![self.texts.background_text.clone(); self.composing.now_in_background.len()];
            self.composed(ticket, messages, answers, false);
        }
    }

    /// The host has written these events into the messages as well.
    pub(super) fn takes_also(&mut self, ticket: TicketNo, tags: &[Tag]) {
        if ticket != self.course.ticket() || self.composing_is_over() {
            return;
        }
        for event in self.course.takes_also(&self.known(tags)) {
            let Some(source) = self.events.get(&event) else {
                continue;
            };
            if let Some(call) = source.call {
                self.course.has_heard(call);
            }
            if source.content.is_some() && !source.written {
                self.composing.events.push(event);
            }
        }
    }

    pub(super) fn composed(
        &mut self,
        ticket: TicketNo,
        messages: Vec<C>,
        answers: Vec<C>,
        ask_anyway: bool,
    ) {
        if ticket != self.course.ticket() || self.composing_is_over() {
            return;
        }
        let composing = std::mem::take(&mut self.composing);
        for (call, content) in composing.now_in_background.into_iter().zip(answers) {
            if let Some(one) = self.running.get_mut(&call) {
                one.unanswered = false;
                if !one.id.is_empty() {
                    let (id, name) = (one.id.clone(), one.name.clone());
                    self.answers
                        .push(Answer { call, id, name, content, row: 0, how: None });
                }
            }
        }
        self.add_answers();
        let row = |event: &u64| self.events.get(event).map(|source| source.row);
        let rows = composing.events.iter().filter_map(row);
        let mut takes: Vec<RowNo> = rows.filter(|row| *row > 0).collect();
        let is_dropped = messages.is_empty() && !composing.events.is_empty();
        if is_dropped && !takes.is_empty() {
            self.keep(Row::EventsDropped(&takes));
        }
        // As many messages as events: each holds one. Else the first holds them all.
        let each = messages.len() == takes.len();
        // Without a session there are no rows to tell which event a message holds.
        let by_place = takes.is_empty() && messages.len() == composing.events.len();
        for (at, content) in messages.into_iter().enumerate() {
            let count = if each { 1 } else { takes.len() };
            let source_rows: Vec<RowNo> = takes.drain(..count).collect();
            let of_row = |row| {
                let mut sources = composing
                    .events
                    .iter()
                    .filter_map(|one| self.events.get(one));
                sources.find(|source| source.row == row)
            };
            let source = match source_rows[..] {
                [row] => of_row(row),
                [] if by_place => self.events.get(&composing.events[at]),
                _ => None,
            };
            let mut one = Message::new(Role::User, content);
            if let Some(Source { sender, how, call_id, .. }) = source {
                let is_users = how.is_none() && sender == "user";
                one.sender = (!is_users).then(|| sender.clone());
                (one.how, one.call_id) = (*how, call_id.clone());
            }
            self.say(Message { source_rows, ..one });
        }
        let message = self.line.messages().last().cloned();
        for event in composing.events {
            if let Some(source) = self.events.get_mut(&event) {
                (source.written, source.message) = (true, message.clone());
            }
        }
        if composing.names_cut {
            self.write_cut();
        }
        self.course
            .composed(ticket, !is_dropped || ask_anyway || self.line.owes_answer());
    }

    /// Whether nobody makes words any more, for the turn has ended meanwhile.
    pub(super) fn composing_is_over(&self) -> bool {
        !matches!(self.course.phase(), super::course::Phase::Composing { .. })
    }

    pub(super) fn settle(&mut self, event: u64, how: TurnEnd) {
        if self.course.is_cut(event) && self.events.contains_key(&event) {
            self.is_cut_off(event);
        }
        let Some(source) = self.events.remove(&event) else {
            return;
        };
        if let Some(tag) = source.tag {
            self.tags.remove(&tag);
            self.wants
                .push(Want::Tell(Notice::EventSettled { tag, how }));
        }
        // What waits when the program ends is there at the next start.
        if !source.written && source.row > 0 && !self.course.is_closed() {
            self.keep(Row::EventsDropped(&[source.row]));
        }
    }
}
