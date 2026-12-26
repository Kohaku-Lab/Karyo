//! Going on with another line, and with what a session had.

use std::collections::HashSet;
use std::sync::Arc;

use super::step::{Answer, Running, Source};
use super::Core;
use crate::creature::conversation::{Line, Message, Piece};
use crate::creature::protocol::{Notice, OpenCall};
use crate::creature::vocab::{CallEnd, CallNo, Content, RowNo, ToolCall, TurnEnd, When};

impl<C: Content> Core<C> {
    /// `pieces` fit, or `check` had refused them.
    pub(super) fn switch_line(
        &mut self,
        of: Line<C>,
        pieces: &[Piece<C>],
        any_origin: bool,
        keep_turn: bool,
    ) {
        let here = self.line.is(&of);
        if !here && !any_origin {
            return;
        }
        let base = if here { self.line.clone() } else { of };
        let Ok(new) = base.grow(pieces, self.keeping.record()) else {
            return;
        };
        // The running turn goes on when the new line ends as the old one does.
        let stays = keep_turn
            || here
                && match (self.line.messages().last(), new.messages().last()) {
                    (Some(old), Some(new)) => old.mark.is(&new.mark),
                    (old, new) => old.is_none() && new.is_none(),
                };
        if !stays {
            self.leave(&new);
        }
        let number = new.row();
        self.line = new;
        if !stays {
            self.close_calls();
        }
        self.keeping.need(number);
        self.tell(Notice::LineSwitched(number));
    }

    /// End the turn, with what the old line has and the new one has not.
    fn leave(&mut self, new: &Line<C>) {
        let there: HashSet<_> = new.messages().iter().map(|one| one.mark.place()).collect();
        let stands = |message: &Option<Arc<Message<C>>>| {
            message
                .as_ref()
                .is_some_and(|one| there.contains(&one.mark.place()))
        };
        let gone: Vec<CallNo> = self
            .running
            .iter()
            .filter(|(_, one)| !stands(&one.message))
            .map(|(call, _)| *call)
            .collect();
        // Ends of its calls, and words that a stopped turn has put into it.
        let waiting = self.course.waiting();
        let of_it = |event: &u64, one: &Source<C>| {
            let is_somewhere = one.how.is_some() || one.message.is_some();
            let is_told = one.written && !waiting.contains(event);
            is_somewhere && !is_told && !stands(&one.message)
        };
        let of_it = self.events.iter().filter(|(event, one)| of_it(event, one));
        let unheard: Vec<u64> = of_it.map(|(event, _)| *event).collect();
        self.asking.is_left = true;
        self.course.leave(&gone, &unheard);
        for call in &gone {
            if let Some(one) = self.running.get_mut(call) {
                one.unanswered = false;
            }
        }
        for event in unheard {
            self.settle(event, TurnEnd::Dropped);
        }
        self.composing = Default::default();
        self.carry_out();
        // A turn that ends without the host has ended with that.
        self.said.clear();
        self.asking.is_left = false;
    }

    /// Answer the calls that the line leaves open and that nobody runs any more.
    fn close_calls(&mut self) {
        self.close_named_calls();
        let there: HashSet<_> = self
            .line
            .messages()
            .iter()
            .map(|one| one.mark.place())
            .collect();
        let stands = |one: &Running<C>| {
            let message = one.message.as_ref();
            message.is_some_and(|message| there.contains(&message.mark.place()))
        };
        let is_left = |one: &Running<C>| one.id.is_empty() && one.unanswered && stands(one);
        let left = self.running.iter().filter(|(_, one)| is_left(one));
        for call in left.map(|(call, _)| *call).collect::<Vec<_>>() {
            let Some(one) = self.running.get_mut(&call) else {
                continue;
            };
            one.unanswered = false;
            let lost = || (self.texts.lost_text.clone(), one.row, CallEnd::Lost);
            let (content, row, how) = one.result.take().unwrap_or_else(lost);
            let (id, name, how) = (String::new(), one.name.clone(), Some(how));
            self.answers
                .push(Answer { call, id, name, content, row, how });
        }
        self.add_answers();
    }

    /// Whether the line may end with calls that the core does not know: no turn runs, and
    /// no call that it still has to answer.
    pub(super) fn is_at_rest(&self) -> bool {
        !self.in_turn() && !self.running.values().any(|one| one.unanswered)
    }

    /// Answer calls that came with another line and that nobody runs.
    pub(super) fn close_forgotten_calls(&mut self) {
        let runs = |id: &String| {
            self.running
                .values()
                .any(|one| one.unanswered && one.id == *id)
                || self.answers.iter().any(|one| one.id == *id)
        };
        if self.line.open_calls().iter().any(|id| !runs(id)) {
            self.close_named_calls();
        }
    }

    fn close_named_calls(&mut self) {
        let Some(last) = self
            .line
            .messages()
            .iter()
            .rfind(|one| !one.calls.is_empty())
            .cloned()
        else {
            return;
        };
        let waits = self.line.open_calls().to_vec();
        for (at, call) in last
            .calls
            .iter()
            .enumerate()
            .filter(|(_, one)| waits.contains(&one.id))
        {
            let row = last.call_rows.get(at).copied().unwrap_or(0);
            self.says_lost(call.id.clone(), row);
        }
    }

