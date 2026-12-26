//! The kernel with its loop: `for want in &kernel`, or `while let Some(want) = kernel.next().await`.
//!
//! It belongs to no async runtime. A future that a want is started with is polled by the loop
//! itself, and a closure gets a thread of its own; both may be used side by side.
//!
//! Where the kernel decides something, this has it otherwise:
//!
//! | Decision | Otherwise |
//! |---|---|
//! | which waiting events a turn takes, and in which order | `Options::choose`, then [`ChooseEvents::take`] |
//! | that a turn opens at once | [`Kernel::step`] with `Input::PauseTurns` or `Input::HoldEvents` |
//! | that calls go on in the background when a person speaks | `Options::background_on_message` |
//! | how events become messages | `Options::compose`, then [`ComposeMessages::write`] |
//! | whether a call may run, and beside which | [`MayCall::refuse`], [`MayCall::ordered`], [`MayCall::after`], [`MayCall::background`] |
//! | that a message waits while you decide about a call | [`MayCall::run`] at once, and ask inside the tool |
//! | what a restart does with a call that ran | [`Builder::rerun`] |
//! | that a turn fails when the model does not answer | [`Builder::retry`], or `Options::wait` and [`WaitForModel::over`] |
//! | that the model is asked again after calls | [`AskModel::skip`], [`AskModel::refuse`], [`AskModel::suspend`] |
//! | what happens before a turn ends | `Options::wrap_up`, then [`WrapUpTurn::done`] |
//! | that calls in the background outlive a stop | [`Kernel::stop_all`], [`Kernel::stop_call`] |
//! | what the model reads of a call without a result | the texts of [`Builder::new`] |
//! | that nothing runs whose record is not on disk | [`Builder::skip_commits`], [`Kernel::skip_commit`] |
//!
//! The same with the reasons, for every language: <https://github.com/Kohaku-Lab/Karyo/blob/main/docs/choices.md>.

mod builder;
mod later;
mod run;
#[cfg(test)]
mod tests;
mod want;

use std::fmt;
use std::future::{poll_fn, Future};
use std::pin::Pin;
use std::sync::{Arc, Weak};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::Duration;

pub use builder::Builder;
pub use later::{block_on, Later};
use run::{locked, Inside};
pub use want::{
    AskModel, CallTool, ChooseEvents, ComposeMessages, Failed, MayCall, Piece, TurnOver,
    WaitForModel, Want, WrapUpTurn,
};

use crate::creature::conversation::{Line, LineError, Message, Piece as Part, Role};
use crate::creature::core::Misuse;
pub use crate::creature::host::Retry;
use crate::creature::host::{Host, PATIENCE};
use crate::creature::protocol::{Input, Notice};
use crate::creature::session::Session;
use crate::creature::storage::StorageError;
use crate::creature::vocab::{CallNo, Content, EventKind, RowNo, StopFor, Tag, TurnEnd, When};

/// What a content needs so that a kernel can carry it between threads and say why a tool failed.
pub trait Carried: Content + From<String> + Send + Sync + 'static {}
impl<C: Content + From<String> + Send + Sync + 'static> Carried for C {}

/// One agent: what happens goes in, and the loop gives what it wants. A clone is the same agent.
pub struct Kernel<C: Content = String>(Arc<Inside<C>>);

impl<C: Content> Clone for Kernel<C> {
    fn clone(&self) -> Self {
        Kernel(self.0.clone())
    }
}

/// A call that runs, or waits for its turn. `call` is its number while the program runs, `id` what
/// the model calls it, which stays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningCall {
    pub call: CallNo,
    pub id: String,
    pub name: String,
}

/// Which call is meant: a [`RunningCall`], its number, or the id that the model gave it and that
/// a message has as its `call_id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WhichCall {
    Number(CallNo),
    Id(String),
}

impl From<CallNo> for WhichCall {
    fn from(call: CallNo) -> Self {
        WhichCall::Number(call)
    }
}

impl From<&RunningCall> for WhichCall {
    fn from(one: &RunningCall) -> Self {
        WhichCall::Number(one.call)
    }
}

impl From<RunningCall> for WhichCall {
    fn from(one: RunningCall) -> Self {
        WhichCall::Number(one.call)
    }
}

impl From<&str> for WhichCall {
    fn from(id: &str) -> Self {
        WhichCall::Id(id.into())
    }
}

