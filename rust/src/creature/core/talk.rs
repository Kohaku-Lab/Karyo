//! What the model says, and what its calls bring.

use super::step::{Answer, Running};
use super::Core;
use crate::creature::conversation::{Message, Role};
use crate::creature::protocol::Row;
use crate::creature::vocab::{CallEnd, CallNo, Content, Decision, RowNo, Run, ToolCall};

impl<C: Content> Core<C> {
    /// Put a message behind the line. The rules of calls and those of the line agree, so it
    /// fits.
    pub(super) fn say(&mut self, one: Message<C>) {
        if one.role == Role::User {
            self.close_forgotten_calls();
        }
        if let Err(why) = self.line.add(one, self.keeping.record()) {
            panic!("a message does not fit: {why}; {:?}", self.lately);
        }
    }

    pub(super) fn called(&mut self, said: ToolCall<C>, decision: Decision<C>) {
        let (run, why) = match decision {
            Decision::Run(run) => (Some(run), None),
            Decision::Refuse(why) => (None, Some(why)),
        };
        let row = self.is_written(&said, run.as_ref());
        let call = match &run {
            Some(run) => {
                let named = |id: &String| self.wrote.iter().find(|(.., one)| one.id == *id);
                let after = run.after.iter().filter_map(named).map(|(call, ..)| *call);
                let after = after.collect();
                self.course
                    .called(run.ordered, run.background, run.notify, false, after)
            }
            None => self.course.called(false, false, true, true, Vec::new()),
        };
        let result = why.map(|content| {
            let how = CallEnd::Refused;
            let end =
                self.keep(Row::CallEnded { call: row, how, content: &content, no_wake: false });
            (content, end, how)
        });
        let (id, name) = (said.id.clone(), said.name.clone());
        if id.is_empty() {
            self.course.tells_apart(call);
        }
        let one = Running { id, name, row, run, message: None, result, unanswered: true };
        self.running.insert(call, one);
        self.wrote.push((call, row, said));
    }

    /// The row of a call, with what was said before it.
    fn is_written(&mut self, tool_call: &ToolCall<C>, run: Option<&Run<C>>) -> RowNo {
        let from = self.said.partition_point(|(at, _)| *at < self.wrote.len());
        let text_before = &self.said[from..];
        self.keeping.keep(Row::Call { text_before, tool_call, run })
    }

    /// The turn was stopped before anybody said whether this call may run. It is behind all that
    /// have a number, and gets none.
    pub(super) fn stopped_undecided(&mut self, said: ToolCall<C>) {
        let (call, how) = (CallNo::MAX, CallEnd::Stopped);
        let row = self.is_written(&said, None);
        let content = self.texts.stopped_text.clone();
        let end = self.keep(Row::CallEnded { call: row, how, content: &content, no_wake: false });
        let (id, name, how) = (said.id.clone(), said.name.clone(), Some(how));
        self.answers
            .push(Answer { call, id, name, content, row: end, how });
        self.wrote.push((call, row, said));
    }

    /// Make a message of what the model has said and called. False when that is nothing.
    pub(super) fn close_answer(&mut self) -> bool {
        let (said, wrote) = (std::mem::take(&mut self.said), std::mem::take(&mut self.wrote));
        if said.is_empty() && wrote.is_empty() {
            return false;
        }
        let numbers: Vec<CallNo> = wrote.iter().map(|(call, ..)| *call).collect();
        let wrote = wrote
            .into_iter()
            .map(|(_, row, said)| (row, said))
            .collect();
        self.say(Message::of_model(said, wrote));
        let message = self.line.messages().last().cloned();
        for call in &numbers {
            if let Some(one) = self.running.get_mut(call) {
                one.message = message.clone();
            }
        }
        // One of them may have ended while the model went on writing.
        for source in self.events.values_mut() {
            if source.call.is_some_and(|call| numbers.contains(&call)) {
                source.message = message.clone();
            }
        }
        true
    }

    /// The host reports the end of a call.
    pub(super) fn ended(&mut self, call: CallNo, content: C, how: CallEnd) {
        let Some(row) = self.running.get(&call).map(|one| one.row) else {
            return;
        };
        if self
            .course
            .calls()
            .get(call)
            .is_none_or(|call| call.is_over())
        {
            return;
        }
        self.has_result(call, row, content, how);
        self.course.ended(call, how);
    }

    fn has_result(&mut self, call: CallNo, row: u64, content: C, how: CallEnd) {
        let no_wake = self.course.is_hushed(call);
        let end = self.keep(Row::CallEnded { call: row, how, content: &content, no_wake });
        if let Some(one) = self.running.get_mut(&call) {
            one.result = Some((content, end, how));
        }
    }

    /// A call is stopped that the host has not heard of.
    pub(super) fn answer_never_ran(&mut self, call: CallNo) {
        let Some(row) = self.running.get(&call).map(|one| one.row) else {
            return;
        };
        let content = self.texts.stopped_text.clone();
        self.has_result(call, row, content, CallEnd::Stopped);
    }

    pub(super) fn answer(&mut self, call: CallNo) {
        if let Some(one) = self.running.remove(&call) {
            let (content, row, how) = one
                .result
                .unwrap_or_else(|| (self.texts.stopped_text.clone(), 0, CallEnd::Stopped));
            let (id, name, how) = (one.id, one.name, Some(how));
            self.answers
                .push(Answer { call, id, name, content, row, how });
        }
    }

    /// Answer the calls that are over, in the order in which the model wrote them. The end of one
    /// without an id is a message of its own.
    pub(super) fn add_answers(&mut self) {
        let mut answers = std::mem::take(&mut self.answers);
        answers.sort_by_key(|one| (one.id.is_empty(), one.call));
        for one in answers {
            if !one.id.is_empty() {
                self.say(Message::answer(one.id, one.content, one.row, one.how));
            } else if self.line.open_calls().is_empty() {
                let source_rows = if one.row > 0 {
                    vec![one.row]
                } else {
                    Vec::new()
                };
                let (sender, how) = (Some(one.name), one.how);
                let said = Message::new(Role::User, one.content);
                self.say(Message { source_rows, sender, how, ..said });
            } else {
                self.answers.push(one);
            }
        }
    }
}
