//! What the model says while the host still decides about one of its calls.
//!
//! The calls of an answer keep the order in which the model wrote them, however late one of them
//! is allowed. So everything behind an undecided call waits for it.

use std::collections::VecDeque;

use super::Core;
use crate::creature::protocol::Want;
use crate::creature::vocab::{Content, Decision, QuestionNo, ToolCall, Work};

pub(super) enum Piece<C> {
    Said(C),
    Called {
        question: QuestionNo,
        said: ToolCall<C>,
        decision: Option<Decision<C>>,
    },
    Whole {
        instead: Option<C>,
        ask_again: bool,
    },
}

/// The pieces that wait, the first of them for a decision.
pub(super) struct Asking<C> {
    left: VecDeque<Piece<C>>,
    pub last: QuestionNo,
    /// The conversation goes on with another line, which hears nothing of these.
    pub is_left: bool,
}

impl<C> Default for Asking<C> {
    fn default() -> Self {
        Asking { left: VecDeque::new(), last: 0, is_left: false }
    }
}

impl<C: Content> Asking<C> {
    /// Whether the model has written its answer to the end.
    pub fn is_whole(&self) -> bool {
        matches!(self.left.back(), Some(Piece::Whole { .. }))
    }

    pub fn has_call(&self, id: &str) -> bool {
        self.left
            .iter()
            .any(|one| matches!(one, Piece::Called { said, .. } if said.id == id))
    }

    /// The call of this question, if it has no answer yet.
    pub fn asked(&self, no: QuestionNo) -> Option<&ToolCall<C>> {
        self.left.iter().find_map(|one| match one {
            Piece::Called { question, said, decision: None } if *question == no => Some(said),
            _ => None,
        })
    }

    pub fn waits(&self, no: QuestionNo) -> bool {
        self.asked(no).is_some()
    }

    /// The ids of the calls that wait here before the one that this question is about; of all
    /// without one.
    pub fn calls_before(&self, no: Option<QuestionNo>) -> impl Iterator<Item = &str> {
        let called = self.left.iter().filter_map(|one| match one {
            Piece::Called { question, said, .. } => Some((*question, said.id.as_str())),
            _ => None,
        });
        called
            .take_while(move |(question, _)| Some(*question) != no)
            .map(|(_, id)| id)
    }

    fn decide(&mut self, no: QuestionNo, how: Decision<C>) {
        for one in &mut self.left {
            match one {
                Piece::Called { question, decision, .. }
                    if *question == no && decision.is_none() =>
                {
                    *decision = Some(how);
                    return;
                }
                _ => {}
            }
        }
    }

    fn next(&mut self) -> Option<Piece<C>> {
        match self.left.front()? {
            Piece::Called { decision: None, .. } => None,
            _ => self.left.pop_front(),
        }
    }
}

impl<C: Content> Core<C> {
    /// The next piece of the answer.
    pub(super) fn hears(&mut self, mut one: Piece<C>) {
        self.course.begun();
        if self.asking.is_whole() {
            return;
        }
        if let Piece::Called { question, said, decision: None } = &mut one {
            self.asking.last += 1;
            *question = self.asking.last;
            self.wants
                .push(Want::MayCall { question: *question, tool_call: said.clone() });
        }
        self.asking.left.push_back(one);
        self.take_pieces();
    }

    /// The call that a question is about: `Some(None)` when it is decided or taken back, `None`
    /// when there was no such question.
    pub fn asked(&self, question: QuestionNo) -> Option<Option<&ToolCall<C>>> {
        (question <= self.asking.last).then(|| self.asking.asked(question))
    }

    pub(super) fn decided(&mut self, question: QuestionNo, decision: Decision<C>) {
        self.asking.decide(question, decision);
        self.take_pieces();
    }

    fn take_pieces(&mut self) {
        while let Some(one) = self.asking.next() {
            match one {
                Piece::Said(content) => self.says(content),
                Piece::Called { said, decision: Some(decision), .. } => self.called(said, decision),
                Piece::Called { decision: None, .. } => {}
                Piece::Whole { instead, ask_again } => {
                    if let Some(content) = instead {
                        self.said = vec![(0, content)];
                    }
                    self.close_answer();
                    self.course.answered(ask_again);
                }
            }
        }
    }

    fn says(&mut self, content: C) {
        let at = self.wrote.len();
        let more = match self.said.last_mut() {
            Some((last, said)) if *last == at => said.append(content),
            _ => Err(content),
        };
        if let Err(content) = more {
            self.said.push((at, content));
        }
    }

    /// The answer ends here, and what was said stays. A call that waits for its decision, or
    /// behind such a one, was `stopped` before it began; when the request failed, or another line
    /// is in use, it never was.
    pub(super) fn breaks_off(&mut self, stopped: bool) {
        for one in std::mem::take(&mut self.asking.left) {
            match one {
                Piece::Said(content) => self.says(content),
                Piece::Called { question, said, decision } => {
                    if decision.is_none() {
                        self.wants.push(Want::Cancel(Work::May(question)));
                    }
                    if stopped {
                        self.stopped_undecided(said);
                    }
                }
                Piece::Whole { .. } => {}
            }
        }
    }
}