impl From<String> for WhichCall {
    fn from(id: String) -> Self {
        WhichCall::Id(id)
    }
}

/// What may be shown besides the wants. Without somebody who listens the faults are written to the
/// standard error.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum News {
    Notice(Notice),
    /// The disk refuses. No call begins whose row is not on disk, and it is tried again.
    CommitRefused {
        up_to: RowNo,
        why: StorageError,
    },
    /// A request to the model has failed, for its service or for a fault of the program. `again`:
    /// it is made again after so long; None when the turn fails, or when the program waits itself.
    /// When half an answer was taken back, `Notice::AnswerTakenBack` says so before.
    RequestFailed {
        why: String,
        again: Option<Duration>,
    },
    /// The work that another want was started with has failed, such as a tool, whose fault the
    /// model reads too.
    WorkFailed {
        what: String,
        why: String,
    },
}

impl fmt::Display for News {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            News::Notice(notice) => write!(to, "{notice:?}"),
            News::CommitRefused { why, .. } => write!(to, "the session cannot be written: {why}"),
            News::RequestFailed { why, again: None } => write!(to, "the request failed: {why}"),
            News::RequestFailed { why, again: Some(after) } => {
                write!(to, "the request failed: {why}; it is made again in {after:?}")
            }
            News::WorkFailed { what, why } => write!(to, "{what} failed: {why}"),
        }
    }
}

/// An event with all that can be said of it. A text alone is one of the user.
#[derive(Clone, Debug)]
pub struct Event<C = String> {
    content: C,
    sender: String,
    kind: EventKind,
    when: When,
}

impl<C> Event<C> {
    pub fn new(content: impl Into<C>) -> Self {
        Event {
            content: content.into(),
            sender: "user".into(),
            kind: EventKind::Person,
            when: When::Shared,
        }
    }

    /// Somebody else than the user said it, who is no person unless `kind` says so.
    pub fn from(mut self, sender: impl Into<String>) -> Self {
        self.sender = sender.into();
        self.kind = match self.sender.as_str() {
            "user" => EventKind::Person,
            _ => EventKind::Other,
        };
        self
    }

    pub fn kind(mut self, kind: EventKind) -> Self {
        self.kind = kind;
        self
    }

    /// Whether it opens a turn, and with whom it shares it.
    pub fn when(mut self, when: When) -> Self {
        self.when = when;
        self
    }
}

impl From<&str> for Event<String> {
    fn from(content: &str) -> Self {
        Event::new(content)
    }
}

impl From<String> for Event<String> {
    fn from(content: String) -> Self {
        Event::new(content)
    }
}

/// How the turn of an event ends, once it has: awaited, or waited for with `wait`. `Suspended`
/// when the kernel was closed before. It is there as soon as the turn is over, perhaps before the
/// loop has come to its `Want::TurnOver`: who prints in both places needs an order of their own.
pub struct Turn {
    tag: Tag,
    over: Later<TurnEnd>,
}

impl Turn {
    /// The name of the event, as `ComposeMessages` and `ChooseEvents` have it.
    pub fn tag(&self) -> Tag {
        self.tag
    }

    /// Block this thread until then. Not between two wants of the loop, which would wait too.
    pub fn wait(self) -> TurnEnd {
        self.over.wait()
    }
}

impl Future for Turn {
    type Output = TurnEnd;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<TurnEnd> {
        Pin::new(&mut self.over).poll(context)
    }
}

impl Default for Kernel {
    fn default() -> Self {
        Self::new()
    }
}

impl Kernel {
    /// An agent whose conversation lives as long as the program.
    pub fn new() -> Self {
        Self::builder()
            .open()
            .expect("nothing is read without a session")
    }

    /// Go on where `name` stands in the session. What ran when the program ended is told to the
    /// model as lost.
    pub fn open(session: &Session, name: &str) -> Result<Self, StorageError> {
        Self::builder().session(session, name).open()
    }

    /// Everything that can be chosen, for contents that are texts. For others there is
    /// [`Builder::new`].
    pub fn builder() -> Builder {
        Builder::default()
    }
}

impl<C: Carried> Kernel<C> {
    // What is there.

    /// The conversation as it stands now.
    pub fn line(&self) -> Line<C> {
        locked(&self.0.state).core.line().clone()
    }

