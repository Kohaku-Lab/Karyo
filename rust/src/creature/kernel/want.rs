//! What the loop gives, with its answers on it.

use std::error::Error;
use std::fmt;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use super::run::Outcome;
use super::{Carried, Loose};
use crate::creature::conversation::{Line, Message};
use crate::creature::core::Misuse;
use crate::creature::host::{End, WantNo};
use crate::creature::protocol::{Input, TurnEvent, WaitingEvent, Want as Wanted};
use crate::creature::vocab::{
    Boundary, CallEnd, CallNo, Content, Decision, QuestionNo, RequestNo, Run, Tag, TicketNo,
    ToolCall, TurnEnd, WaitEnd,
};

/// One thing that the kernel wants done.
#[non_exhaustive]
pub enum Want<C: Content = String> {
    AskModel(AskModel<C>),
    MayCall(MayCall<C>),
    CallTool(CallTool<C>),
    TurnOver(TurnOver),
    // These come only when an option asks for them.
    ComposeMessages(ComposeMessages<C>),
    ChooseEvents(ChooseEvents<C>),
    WaitForModel(WaitForModel<C>),
    WrapUpTurn(WrapUpTurn<C>),
}

/// The turn has ended. `why`: what it failed of, or why the model was not asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnOver {
    pub how: TurnEnd,
    pub why: Option<String>,
}

impl fmt::Display for TurnOver {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.why {
            Some(why) => write!(to, "{}: {why}", self.how),
            None => write!(to, "{}", self.how),
        }
    }
}

impl<C: Content> Want<C> {
    /// What it is about, for one who hears that the work for it has failed. None for a request,
    /// whose failure is told by itself.
    pub(super) fn what(&self) -> Option<String> {
        Some(match self {
            Want::AskModel(_) | Want::TurnOver(_) => return None,
            Want::MayCall(one) => format!("the decision about the tool {}", one.name),
            Want::CallTool(one) => format!("the tool {}", one.name),
            Want::ComposeMessages(_) => "the making of messages".into(),
            Want::ChooseEvents(_) => "the choice of events".into(),
            Want::WaitForModel(_) => "the wait for the model".into(),
            Want::WrapUpTurn(_) => "the end of a turn".into(),
        })
    }

    pub(super) fn no(&self) -> WantNo {
        match self {
            Want::AskModel(one) => one.of.no,
            Want::MayCall(one) => one.of.no,
            Want::CallTool(one) => one.of.no,
            Want::ComposeMessages(one) => one.of.no,
            Want::ChooseEvents(one) => one.of.no,
            Want::WaitForModel(one) => one.of.no,
            Want::WrapUpTurn(one) => one.of.no,
            Want::TurnOver(_) => 0,
        }
    }
}

/// What a want of the core is here.
pub(super) fn given<C: Carried>(
    of: Of<C>,
    want: Wanted<C>,
    line: Option<Line<C>>,
) -> Option<Want<C>> {
    Some(match want {
        Wanted::AskModel { request, new_input, half_answer } => Want::AskModel(AskModel {
            line: line.unwrap_or_default(),
            new_input,
            half_answer,
            request,
            of,
        }),
        Wanted::MayCall { question, tool_call: call } => {
            let how = Run::new(call.name.clone(), call.args.clone());
            let ToolCall { id, name, args, extra } = call;
            Want::MayCall(MayCall { id, name, args, extra, how, question, of })
        }
        Wanted::CallTool { call, id, run: Run { name, args, .. } } => {
            Want::CallTool(CallTool { call, id, name, args, of })
        }
        Wanted::ComposeMessages { ticket, events, now_in_background, cut_requests, busy } => {
            Want::ComposeMessages(ComposeMessages {
                events,
                now_in_background,
                cut_requests,
                busy,
                background_texts: Vec::new(),
                drop_events: false,
                also: Vec::new(),
                ask_anyway: false,
                ticket,
                of,
            })
        }
        Wanted::ChooseEvents { ticket, at, events } => {
            Want::ChooseEvents(ChooseEvents { at, events, ticket, of })
        }
        Wanted::WaitForModel(request) => Want::WaitForModel(WaitForModel { request, of }),
        Wanted::WrapUpTurn { ticket, how, background } => {
            Want::WrapUpTurn(WrapUpTurn { how, background, ticket, of })
        }
        Wanted::Cancel(_) | Wanted::CommitRows(_) | Wanted::Tell(_) => return None,
    })
}

