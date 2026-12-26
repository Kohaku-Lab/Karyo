//! The stepped part of a host: which wants are open, who has them, and what follows when one is
//! answered, ends, is cancelled or never ends. The loops of all languages stand on it.
//!
//! It has no clock and starts nothing. A [`Core`] is lent to it with every call; what the program
//! then has to do comes out of [`Host::next`], one [`Act`] after the other.

mod open;
mod retry;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::time::Duration;

use crate::creature::conversation::Line;
use crate::creature::core::{Core, Misuse};
use crate::creature::protocol::{Input, Notice, Want};
use crate::creature::vocab::{
    CallEnd, CallNo, Content, Decision, RequestNo, RowNo, TurnEnd, WaitEnd, Work,
};
use open::{Key, Open};
pub use retry::Retry;
use retry::Tries;

/// Until a refused commit is tried again: at first, and at most.
pub const FIRST_PAUSE: Duration = Duration::from_secs(1);
pub const LONGEST_PAUSE: Duration = Duration::from_secs(30);
/// So long work that was told to stop has to end, unless the program says otherwise.
pub const PATIENCE: Duration = Duration::from_secs(5);

/// Number of a want that was given out; the host counts. 0 is one that nobody has to answer.
pub type WantNo = u64;
/// Number of a time to wait; the host counts.
pub type TimerNo = u64;

/// One thing that the program does for the host. They are done in their order.
#[derive(Clone, Debug)]
pub enum Act<C> {
    /// It goes to whoever loops over the wants, behind those before it. Shortly before he gets
    /// it, `taken` says whether anybody still wants it. `line`: the conversation for `AskModel`.
    Give {
        no: WantNo,
        want: Want<C>,
        line: Option<Line<C>>,
    },
    /// Nobody needs this want any more: tell its work to end.
    Cancel(WantNo),
    /// Put the rows up to this one on disk, then `committed` or `not_committed`.
    Commit(RowNo),
    /// The disk has refused them. `again`: call `woke` with this number after so long, and it is
    /// tried once more; None when it goes on without.
    CommitRefused {
        up_to: RowNo,
        again: Option<(TimerNo, Duration)>,
    },
    /// A request to the model has failed, and `why`. `again`: call `woke` with this number after
    /// so long, and it is made once more; None when the turn fails, or when the program waits
    /// itself.
    RequestFailed {
        why: String,
        again: Option<(TimerNo, Duration)>,
    },
    /// The turn has ended. It goes to whoever loops over the wants, as `Give` does. `why`: what it
    /// failed of, or why the model was not asked.
    TurnOver {
        how: TurnEnd,
        why: Option<String>,
    },
    /// Call `woke` with this number after so long, if it still `needs` it then.
    Wake {
        timer: TimerNo,
        after: Duration,
    },
    Tell(Notice),
    /// Whether nothing runs any more, each time that this changes.
    Quiet(bool),
}

/// How the work that a want was started with has ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End<C> {
    /// It returned, a tool with its result.
    Done(Option<C>),
    /// `temporary`: waiting may help.
    Failed {
        why: C,
        temporary: bool,
    },
    Cancelled,
}

/// What the model reads where work has nothing to say itself.
#[derive(Clone, Debug)]
pub struct Words<C> {
    /// It was told to stop, and nobody waits any longer.
    pub ignored_stop: C,
    /// Whoever was to decide about a call has ended without a word.
    pub undecided: C,
    /// A tool returned nothing.
    pub nothing: C,
}

impl Words<String> {
    pub fn plain() -> Self {
        Words {
            ignored_stop: "[told to stop, and still running]".into(),
            undecided: "nobody said whether it may run".into(),
            nothing: String::new(),
        }
    }

    pub fn map<C>(self, one: impl Fn(String) -> C) -> Words<C> {
        Words {
            ignored_stop: one(self.ignored_stop),
            undecided: one(self.undecided),
            nothing: one(self.nothing),
        }
    }
}

