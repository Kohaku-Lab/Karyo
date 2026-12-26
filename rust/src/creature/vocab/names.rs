//! Numbers and small words.

/// The names of a small word in a session, in both directions.
pub trait Named: Sized {
    fn name(self) -> &'static str;
    fn named(name: &str) -> Option<Self>;
    /// What a word means that a later version may have written.
    const ELSE: Self;
}

macro_rules! names {
    ($($type:ident { $($one:ident = $name:literal),+ $(,)? } else $other:ident)+) => { $(
        impl $crate::creature::vocab::Named for $type {
            const ELSE: Self = $type::$other;
            fn name(self) -> &'static str {
                match self { $($type::$one => $name),+ }
            }

            fn named(name: &str) -> Option<Self> {
                match name { $($name => Some($type::$one),)+ _ => None }
            }
        }

        impl std::fmt::Display for $type {
            fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                to.write_str($crate::creature::vocab::Named::name(*self))
            }
        }
    )+ };
}
pub(crate) use names;

names! {
    EventKind { Person = "person", Drive = "drive", Startup = "startup", Other = "other" } else Other
    When { Shared = "shared", OwnTurn = "own_turn", NoWake = "no_wake", First = "first" } else Shared
    CallEnd {
        Ok = "ok", Error = "error", Refused = "refused", Stopped = "stopped",
        IgnoredStop = "ignored_stop", Lost = "lost",
    } else Error
    TurnEnd {
        Ok = "ok", Stopped = "stopped", Failed = "failed", Refused = "refused", Suspended = "suspended",
        Dropped = "dropped",
    } else Failed
    Boundary { Idle = "idle", Running = "running", Calls = "calls", End = "end" } else Calls
    WaitEnd { Time = "time", Person = "person", NewModel = "new_model", GaveUp = "gave_up" } else Time
}

/// Number of an event, given by whoever sends it.
pub type Tag = u64;
/// Number of a call while the program runs; the kernel counts. After a restart the same call has
/// another one: what stays is the id that the model gave it.
pub type CallNo = u64;
/// Number of a request to the model; the kernel counts.
pub type RequestNo = u64;
/// Number of a question whether a call may run; the kernel counts.
pub type QuestionNo = u64;
/// Number of a `ComposeMessages` or a `WrapUpTurn`; the kernel counts.
pub type TicketNo = u64;
/// Number of a row of a session.
pub type RowNo = u64;

/// Who an event comes from, as far as the order of turns depends on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventKind {
    /// It moves long calls to the background, so that nobody has to wait for them.
    Person,
    /// Standing work; a stop drops what of it waits.
    Drive,
    /// The first turn of an agent, which nothing joins.
    Startup,
    /// A timer, a channel, another agent.
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum When {
    /// In the running turn, or in the next with others.
    Shared,
    /// In a turn of its own.
    OwnTurn,
    /// Along with the next turn; it opens none.
    NoWake,
    /// In a turn of its own, before everything that waits.
    First,
}

/// How a call ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CallEnd {
    Ok,
    Error,
    Refused,
    Stopped,
    /// It was told to stop and does not. Nobody waits any longer.
    IgnoredStop,
    /// Nobody knows how: the program ended while it ran, or the conversation comes back to it
    /// later. Only the core says so.
    Lost,
}

/// How a turn ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TurnEnd {
    Ok,
    Stopped,
    Failed,
    /// The host did not let the model be asked.
    Refused,
    /// It goes on in a later turn.
    Suspended,
    /// No turn ever took the event.
    Dropped,
}

/// For what or whom a turn is stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StopFor {
    /// What the turn worked on is over.
    Nothing,
    /// The turn makes way for what waits; the model hears which requests it left.
    Waiting,
    /// The same for one event. The turn goes on until that event is there.
    Event(Tag),
    /// Nobody waits for the result. What others said to the turn is answered in the next one.
    NotNeeded,
}

/// Where a turn may take in what waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Boundary {
    /// No turn runs; what is chosen opens one.
    Idle,
    /// A person has spoken while calls run. When something is chosen, these go on in the
    /// background, and the model is asked at once.
    Running,
    /// The calls of an answer are over, and the model is asked next.
    Calls,
    /// The model has nothing left to do, and the turn ends unless something is chosen.
    End,
}

/// What ended the wait for a service.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WaitEnd {
    Time,
    Person,
    /// Another model answers from now on.
    NewModel,
    GaveUp,
}

/// Something under way in the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Work {
    Ask(RequestNo),
    Wait(RequestNo),
    Call(CallNo),
    May(QuestionNo),
}

/// A call as the model wrote it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolCall<C> {
    pub id: String,
    pub name: String,
    pub args: C,
    /// What the service of the model wants back with it, such as a signature.
    pub extra: Option<C>,
}

impl<C> ToolCall<C> {
    pub fn new(id: impl Into<String>, name: impl Into<String>, args: C) -> Self {
        ToolCall { id: id.into(), name: name.into(), args, extra: None }
    }
}

/// A call as it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run<C> {
    pub name: String,
    pub args: C,
    /// It does not run beside other such calls of the same answer.
    pub ordered: bool,
    /// The turn does not wait for it.
    pub background: bool,
    /// Its end is told to the model when it ran in the background.
    pub notify: bool,
    /// The ids of earlier calls of the same answer that it waits for, `ordered` or not.
    pub after: Vec<String>,
}

impl<C> Run<C> {
    /// It runs beside others, the turn waits for it, and the model hears of its end.
    pub fn new(name: impl Into<String>, args: C) -> Self {
        Run {
            name: name.into(),
            args,
            ordered: false,
            background: false,
            notify: true,
            after: Vec::new(),
        }
    }
}

/// What becomes of a call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision<C> {
    Run(Run<C>),
    /// It does not run, and the model reads why.
    Refuse(C),
}