    fn says_lost(&mut self, id: String, row: RowNo) {
        let lost = self.texts.lost_text.clone();
        self.say(Message::answer(id, lost, row, Some(CallEnd::Lost)));
    }

    /// Bring what the session had into the core. Returns the ends of the calls that were lost.
    pub(super) fn settle_in(&mut self) -> Vec<u64> {
        let Some(resume) = self.resume.take() else {
            return Vec::new();
        };
        if let Some(half_answer) = resume.half_answer {
            self.say(Message::of_model(half_answer.said, half_answer.calls));
        }
        let (background, open) = resume
            .open_calls
            .into_iter()
            .partition(|one| one.background);
        self.reopen(resume.ended_calls, open);
        self.of_calls = resume.of_calls.into_iter().collect();
        let unread = resume.unread_events.iter().map(|one| one.row).collect();
        self.were_cut(resume.cut_requests, resume.told_requests, unread);
        for one in resume.unread_events {
            let message = one.call.and_then(|(row, _)| self.message_of(row));
            let call_id = one.call.map(|(row, _)| id_of(&message, row));
            let event = match one.call {
                Some(_) => self.course.own(one.when),
                None => self.course.came(one.kind, one.sender.clone(), one.when),
            };
            if one.call.is_some() {
                self.of_calls.insert(one.row);
            }
            self.source(event, one.sender, Some(one.content), one.row, message);
            self.is_end(event, one.call.map(|(_, how)| how), call_id);
            if let Some(tag) = one.tag {
                self.has_tag(event, tag);
            }
        }
        self.reopen_in_background(background)
    }

    /// The event tells of the end of a call from before the program began.
    fn is_end(&mut self, event: u64, how: Option<CallEnd>, call_id: Option<String>) {
        if let Some(source) = self.events.get_mut(&event) {
            source.how = how;
            source.call_id = call_id.filter(|id| !id.is_empty());
        }
    }

    /// Call those again that are awaited still. Returns the ends of the others, which come along
    /// with the next turn.
    fn reopen_in_background(&mut self, open: Vec<OpenCall<C>>) -> Vec<u64> {
        let mut lost = Vec::new();
        for OpenCall { row, name, run, rerun, .. } in open {
            let message = self.message_of(row);
            if !rerun {
                let event = self.course.own(When::NoWake);
                self.of_calls.insert(row);
                let id = id_of(&message, row);
                self.source(event, name, Some(self.texts.lost_text.clone()), row, message);
                self.is_end(event, Some(CallEnd::Lost), Some(id));
                lost.push(event);
                continue;
            }
            let (call, id) = (self.course.reopen_in_background(), id_of(&message, row));
            self.running.insert(
                call,
                Running { id, name, row, run: None, message, result: None, unanswered: false },
            );
            self.begin_call(call, run);
        }
        lost
    }

    /// The message that has the call with this row.
    fn message_of(&self, row: RowNo) -> Option<Arc<Message<C>>> {
        self.line
            .messages()
            .iter()
            .rfind(|one| one.call_rows.contains(&row))
            .cloned()
    }

    /// Answer the open calls of the last answer, but for those that are awaited still.
    fn reopen(&mut self, ended: Vec<(RowNo, RowNo, C, CallEnd)>, open: Vec<OpenCall<C>>) {
        let Some(last) = self
            .line
            .messages()
            .iter()
            .rfind(|one| !one.calls.is_empty())
            .cloned()
        else {
            return;
        };
        let waits = self.line.open_calls().to_vec();
        let mut still = Vec::new();
        for (at, ToolCall { id, name, .. }) in last.calls.iter().enumerate() {
            if !waits.contains(id) {
                continue;
            }
            let row = last.call_rows.get(at).copied().unwrap_or(0);
            let result = ended.iter().find(|(call, ..)| *call == row && row > 0);
            let awaited = open
                .iter()
                .find(|one| one.rerun && one.row == row && row > 0);
            match (result, awaited) {
                (Some((_, end, content, how)), _) => {
                    self.say(Message::answer(id.clone(), content.clone(), *end, Some(*how)));
                }
                (None, Some(one)) => still.push((id.clone(), name.clone(), row, one.run.clone())),
                (None, None) => {
                    self.says_lost(id.clone(), row);
                }
            }
        }
        if still.is_empty() {
            return;
        }
        let numbers = self.course.reopen(still.len());
        for (call, (id, name, row, run)) in numbers.into_iter().zip(still) {
            let message = Some(last.clone());
            self.running.insert(
                call,
                Running { id, name, row, run: None, message, result: None, unanswered: true },
            );
            self.begin_call(call, run);
        }
    }
}

/// What the model calls the call with this row.
fn id_of<C>(message: &Option<Arc<Message<C>>>, row: RowNo) -> String {
    let of = |one: &Arc<Message<C>>| {
        let at = one.call_rows.iter().position(|other| *other == row)?;
        Some(one.calls.get(at)?.id.clone())
    };
    message.as_ref().and_then(of).unwrap_or_default()
}