/// What is still to be carried out, in its order.
enum Left<C> {
    Want(Want<C>, Option<Line<C>>),
    Refused(RowNo),
    Skip,
    /// A request has failed, and nobody waits for the model.
    Failed(String),
}

enum Waits {
    /// For the end of a call that was told to stop.
    Patience(WantNo),
    Commit,
    /// To ask the model again.
    Model(RequestNo),
}

pub struct Host<C: Content> {
    words: Words<C>,
    skips_commits: bool,
    /// None: the program waits for the model itself, or nobody does.
    tries: Option<Tries>,
    /// What the last request failed of.
    why: Option<String>,
    open: Vec<Open>,
    /// Whose work has begun and not ended, also of wants that nobody needs any more. One that was
    /// started twice is here twice.
    runs: Vec<WantNo>,
    left: VecDeque<Left<C>>,
    acts: VecDeque<Act<C>>,
    timers: Vec<(TimerNo, Waits)>,
    commits: bool,
    pause: Duration,
    was_quiet: Option<bool>,
    last_want: WantNo,
    last_timer: TimerNo,
    is_over: bool,
}

impl<C: Content> Host<C> {
    /// `skips_commits`: after a refused commit it goes on without the disk by itself.
    pub fn new(words: Words<C>, skips_commits: bool) -> Self {
        Host {
            words,
            skips_commits,
            tries: None,
            why: None,
            open: Vec::new(),
            runs: Vec::new(),
            left: VecDeque::new(),
            acts: VecDeque::new(),
            timers: Vec::new(),
            commits: false,
            pause: FIRST_PAUSE,
            was_quiet: None,
            last_want: 0,
            last_timer: 0,
            is_over: false,
        }
    }

    /// Ask the model again by itself when waiting may help. The core needs the option `wait` then.
    pub fn with_retry(mut self, retry: Option<Retry>) -> Self {
        self.tries = retry.map(Tries::new);
        self
    }

    // What happens.

    /// Go on by itself with what was not done when the program ended.
    pub fn start(&mut self, core: &mut Core<C>) {
        let wants = core.start();
        self.wanted(core, wants);
    }

    /// These things happened, all in one moment. After a misuse what stood before it holds.
    pub fn step(&mut self, core: &mut Core<C>, all: Vec<Input<C>>) -> Result<(), Misuse> {
        if self.is_over {
            return Ok(());
        }
        let (wants, how) = match core.step_all(all) {
            Ok(wants) => (wants, Ok(())),
            Err((misuse, wants)) => (wants, Err(misuse)),
        };
        self.wanted(core, wants);
        how
    }

    /// The answer to a want. False when it has one, or needs none any more: then nothing
    /// happens. After a misuse it still waits for a right one.
    pub fn answer(
        &mut self,
        core: &mut Core<C>,
        no: WantNo,
        mut input: Input<C>,
    ) -> Result<bool, Misuse> {
        let Some(at) = self.place(no) else {
            return Ok(false);
        };
        let one = self.open.remove(at);
        let failed = self.looks_at(&mut input);
        let before = self.left.len();
        let how = self.step(core, vec![input]);
        if how.is_err() {
            self.open.insert(at, one);
        } else if let Some(is_temporary) = failed {
            self.has_failed(is_temporary, before);
        }
        how.map(|()| true)
    }

    /// Say this before the answer or the end of an `AskModel` that has failed or is refused.
    pub fn because(&mut self, no: WantNo, why: impl Into<String>) {
        let is_ask = |at: usize| matches!(self.open[at].key, Key::Work(Work::Ask(_)));
        if self.place(no).is_some_and(is_ask) {
            self.why = Some(why.into());
        }
    }

    /// Whether a call that has not ended was told to stop. Of the others `Core::open_calls` says
    /// that they go on.
    pub fn stops(&self, call: CallNo) -> bool {
        let at = self.at(Key::Work(Work::Call(call)));
        at.is_some_and(|at| self.open[at].is_cancelled)
    }

    /// Whether there ever was a want with this number.
    pub fn knows(&self, no: WantNo) -> bool {
        (1..=self.last_want).contains(&no)
    }