/// Whose want it is, and which.
pub(super) struct Of<C: Content> {
    pub kernel: Loose<C>,
    pub no: WantNo,
    pub cancelled: Arc<AtomicBool>,
}

impl<C: Content> Clone for Of<C> {
    fn clone(&self) -> Self {
        let (kernel, cancelled) = (Loose(self.kernel.0.clone()), self.cancelled.clone());
        Of { kernel, no: self.no, cancelled }
    }
}

impl<C: Carried> Of<C> {
    fn answer(&self, input: Input<C>) -> Result<(), Misuse> {
        self.answer_for(None, input)
    }

    fn answer_for(&self, why: Option<String>, input: Input<C>) -> Result<(), Misuse> {
        let kernel = self.kernel.upgrade();
        kernel.map_or(Ok(()), |kernel| kernel.answer(self, input, why))
    }

    /// An answer that fits whatever the program says.
    fn fits(&self, input: Input<C>) {
        self.answer(input).expect("it fits at any time");
    }

    fn start(self, work: impl Future<Output = Outcome<C>> + Send + 'static) {
        if let Some(kernel) = self.kernel.upgrade() {
            kernel.start(&self, Box::pin(work));
        }
    }

    fn start_thread(self, work: impl FnOnce() -> Outcome<C> + Send + 'static) {
        if let Some(kernel) = self.kernel.upgrade() {
            kernel.start_thread(&self, work);
        }
    }
}

/// `is_cancelled`, `start` and `start_thread` for work that brings nothing back.
macro_rules! works {
    ($($name:ident)+) => {$(
        impl<C: Carried> $name<C> {
            /// Whether nobody needs it any more.
            pub fn is_cancelled(&self) -> bool {
                self.of.cancelled.load(Ordering::Acquire)
            }

            /// Have a future do it. The loop polls it, and drops it when it is cancelled.
            pub fn start<F>(self, work: impl FnOnce(Self) -> F)
            where
                F: Future<Output = ()> + Send + 'static,
            {
                let of = self.of.clone();
                let work = work(self);
                of.start(async {
                    work.await;
                    End::Done(None).into()
                });
            }

            /// Have a thread do it, which looks at `is_cancelled` now and then.
            pub fn start_thread(self, work: impl FnOnce(Self) + Send + 'static) {
                self.of.clone().start_thread(move || {
                    work(self);
                    End::Done(None).into()
                });
            }
        }
    )+};
}

works!(MayCall ComposeMessages ChooseEvents WaitForModel WrapUpTurn);

/// Why the model did not answer. `temporary`: it may pass, as when the line was dropped, and a
/// kernel with [`Builder::retry`](super::Builder::retry) asks again. A fault of `std::io` becomes
/// such a one with `?`, a text one that stays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    pub why: String,
    pub temporary: bool,
}

impl Failed {
    /// Waiting may help, as when a service has too much to do.
    pub fn for_now(why: impl Into<String>) -> Self {
        Failed { why: why.into(), temporary: true }
    }
}

impl fmt::Display for Failed {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str(&self.why)
    }
}

impl Error for Failed {}

impl From<std::io::Error> for Failed {
    fn from(fault: std::io::Error) -> Self {
        let mut why = fault.to_string();
        let mut cause = fault.source();
        while let Some(one) = cause {
            why = format!("{why}: {one}");
            cause = one.source();
        }
        Failed { why, temporary: true }
    }
}

impl From<String> for Failed {
    fn from(why: String) -> Self {
        Failed { why, temporary: false }
    }
}

impl From<&str> for Failed {
    fn from(why: &str) -> Self {
        String::from(why).into()
    }
}

/// A piece of an answer.
#[derive(Clone, Debug)]
pub enum Piece<C = String> {
    Said(C),
    Called(ToolCall<C>),
}

