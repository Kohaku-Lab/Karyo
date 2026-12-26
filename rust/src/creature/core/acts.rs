//! Decisions become wants, rows and messages.

use super::course::Act;
use super::Core;
use crate::creature::protocol::{Notice, Row, Want};
use crate::creature::vocab::{CallEnd, CallNo, Content, Run, Work};

impl<C: Content> Core<C> {
    pub(super) fn carry_out(&mut self) {
        loop {
            let acts = self.course.acts();
            if acts.is_empty() {
                break;
            }
            for act in acts {
                self.act(act);
            }
        }
        // While words are made for calls that go to the background, the answers wait for them.
        if self.composing.now_in_background.is_empty() {
            self.add_answers();
        }
        self.cut.retain(|event, _| self.course.is_cut(*event));
        let calls = self.course.calls();
        self.running
            .retain(|call, one| one.unanswered || calls.get(*call).is_some());
    }

    fn act(&mut self, act: Act) {
        match act {
            Act::Compose { ticket, events, now_in_background, cut_requests: cut, busy } => {
                self.compose(ticket, events, now_in_background, cut, busy);
            }
            Act::Choose { ticket, at, events } => self.offer(ticket, at, events),
            Act::TurnBegan => {
                self.keeping.note(Row::TurnBegan);
                self.tell(Notice::TurnBegan);
            }
            Act::AskModel { request, new_input, half_answer } => {
                self.wants
                    .push(Want::AskModel { request, new_input, half_answer })
            }
            Act::CloseAnswer => {
                self.close_answer();
            }
            Act::WaitForModel(request) => self.wants.push(Want::WaitForModel(request)),
            Act::Start(call) => {
                let run = self
                    .running
                    .get_mut(&call)
                    .and_then(|one| Some((one.row, one.run.take()?)));
                if let Some((row, run)) = run {
                    if let Some(run) = self.keeping.may_begin(row, call, run) {
                        self.begin_call(call, run);
                    }
                }
            }
            Act::CallWaits { call, behind } => self.tell(Notice::CallWaits { call, behind }),
            Act::CallInBackground { call, still_blocks } => {
                self.tell(Notice::CallInBackground { call, still_blocks })
            }
            Act::Cancel(Work::Call(call)) if self.keeping.drop_held(call) => {
                self.answer_never_ran(call);
                self.course.ended(call, CallEnd::Stopped);
            }
            Act::Cancel(work) => {
                // A request that is answered runs no more, though the answer is not taken in.
                if !(matches!(work, Work::Ask(_)) && self.asking.is_whole()) {
                    self.wants.push(Want::Cancel(work));
                }
                if matches!(work, Work::Ask(_)) {
                    self.breaks_off(!self.asking.is_left);
                }
            }
            Act::NeverRan(call) => self.answer_never_ran(call),
            Act::Answer { call, .. } => self.answer(call),
            Act::Reports { event, call, how } => {
                let Some(one) = self.running.get_mut(&call) else {
                    return;
                };
                one.unanswered &= !one.id.is_empty();
                let (content, row) = one
                    .result
                    .take()
                    .map(|(content, row, _)| (content, row))
                    .unzip();
                let (sender, message) = (one.name.clone(), one.message.clone());
                let call_id = Some(one.id.clone()).filter(|id| !id.is_empty());
                self.of_calls.extend(row);
                self.source(event, sender, content, row.unwrap_or(0), message);
                if let Some(source) = self.events.get_mut(&event) {
                    (source.call, source.how) = (Some(call), Some(how));
                    source.call_id = call_id;
                }
            }
            Act::WrapUp { ticket, how, background } => match self.options.wrap_up {
                true => self
                    .wants
                    .push(Want::WrapUpTurn { ticket, how, background }),
                false => self.course.wrapped_up(ticket),
            },
            Act::TurnOver(how) => {
                self.keep(Row::TurnOver(how));
                self.tell(Notice::TurnOver(how));
            }
            Act::Cut => self.write_cut(),
            Act::Settle { event, how } => self.settle(event, how),
        }
    }

    pub(super) fn begin_calls(&mut self, calls: Vec<(CallNo, Run<C>)>) {
        for (call, run) in calls {
            self.begin_call(call, run);
        }
    }

    pub(super) fn begin_call(&mut self, call: CallNo, run: Run<C>) {
        if let Some(one) = self.running.get(&call) {
            self.wants
                .push(Want::CallTool { call, id: one.id.clone(), run });
        }
    }

    pub(super) fn tell(&mut self, notice: Notice) {
        self.wants.push(Want::Tell(notice));
    }
}