    /// Somebody gets this want now. False when nobody needs it any more: pass it over.
    pub fn taken(&mut self, no: WantNo) -> bool {
        if no == 0 {
            return !self.is_over;
        }
        match self.place(no).map(|at| &mut self.open[at]) {
            Some(one) if !one.is_cancelled => {
                one.is_given = true;
                true
            }
            _ => false,
        }
    }

    /// Work for this want has begun, and `ended` will say how it ends. What begins although the
    /// want was cancelled is told to end by whoever began it. `patience`: so long it is waited
    /// for after that.
    pub fn started(&mut self, no: WantNo, patience: Duration) {
        if self.is_over {
            return;
        }
        self.runs.push(no);
        if let Some(at) = self.place(no) {
            let one = &mut self.open[at];
            (one.is_given, one.runs, one.patience) = (true, true, patience);
            if one.is_cancelled {
                self.waits_for(no, patience);
            }
        }
    }

    /// The work of this want has ended, and the want with it, if nobody has answered it before.
    /// Returns whether that was so.
    pub fn ended(&mut self, core: &mut Core<C>, no: WantNo, how: End<C>) -> bool {
        if let Some(at) = self.runs.iter().position(|one| *one == no) {
            self.runs.swap_remove(at);
        }
        let Some(at) = self.place(no) else {
            return false;
        };
        self.open[at].runs = false;
        if matches!(how, End::Cancelled) {
            self.because(no, "its work was stopped");
        }
        let Some(input) = self.means(core, &self.open[at], how) else {
            return true;
        };
        // What the host says itself fits.
        let _ = self.answer(core, no, input);
        true
    }

    /// The time of an `Act::Wake` is over.
    pub fn woke(&mut self, core: &mut Core<C>, timer: TimerNo) {
        let Some(at) = self.timers.iter().position(|(no, _)| *no == timer) else {
            return;
        };
        match self.timers.remove(at).1 {
            Waits::Commit => self.commit_again(core),
            Waits::Model(request) => {
                self.says(core, Input::WaitOver { request, why: WaitEnd::Time });
            }
            Waits::Patience(no) => {
                let Some(Open { key: Key::Work(Work::Call(call)), runs: true, .. }) =
                    self.place(no).map(|at| &self.open[at])
                else {
                    return;
                };
                let (call, content) = (*call, self.words.ignored_stop.clone());
                let input = Input::ToolResult { call, content, how: CallEnd::IgnoredStop };
                let _ = self.answer(core, no, input);
            }
        }
    }

    /// Whether anything would come of `woke`.
    pub fn needs(&self, timer: TimerNo) -> bool {
        let waits = self.timers.iter().find(|(no, _)| *no == timer);
        waits.is_some_and(|(_, what)| match what {
            Waits::Commit | Waits::Model(_) => true,
            Waits::Patience(no) => self.place(*no).is_some_and(|at| self.open[at].runs),
        })
    }

    pub fn committed(&mut self, core: &mut Core<C>, up_to: RowNo) {
        (self.commits, self.pause) = (false, FIRST_PAUSE);
        self.says(core, Input::RowsCommitted(up_to));
    }

    /// The disk refused. It is tried again after a pause, which doubles each time.
    pub fn not_committed(&mut self, core: &mut Core<C>, up_to: RowNo) {
        self.commits = false;
        if self.is_over {
            return;
        }
        self.says(core, Input::RowsNotCommitted(up_to));
        self.left.push_back(Left::Refused(up_to));
        if self.skips_commits {
            self.left.push_back(Left::Skip);
        }
    }

    /// Try now to put on disk what it has refused.
    pub fn commit_again(&mut self, core: &mut Core<C>) {
        self.waits_no_more();
        self.says(core, Input::CommitAgain);
    }

    /// Go on although some rows are not on disk.
    pub fn skip_commit(&mut self, core: &mut Core<C>) {
        self.waits_no_more();
        self.says(core, Input::SkipCommit);
    }

    /// The program ends: nothing comes in or out any more.
    pub fn kill(&mut self) {
        self.is_over = true;
        self.open.clear();
        self.runs.clear();
        self.left.clear();
        self.acts.clear();
        self.timers.clear();
    }