impl From<&str> for Piece {
    fn from(said: &str) -> Self {
        Piece::Said(said.into())
    }
}

impl From<String> for Piece {
    fn from(said: String) -> Self {
        Piece::Said(said)
    }
}

impl<C> From<ToolCall<C>> for Piece<C> {
    fn from(call: ToolCall<C>) -> Self {
        Piece::Called(call)
    }
}

/// Ask the model for the next answer.
pub struct AskModel<C: Content = String> {
    pub line: Line<C>,
    /// Something was said since the last request.
    pub new_input: bool,
    /// The last message is half an answer that is to go on. With `Builder::retry` there is none:
    /// half an answer is taken back, and the request made again as it was.
    pub half_answer: bool,
    request: RequestNo,
    of: Of<C>,
}

fn answered<C: Carried>(how: Result<(), Failed>) -> Outcome<C> {
    match how {
        Ok(()) => End::Done(None).into(),
        Err(Failed { why, temporary }) => Outcome::failed(why, temporary),
    }
}

impl<C: Carried> AskModel<C> {
    /// The conversation. The end of a call in the background comes as a message with the role of
    /// the user too: it has a `sender`, a `call_id` and `how` it ended, and the user's have none.
    /// The answer to a call that failed has `how` too.
    pub fn messages(&self) -> &[Arc<Message<C>>] {
        self.line.messages()
    }

    pub fn is_cancelled(&self) -> bool {
        self.of.cancelled.load(Ordering::Acquire)
    }

    /// The next piece: a text, or a `ToolCall`, about which `MayCall` asks then. A call that
    /// cannot be, such as a second one with the same id, fails the request.
    pub fn answer(&self, piece: impl Into<Piece<C>>) {
        let request = self.request;
        let input = match piece.into() {
            Piece::Said(content) => Input::ModelSaid { request, content },
            Piece::Called(tool_call) => Input::ModelCalled { request, tool_call, decision: None },
        };
        if let (false, Some(kernel)) = (self.is_cancelled(), self.of.kernel.upgrade()) {
            let failed =
                Input::ModelFailed { request, temporary: false, instead: None, forget: false };
            kernel.piece(&self.of, input, failed);
        }
    }

    /// Have a future answer it. The loop polls it, and drops it when it is cancelled.
    pub fn start<F>(self, work: impl FnOnce(Self) -> F)
    where
        F: Future<Output = Result<(), Failed>> + Send + 'static,
    {
        let of = self.of.clone();
        let work = work(self);
        of.start(async { answered(work.await) });
    }

    /// Have a thread answer it, which looks at `is_cancelled` between two pieces.
    pub fn start_thread(self, work: impl FnOnce(Self) -> Result<(), Failed> + Send + 'static) {
        self.of.clone().start_thread(move || answered(work(self)));
    }

    /// The answer is whole. Work that was started says so by returning.
    pub fn end(self) {
        self.done(None, false);
    }

    /// The answer is whole. `instead` replaces its text; `ask_again`: ask once more.
    pub fn done(self, instead: Option<C>, ask_again: bool) {
        self.of
            .fits(Input::ModelDone { request: self.request, instead, ask_again });
    }

    /// The request failed. `instead` replaces what was said. Work that was started says so by
    /// returning a [`Failed`].
    pub fn fail(self, how: impl Into<Failed>, instead: Option<C>) {
        let Failed { why, temporary } = how.into();
        let failed =
            Input::ModelFailed { request: self.request, temporary, instead, forget: false };
        self.of
            .answer_for(Some(why), failed)
            .expect("it fits at any time");
    }

    /// The model is not asked and the turn ends.
    pub fn refuse(self) {
        self.not_asked(TurnEnd::Refused);
    }

    /// The same, and the turn goes on in a later one.
    pub fn suspend(self) {
        self.not_asked(TurnEnd::Suspended);
    }

    /// The model is not asked, for nothing is left to do: the turn ends as `Ok`.
    pub fn skip(self) {
        self.not_asked(TurnEnd::Ok);
    }