    /// What the model has said last. None when something else stands at the end, such as the
    /// user's own message after a failure.
    pub fn last_answer(&self) -> Option<C> {
        let line = self.line();
        let last = line.messages().last()?;
        if last.role != Role::Assistant {
            return None;
        }
        let mut parts = last.said.iter().map(|(_, content)| content.clone());
        let first = parts.next()?;
        Some(parts.fold(first, |mut all, more| {
            // What cannot be joined, such as a picture, stands in the message alone.
            let _ = all.append(more);
            all
        }))
    }

    /// Whether a turn runs. Without one, calls may still run: see `open_calls`.
    pub fn in_turn(&self) -> bool {
        locked(&self.0.state).core.in_turn()
    }

    /// The calls that run or wait.
    pub fn open_calls(&self) -> Vec<RunningCall> {
        self.calls(|_, _| true)
    }

    fn calls(&self, which: impl Fn(&Host<C>, CallNo) -> bool) -> Vec<RunningCall> {
        let state = locked(&self.0.state);
        let all = state.core.open_calls().into_iter();
        all.filter(|(call, ..)| which(&state.host, *call))
            .map(|(call, id, name)| RunningCall { call, id: id.into(), name: name.into() })
            .collect()
    }

    /// What `input` says about each open call that is meant. One that is over needs nothing.
    fn about(&self, which: WhichCall, input: impl Fn(CallNo) -> Input<C>) {
        let meant = self.open_calls().into_iter().filter(|one| match &which {
            WhichCall::Number(call) => one.call == *call,
            WhichCall::Id(id) => one.id == *id,
        });
        self.step(meant.map(|one| input(one.call)).collect::<Vec<_>>())
            .expect("it fits at any time");
    }

    /// The events that no turn has taken yet.
    pub fn waiting_events(&self) -> Vec<Tag> {
        locked(&self.0.state).core.waiting_events()
    }

    /// Why the session is not on disk, when the last try failed.
    pub fn commit_error(&self) -> Option<StorageError> {
        locked(&self.0.state).commit_error.clone()
    }

    // What happens.

    /// Something came in. What is returned says how its turn ended.
    pub fn put(&self, said: impl Into<Event<C>>) -> Turn {
        let (turn, how) = self.event(said.into(), false, Vec::new());
        how.expect("an event always fits");
        turn
    }

    /// End the turn, but not its calls in the background, which [`Self::stop_all`] ends too.
    ///
    /// Every call moves there when the user speaks while it runs. Those that go on come back, and
    /// each can be given to [`Self::stop_call`].
    pub fn stop(&self) -> Vec<RunningCall> {
        self.fits(Input::StopTurn(StopFor::Nothing));
        self.calls(|host, call| !host.stops(call))
    }

    /// End the turn and every call. The model reads of their ends with the next message and is not
    /// asked because of them. What was put and no turn has taken waits on.
    pub fn stop_all(&self) {
        self.fits(Input::StopAll);
    }

    /// End only this call. Nothing happens when it is over.
    pub fn stop_call(&self, which: impl Into<WhichCall>) {
        self.about(which.into(), Input::StopCall);
    }

    /// Take back what `put` brought, if no turn has it. `stop_turn`: else stop that turn.
    pub fn drop_event(&self, tag: Tag, stop_turn: bool) {
        self.fits(Input::DropEvent { tag, stop_turn });
    }

    /// The turn waits for this call no longer.
    pub fn to_background(&self, which: impl Into<WhichCall>) {
        self.about(which.into(), Input::MoveToBackground);
    }

    /// Go on with a line made of `parts` of `from`, the present one or one that was. When the
    /// agent has left `from` meanwhile, nothing happens.
    pub fn switch(&self, from: Line<C>, parts: Vec<Part<C>>) -> Result<(), Misuse> {
        let (any_origin, keep_turn) = (false, false);
        self.step([Input::SwitchLine { from, pieces: parts, any_origin, keep_turn }])
    }

    /// The same, and say this there at once, before everything that waits.
    pub fn switch_and_put(
        &self,
        from: Line<C>,
        parts: Vec<Part<C>>,
        said: impl Into<Event<C>>,
    ) -> Result<Turn, Misuse> {
        let (any_origin, keep_turn) = (false, false);
        let switch = Input::SwitchLine { from, pieces: parts, any_origin, keep_turn };
        let (turn, how) = self.event(said.into(), true, vec![switch]);
        how.map(|()| turn)
    }