    // What is to be done.

    /// The next thing for the program to do; None when there is nothing left for now.
    pub fn next(&mut self, core: &mut Core<C>) -> Option<Act<C>> {
        loop {
            if let Some(act) = self.acts.pop_front() {
                return Some(act);
            }
            match self.left.pop_front() {
                Some(one) => self.carry(core, one),
                None => {
                    if !core.in_turn() {
                        self.no_ticket();
                    }
                    let is_quiet = self.is_quiet(core);
                    if self.was_quiet.replace(is_quiet) != Some(is_quiet) {
                        self.acts.push_back(Act::Quiet(is_quiet));
                    }
                    if self.acts.is_empty() {
                        return None;
                    }
                }
            }
        }
    }

    /// Whether rows are being written.
    pub fn commits(&self) -> bool {
        self.commits
    }

    /// Whether nothing runs any more: no turn, no work, and no call in the background.
    pub fn is_quiet(&self, core: &Core<C>) -> bool {
        self.is_over
            || self.open.is_empty()
                && self.runs.is_empty()
                && !self.commits
                && !core.in_turn()
                && core.open_calls().is_empty()
    }

    // Inside.

    fn place(&self, no: WantNo) -> Option<usize> {
        self.open.iter().position(|one| one.no == no)
    }

    fn at(&self, key: Key) -> Option<usize> {
        self.open.iter().position(|one| one.key == key)
    }

    fn says(&mut self, core: &mut Core<C>, input: Input<C>) {
        // What the host says itself fits.
        let _ = self.step(core, vec![input]);
    }

    /// What a step wants comes behind what the steps before it wanted.
    fn wanted(&mut self, core: &Core<C>, wants: Vec<Want<C>>) {
        self.left.extend(wants.into_iter().map(|want| {
            let line = matches!(want, Want::AskModel { .. }).then(|| core.line().clone());
            Left::Want(want, line)
        }));
    }

    fn carry(&mut self, core: &mut Core<C>, one: Left<C>) {
        let (want, line) = match one {
            Left::Want(want, line) => (want, line),
            Left::Skip => return self.skip_commit(core),
            Left::Failed(why) => {
                return self.acts.push_back(Act::RequestFailed { why, again: None });
            }
            Left::Refused(up_to) => {
                self.waits_no_more();
                let again = (!self.skips_commits).then(|| {
                    let after = self.pause;
                    self.pause = LONGEST_PAUSE.min(after * 2);
                    (self.timer(Waits::Commit), after)
                });
                return self.acts.push_back(Act::CommitRefused { up_to, again });
            }
        };
        let key = match &want {
            Want::AskModel { request, .. } => Key::Work(Work::Ask(*request)),
            Want::WaitForModel(request) if self.tries.is_some() => {
                return self.waits_for_model(core, *request);
            }
            Want::WaitForModel(request) => Key::Work(Work::Wait(*request)),
            Want::MayCall { question, .. } => Key::Work(Work::May(*question)),
            Want::CallTool { call, .. } => Key::Work(Work::Call(*call)),
            Want::ComposeMessages { ticket, .. } | Want::ChooseEvents { ticket, .. } => {
                Key::Ticket(*ticket)
            }
            Want::WrapUpTurn { ticket, .. } => Key::End(*ticket),
            Want::Cancel(work) => return self.cancel(core, *work),
            Want::CommitRows(up_to) => {
                self.commits = true;
                return self.acts.push_back(Act::Commit(*up_to));
            }
            Want::Tell(Notice::TurnOver(how)) => {
                self.no_ticket();
                let has_failed = !matches!(how, TurnEnd::Ok | TurnEnd::Stopped);
                let why = self.why.take().filter(|_| has_failed);
                return self.acts.push_back(Act::TurnOver { how: *how, why });
            }
            Want::Tell(notice) => {
                if *notice == Notice::TurnBegan {
                    self.no_ticket();
                    self.is_answered();
                }
                return self.acts.push_back(Act::Tell(notice.clone()));
            }
        };
        if matches!(key, Key::Ticket(_) | Key::End(_)) {
            self.no_ticket();
        }
        self.last_want += 1;
        self.open.push(Open::new(self.last_want, key));
        self.acts
            .push_back(Act::Give { no: self.last_want, want, line });
    }