    fn not_asked(self, how: TurnEnd) {
        self.of
            .fits(Input::ModelNotAsked { request: self.request, how });
    }
}

/// The model wants to call `name`: may it, and how?
///
/// Until this is decided the answer of the model is not over: what it wrote behind the call waits,
/// and so does whatever is put meanwhile. Whoever wants to talk on while a person thinks lets the
/// call [`run`](MayCall::run) at once and asks that person inside the tool.
pub struct MayCall<C: Content = String> {
    pub id: String,
    pub name: String,
    pub args: C,
    /// What the service of the model wants back with the call.
    pub extra: Option<C>,
    how: Run<C>,
    question: QuestionNo,
    of: Of<C>,
}

impl<C: Carried> MayCall<C> {
    /// Not beside other such calls of the answer.
    pub fn ordered(mut self, ordered: bool) -> Self {
        self.how.ordered = ordered;
        self
    }

    /// The turn goes on without it.
    pub fn background(mut self, background: bool) -> Self {
        self.how.background = background;
        self
    }

    /// Whether the model hears of its end, when it runs in the background.
    pub fn notify(mut self, notify: bool) -> Self {
        self.how.notify = notify;
        self
    }

    /// The ids of earlier calls of the answer that it waits for.
    pub fn after<I: Into<String>>(mut self, ids: impl IntoIterator<Item = I>) -> Self {
        self.how.after = ids.into_iter().map(Into::into).collect();
        self
    }

    /// Another tool runs.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.how.name = name.into();
        self
    }

    /// It runs with other arguments.
    pub fn with_args(mut self, args: impl Into<C>) -> Self {
        self.how.args = args.into();
        self
    }

    /// It runs.
    ///
    /// # Panics
    /// When it is `after` a call that is not in the answer.
    pub fn run(self) {
        let decision = Decision::Run(self.how);
        let how = self
            .of
            .answer(Input::CallDecided { question: self.question, decision });
        how.unwrap_or_else(|misuse| panic!("{misuse}"));
    }

    /// It does not run, and the model reads why.
    pub fn refuse(self, why: impl Into<C>) {
        let decision = Decision::Refuse(why.into());
        self.of
            .fits(Input::CallDecided { question: self.question, decision });
    }
}

/// Run this.
pub struct CallTool<C: Content = String> {
    /// Its number while this program runs. Another program that goes on with it has another one.
    pub call: CallNo,
    /// What the model calls it. This one stays.
    pub id: String,
    pub name: String,
    pub args: C,
    of: Of<C>,
}

/// What a tool brought.
fn returned<C: Carried, E: fmt::Display>(how: Result<C, E>) -> Outcome<C> {
    match how {
        Ok(content) => End::Done(Some(content)).into(),
        Err(why) => Outcome::failed(why.to_string(), false),
    }
}

impl<C: Carried> CallTool<C> {
    pub fn is_cancelled(&self) -> bool {
        self.of.cancelled.load(Ordering::Acquire)
    }

    pub fn done(self, content: impl Into<C>) {
        self.report(content.into(), CallEnd::Ok);
    }

    pub fn fail(self, why: impl Into<C>) {
        self.report(why.into(), CallEnd::Error);
    }

    pub fn stopped(self, content: impl Into<C>) {
        self.report(content.into(), CallEnd::Stopped);
    }

    fn report(self, content: C, how: CallEnd) {
        self.of
            .fits(Input::ToolResult { call: self.call, content, how });
    }

    /// Have a future run it. The loop polls it, and drops it when it is cancelled.
    pub fn start<F, E>(self, work: impl FnOnce(Self) -> F)
    where
        F: Future<Output = Result<C, E>> + Send + 'static,
        E: fmt::Display,
    {
        let of = self.of.clone();
        let work = work(self);
        of.start(async { returned(work.await) });
    }

    /// Have a thread run it. It has five seconds to end once it `is_cancelled`; then the
    /// conversation goes on without it. What it returns after that, `Ok` or `Err`, is the result of
    /// a call that was stopped: say how far it came.
    pub fn start_thread<E: fmt::Display>(
        self,
        work: impl FnOnce(Self) -> Result<C, E> + Send + 'static,
    ) {
        self.of.clone().start_thread(move || returned(work(self)));
    }
}

