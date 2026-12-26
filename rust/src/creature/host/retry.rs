//! Waiting for a model that does not answer: how long, how often, and what is said of it.

use std::time::Duration;

use super::{Act, Host, Left, Waits};
use crate::creature::core::Core;
use crate::creature::protocol::{Input, Want};
use crate::creature::vocab::{Content, RequestNo, WaitEnd};

/// When the model is asked again after a failure that may pass: after `first`, then after twice as
/// long each time, up to `longest`. When it has waited for `in_all` without an answer the turn
/// fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retry {
    pub first: Duration,
    pub longest: Duration,
    pub in_all: Duration,
}

impl Default for Retry {
    /// 1 s, 2 s, 4 s and so on up to 60 s, for ten minutes.
    fn default() -> Self {
        Retry {
            first: Duration::from_secs(1),
            longest: Duration::from_secs(60),
            in_all: Duration::from_secs(600),
        }
    }
}

/// Where such a wait stands.
pub(super) struct Tries {
    retry: Retry,
    /// How often the model was asked without an answer.
    count: u32,
    waited: Duration,
}

impl Tries {
    pub fn new(retry: Retry) -> Self {
        Tries { retry, count: 0, waited: Duration::ZERO }
    }

    /// The next pause; None when it has waited long enough.
    fn pause(&mut self) -> Option<Duration> {
        let Retry { first, longest, in_all } = self.retry;
        let twice = 2u32.checked_pow(self.count).unwrap_or(u32::MAX);
        let pause = first.saturating_mul(twice).min(longest);
        self.count = self.count.saturating_add(1);
        self.waited = self.waited.saturating_add(pause);
        (self.waited <= in_all).then_some(pause)
    }
}

impl<C: Content> Host<C> {
    /// Whether the answer to a request says that it failed, and whether that may pass. What was
    /// said is taken back when the request is made again as it was.
    pub(super) fn looks_at(&mut self, input: &mut Input<C>) -> Option<bool> {
        match input {
            Input::ModelFailed { temporary, forget, .. } => {
                *forget |= *temporary && self.tries.is_some();
                Some(*temporary)
            }
            Input::ModelDone { .. } => {
                self.is_answered();
                None
            }
            _ => None,
        }
    }

    /// `before`: where what the core wanted then begins.
    pub(super) fn has_failed(&mut self, is_temporary: bool, before: usize) {
        let waits = |one: &Left<C>| matches!(one, Left::Want(Want::WaitForModel(_), _));
        let mut why = self.reason();
        if self.left.iter().skip(before).any(waits) {
            if self.tries.is_none() {
                self.left.insert(before, Left::Failed(why));
            }
            return;
        }
        if is_temporary {
            why += " (it may pass, but nothing here asks again: the option `retry` does)";
        }
        self.why = Some(why.clone());
        self.left.insert(before, Left::Failed(why));
    }

    /// The model has answered, or another turn begins.
    pub(super) fn is_answered(&mut self) {
        self.why = None;
        if let Some(tries) = &mut self.tries {
            *tries = Tries::new(tries.retry);
        }
    }

    pub(super) fn waits_for_model(&mut self, core: &mut Core<C>, request: RequestNo) {
        let why = self.reason();
        let Some(tries) = &mut self.tries else {
            return;
        };
        if let Some(pause) = tries.pause() {
            let again = Some((self.timer(Waits::Model(request)), pause));
            return self.acts.push_back(Act::RequestFailed { why, again });
        }
        let why = format!("{why} (asked {} times)", tries.count);
        self.why = Some(why.clone());
        self.acts.push_back(Act::RequestFailed { why, again: None });
        self.says(core, Input::WaitOver { request, why: WaitEnd::GaveUp });
    }

    fn reason(&self) -> String {
        let nobody = || "nobody said why".into();
        self.why.clone().unwrap_or_else(nobody)
    }
}