    fn cancel(&mut self, core: &mut Core<C>, work: Work) {
        if let Work::Wait(request) = work {
            self.timers
                .retain(|(_, one)| !matches!(one, Waits::Model(of) if *of == request));
        }
        let Some(at) = self.at(Key::Work(work)) else {
            return;
        };
        let Work::Call(call) = work else {
            let one = self.open.remove(at);
            return self.acts.push_back(Act::Cancel(one.no));
        };
        // A call is open until its end is reported.
        let one = &mut self.open[at];
        one.is_cancelled = true;
        let (no, patience) = (one.no, one.patience);
        let (runs, is_given) = (one.runs, one.is_given);
        self.acts.push_back(Act::Cancel(no));
        if runs {
            self.waits_for(no, patience);
        } else if !is_given {
            let content = core.texts().stopped_text.clone();
            let input = Input::ToolResult { call, content, how: CallEnd::Stopped };
            let _ = self.answer(core, no, input);
        }
    }

    /// The core has gone on without an answer to its last question.
    fn no_ticket(&mut self) {
        let acts = &mut self.acts;
        self.open.retain(|one| {
            let stays = matches!(one.key, Key::Work(_));
            if !stays {
                acts.push_back(Act::Cancel(one.no));
            }
            stays
        });
    }

    /// What the end of work says to the core; None when the core waits on.
    fn means(&self, core: &Core<C>, of: &Open, how: End<C>) -> Option<Input<C>> {
        let words = &self.words;
        Some(match of.key {
            Key::Work(Work::Ask(request)) => match how {
                End::Done(_) => Input::ModelDone { request, instead: None, ask_again: false },
                how => {
                    let temporary = matches!(how, End::Failed { temporary: true, .. });
                    Input::ModelFailed { request, temporary, instead: None, forget: false }
                }
            },
            Key::Work(Work::May(question)) => {
                let why = match how {
                    End::Failed { why, .. } => why,
                    _ => words.undecided.clone(),
                };
                Input::CallDecided { question, decision: Decision::Refuse(why) }
            }
            Key::Work(Work::Call(call)) => {
                let halfway = || core.texts().halfway_text.clone();
                // What a tool still says after it was told to stop is how far it came.
                let (content, how) = match how {
                    End::Cancelled => (halfway(), CallEnd::Stopped),
                    End::Done(result) if of.is_cancelled => {
                        (result.unwrap_or_else(halfway), CallEnd::Stopped)
                    }
                    End::Failed { why, .. } if of.is_cancelled => (why, CallEnd::Stopped),
                    End::Done(result) => {
                        (result.unwrap_or_else(|| words.nothing.clone()), CallEnd::Ok)
                    }
                    End::Failed { why, .. } => (why, CallEnd::Error),
                };
                Input::ToolResult { call, content, how }
            }
            Key::Work(Work::Wait(request)) => {
                let why = match how {
                    End::Done(_) => WaitEnd::Time,
                    End::Failed { .. } => WaitEnd::GaveUp,
                    End::Cancelled => return None,
                };
                Input::WaitOver { request, why }
            }
            Key::End(ticket) => Input::TurnWrappedUp(ticket),
            Key::Ticket(_) => return None,
        })
    }

    fn waits_for(&mut self, no: WantNo, patience: Duration) {
        let timer = self.timer(Waits::Patience(no));
        self.acts.push_back(Act::Wake { timer, after: patience });
    }

    fn waits_no_more(&mut self) {
        self.timers.retain(|(_, one)| !matches!(one, Waits::Commit));
    }

    fn timer(&mut self, what: Waits) -> TimerNo {
        self.last_timer += 1;
        self.timers.push((self.last_timer, what));
        self.last_timer
    }
}