/// Which of these events does the agent take in now? `at`: `Idle`, when no turn runs; `Running`,
/// when a person has spoken while calls run; `Calls`, when those of an answer are over and the
/// model is asked next; `End`, when the turn would end.
pub struct ChooseEvents<C: Content = String> {
    pub at: Boundary,
    pub events: Vec<WaitingEvent<C>>,
    ticket: TicketNo,
    of: Of<C>,
}

impl<C: Carried> ChooseEvents<C> {
    /// Those with these numbers, their `event`, in this order. The others wait on, and have no
    /// effect until they are taken.
    ///
    /// # Panics
    /// When it is asked about no such event.
    pub fn take(self, events: impl IntoIterator<Item = u64>) {
        let events = events.into_iter().collect();
        let how = self
            .of
            .answer(Input::EventsChosen { ticket: self.ticket, events });
        how.unwrap_or_else(|misuse| panic!("{misuse}"));
    }

    pub fn take_all(self) {
        let all: Vec<_> = self.events.iter().map(|one| one.event).collect();
        self.take(all);
    }
}

/// Make the messages of these events.
pub struct ComposeMessages<C: Content = String> {
    pub events: Vec<TurnEvent<C>>,
    /// The calls that went there, each of which needs a text.
    pub now_in_background: Vec<CallNo>,
    /// What a stop left unfinished.
    pub cut_requests: Vec<C>,
    /// The turn had something to do besides.
    pub busy: bool,
    background_texts: Vec<C>,
    drop_events: bool,
    also: Vec<Tag>,
    ask_anyway: bool,
    ticket: TicketNo,
    of: Of<C>,
}

impl<C: Carried> ComposeMessages<C> {
    /// One for each of `now_in_background`.
    pub fn background_texts(mut self, texts: Vec<C>) -> Self {
        self.background_texts = texts;
        self
    }

    /// The events say nothing and get no message. Then the model is asked only if the
    /// conversation owes an answer, or with `ask_anyway`.
    pub fn drop_events(mut self, ask_anyway: bool) -> Self {
        (self.drop_events, self.ask_anyway) = (true, ask_anyway);
        self
    }

    /// Events that still wait and that stand in the messages too.
    pub fn also(mut self, tags: Vec<Tag>) -> Self {
        self.also = tags;
        self
    }

    /// One message for all events, or one for each. After a misuse it still waits for a right
    /// answer.
    pub fn write(&self, messages: impl IntoIterator<Item = C>) -> Result<(), Misuse> {
        self.of.answer(Input::MessagesComposed {
            ticket: self.ticket,
            messages: messages.into_iter().collect(),
            background_texts: self.background_texts.clone(),
            drop_events: self.drop_events,
            also: self.also.clone(),
            ask_anyway: self.ask_anyway,
        })
    }
}

/// The turn is about to end so. `background`: its calls that go on.
pub struct WrapUpTurn<C: Content = String> {
    pub how: TurnEnd,
    pub background: Vec<CallNo>,
    ticket: TicketNo,
    of: Of<C>,
}

impl<C: Carried> WrapUpTurn<C> {
    /// Now it may end.
    pub fn done(self) {
        self.of.fits(Input::TurnWrappedUp(self.ticket));
    }
}

/// The service of the model does not answer, for a host that waits itself: with `Options::wait`.
/// [`Builder::retry`](super::Builder::retry) does it for you.
pub struct WaitForModel<C: Content = String> {
    request: RequestNo,
    of: Of<C>,
}

impl<C: Carried> WaitForModel<C> {
    /// Ask the model again, or with `GaveUp` end the turn.
    pub fn over(self, why: WaitEnd) {
        self.of.fits(Input::WaitOver { request: self.request, why });
    }

    /// Ask it again after so long.
    pub fn over_after(self, pause: Duration) {
        thread::spawn(move || {
            thread::sleep(pause);
            self.over(WaitEnd::Time);
        });
    }
}