    /// Put a message behind the line while no turn runs, such as a system prompt.
    pub fn add(&self, role: Role, content: C) -> Result<(), LineError> {
        self.within(|state| state.core.add(Message::new(role, content)))
    }

    /// Try now to put on disk what it has refused.
    pub fn commit_again(&self) {
        self.within(|state| state.host.commit_again(&mut state.core));
    }

    /// Go on although some rows are not on disk. They go there with the next commit.
    pub fn skip_commit(&self) {
        self.within(|state| state.host.skip_commit(&mut state.core));
    }

    /// Anything else that happened, all of it in one moment.
    pub fn step(&self, inputs: impl IntoIterator<Item = Input<C>>) -> Result<(), Misuse> {
        let inputs = inputs.into_iter().collect();
        self.within(|state| state.host.step(&mut state.core, inputs))
    }

    /// Resolves when nothing runs any more: no turn, and no call in the background.
    pub fn all_done(&self) -> Later<()> {
        let (promise, over) = later::promise(());
        self.within(|state| {
            if !state.is_quiet {
                state.waits_for_quiet.push(promise);
            }
        });
        over
    }

    /// End everything that runs, write it down, and free the name for another kernel. After a
    /// fault the rows are in the session still, whose `commit` can try again.
    pub fn close(&self) -> Later<Result<(), StorageError>> {
        self.fits(Input::Close { stop: true });
        let (promise, over) = later::promise(Ok(()));
        let (kernel, quiet) = (self.clone(), self.all_done());
        thread::spawn(move || {
            quiet.wait_for(PATIENCE);
            kernel.within(|state| state.kill());
            let session = kernel.0.session.as_ref();
            let how = session.map_or(Ok(()), |session| session.commit(0).map(drop));
            locked(&kernel.0.writer).take();
            promise.keep(how);
        });
        over
    }

    /// Leave everything as it is, as the end of the program would. The name is free, and so is
    /// the file of the session when nobody else here writes to it.
    pub fn kill(&self) {
        self.within(|state| state.kill());
        let writer = locked(&self.0.writer).take();
        drop(writer);
    }

    // What it wants.

    /// The next want; None when the kernel was closed. Meanwhile it polls the futures that wants
    /// were started with, so do not wait for anything else between two of these.
    pub fn next(&self) -> impl Future<Output = Option<Want<C>>> + Send + '_ {
        poll_fn(|context| self.poll_next(context))
    }

    /// A want that is there already.
    pub fn try_next(&self) -> Option<Want<C>> {
        match self.poll_next(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(want) => want,
            Poll::Pending => None,
        }
    }

    // Inside.

    /// What cannot fail to fit.
    fn fits(&self, input: Input<C>) {
        self.step([input]).expect("it fits at any time");
    }

    fn event(
        &self,
        said: Event<C>,
        first: bool,
        mut before: Vec<Input<C>>,
    ) -> (Turn, Result<(), Misuse>) {
        let Event { content, sender, kind, when } = said;
        let when = if first { When::First } else { when };
        let (promise, over) = later::promise(TurnEnd::Suspended);
        let (tag, how) = self.within(|state| {
            state.last_tag += 1;
            let tag = state.last_tag;
            if !state.is_over {
                state.turns.insert(tag, promise);
            }
            before.push(Input::Event { tag, content, kind, sender, when });
            let how = state.host.step(&mut state.core, before);
            if how.is_err() {
                state.turns.remove(&tag);
            }
            (tag, how)
        });
        (Turn { tag, over }, how)
    }
}

/// A want does not keep its kernel alive.
struct Loose<C: Content>(Weak<Inside<C>>);

impl<C: Content> Loose<C> {
    fn upgrade(&self) -> Option<Kernel<C>> {
        self.0.upgrade().map(Kernel)
    }
}

/// `for want in &kernel`: the same as `next`, for a program without an async runtime. It blocks
/// the thread, and ends when the kernel was closed.
impl<'a, C: Carried> IntoIterator for &'a Kernel<C> {
    type Item = Want<C>;
    type IntoIter = Wants<'a, C>;

    fn into_iter(self) -> Wants<'a, C> {
        Wants(self)
    }
}

pub struct Wants<'a, C: Content>(&'a Kernel<C>);

impl<C: Carried> Iterator for Wants<'_, C> {
    type Item = Want<C>;

    fn next(&mut self) -> Option<Want<C>> {
        block_on(self.0.next())
    }
}
