//! What a kernel does for its host: threads, futures, and telling whoever waits.

use std::any::Any;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::future::Future;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Wake, Waker};
use std::thread;
use std::time::Duration;

use super::later::Promise;
use super::want::{self, Of, Want};
use super::{Carried, Kernel, Loose, News};
use crate::creature::core::{Core, Misuse};
use crate::creature::host::{Act, End, Host, TimerNo, WantNo, PATIENCE};
use crate::creature::protocol::{Input, Notice, Recorder, Row};
use crate::creature::session::{Session, Writer};
use crate::creature::storage::StorageError;
use crate::creature::vocab::{Content, RowNo, Tag, TurnEnd};

pub(super) type OnNews = Box<dyn Fn(&News) + Send + Sync>;
/// None once the kernel was closed: the name is free then.
pub(super) type Shared = Arc<Mutex<Option<Writer>>>;
type Task<C> = Pin<Box<dyn Future<Output = Outcome<C>> + Send>>;

/// How the work of a want has ended. `why`: what it failed of.
pub(super) struct Outcome<C> {
    pub end: End<C>,
    pub why: Option<String>,
}

impl<C> From<End<C>> for Outcome<C> {
    fn from(end: End<C>) -> Self {
        Outcome { end, why: None }
    }
}

impl<C: From<String>> Outcome<C> {
    /// `temporary`: waiting may help.
    pub fn failed(why: String, temporary: bool) -> Self {
        let end = End::Failed { why: why.clone().into(), temporary };
        Outcome { end, why: Some(why) }
    }
}

/// A want that somebody may still answer.
struct Held<C> {
    cancelled: Arc<AtomicBool>,
    /// See `Want::what`.
    what: Option<String>,
    /// The future that it was started with; the inner one is None while it is polled.
    task: Option<(Option<Task<C>>, Arc<Alarm>)>,
}

/// Wakes the loop, and says which future is to be polled.
struct Alarm {
    rings: AtomicBool,
    readers: Arc<Readers>,
}

impl Wake for Alarm {
    fn wake(self: Arc<Self>) {
        self.rings.store(true, Ordering::Release);
        self.readers.wake();
    }
}

#[derive(Default)]
pub(super) struct Readers(Mutex<Vec<Waker>>);

impl Readers {
    fn wake(&self) {
        let all = std::mem::take(&mut *locked(&self.0));
        all.into_iter().for_each(Waker::wake);
    }

    fn join(&self, one: &Waker) {
        let mut all = locked(&self.0);
        if !all.iter().any(|other| other.will_wake(one)) {
            all.push(one.clone());
        }
    }
}

pub(super) fn locked<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The writer of a kernel, which gives it back when it is closed.
pub(super) struct Writes(pub Shared);

impl<C: Content> Recorder<C> for Writes {
    fn row(&mut self, row: Row<'_, C>) -> RowNo {
        locked(&self.0).as_mut().map_or(0, |writer| writer.row(row))
    }
}

/// What calls something of the program, and so is done without the lock, in this order.
enum Deed<C> {
    Settle(Promise<TurnEnd>, TurnEnd),
    /// Promises that nobody keeps say that the turn is suspended.
    Leave(HashMap<Tag, Promise<TurnEnd>>),
    Quiet(Vec<Promise<()>>),
    Tell(News),
    Drop(Vec<Task<C>>),
}

pub(super) struct State<C: Content> {
    pub core: Core<C>,
    pub host: Host<C>,
    wants: VecDeque<Want<C>>,
    held: BTreeMap<WantNo, Held<C>>,
    pub turns: HashMap<Tag, Promise<TurnEnd>>,
    pub waits_for_quiet: Vec<Promise<()>>,
    pub is_quiet: bool,
    pub is_over: bool,
    pub last_tag: Tag,
    pub commit_error: Option<StorageError>,
    deeds: VecDeque<Deed<C>>,
    /// A thread does the deeds; it does those that come meanwhile too.
    pub is_telling: bool,
}

pub(super) struct Inside<C: Content> {
    pub state: Mutex<State<C>>,
    pub readers: Arc<Readers>,
    pub session: Option<Session>,
    pub writer: Shared,
    pub on_news: Option<OnNews>,
}

impl<C: Carried> State<C> {
    pub fn new(core: Core<C>, host: Host<C>) -> Self {
        State {
            core,
            host,
            wants: VecDeque::new(),
            held: BTreeMap::new(),
            turns: HashMap::new(),
            waits_for_quiet: Vec::new(),
            is_quiet: true,
            is_over: false,
            last_tag: 0,
            commit_error: None,
            deeds: VecDeque::new(),
            is_telling: false,
        }
    }

    pub fn kill(&mut self) {
        self.is_over = true;
        self.host.kill();
        self.wants.clear();
        let mut tasks = Vec::new();
        for (_, one) in std::mem::take(&mut self.held) {
            one.cancelled.store(true, Ordering::Release);
            tasks.extend(one.task.and_then(|(task, _)| task));
        }
        self.deeds.push_back(Deed::Drop(tasks));
        self.deeds
            .push_back(Deed::Leave(std::mem::take(&mut self.turns)));
    }

    /// A want has its answer. Work that goes on all the same is still polled.
    fn is_answered(&mut self, no: WantNo) {
        if self.held.get(&no).is_some_and(|one| one.task.is_none()) {
            self.held.remove(&no);
        }
    }

    /// Nobody needs it any more. A future is dropped, and has ended with that.
    fn cancel(&mut self, no: WantNo) {
        let Some(one) = self.held.get_mut(&no) else {
            return;
        };
        one.cancelled.store(true, Ordering::Release);
        // Whoever polls it now drops it then.
        if let Some((None, _)) = one.task {
            return;
        }
        let one = self.held.remove(&no);
        if let Some((Some(task), _)) = one.and_then(|one| one.task) {
            self.drops(no, task);
        }
    }

    fn drops(&mut self, no: WantNo, task: Task<C>) {
        self.deeds.push_back(Deed::Drop(vec![task]));
        self.host.ended(&mut self.core, no, End::Cancelled);
    }

    /// The work of a want has ended. A fault is told, unless the want was answered or cancelled:
    /// what a tool says then is how far it came.
    fn is_done(&mut self, no: WantNo, outcome: Outcome<C>) {
        let held = self.held.remove(&no);
        let Outcome { end, why } = outcome;
        let has_failed = matches!(end, End::Failed { .. });
        if let Some(why) = &why {
            self.host.because(no, why.clone());
        }
        let was_open = self.host.ended(&mut self.core, no, end);
        let was_wanted = |one: &Held<C>| !one.cancelled.load(Ordering::Acquire);
        let what = held.filter(was_wanted).and_then(|one| one.what);
        if let (true, Some(what)) = (has_failed && was_open, what) {
            let why = why.unwrap_or_default();
            self.deeds
                .push_back(Deed::Tell(News::WorkFailed { what, why }));
        }
    }
}

impl<C: Carried> Kernel<C> {
    /// Change something, and do what the host says then.
    pub(super) fn within<T>(&self, work: impl FnOnce(&mut State<C>) -> T) -> T {
        let mut state = locked(&self.0.state);
        let result = work(&mut state);
        loop {
            let State { core, host, .. } = &mut *state;
            let Some(act) = host.next(core) else {
                break;
            };
            self.carry(&mut state, act);
        }
        self.tell(state);
        self.0.readers.wake();
        result
    }

    fn carry(&self, state: &mut State<C>, act: Act<C>) {
        match act {
            Act::Give { no, want, line } => {
                let cancelled = Arc::<AtomicBool>::default();
                let of = Of { kernel: self.loose(), no, cancelled: cancelled.clone() };
                let Some(want) = want::given(of, want, line) else {
                    return;
                };
                if no != 0 {
                    let held = Held { cancelled, what: want.what(), task: None };
                    state.held.insert(no, held);
                }
                state.wants.push_back(want);
            }
            Act::Cancel(no) => state.cancel(no),
            Act::Commit(up_to) => {
                let kernel = self.clone();
                thread::spawn(move || kernel.commit(up_to));
            }
            Act::CommitRefused { up_to, again } => {
                if let Some(why) = state.commit_error.clone() {
                    state
                        .deeds
                        .push_back(Deed::Tell(News::CommitRefused { up_to, why }));
                }
                if let Some((timer, after)) = again {
                    self.wakes(timer, after);
                }
            }
            Act::RequestFailed { why, again } => {
                if let Some((timer, after)) = again {
                    self.wakes(timer, after);
                }
                let again = again.map(|(_, after)| after);
                state
                    .deeds
                    .push_back(Deed::Tell(News::RequestFailed { why, again }));
            }
            Act::TurnOver { how, why } => {
                state
                    .wants
                    .push_back(Want::TurnOver(want::TurnOver { how, why }));
            }
            // The work may have ended with the cancelling already.
            Act::Wake { timer, after } if state.host.needs(timer) => self.wakes(timer, after),
            Act::Wake { .. } => {}
            Act::Tell(notice) => {
                if let Notice::EventSettled { tag, how } = &notice {
                    if let Some(promise) = state.turns.remove(tag) {
                        state.deeds.push_back(Deed::Settle(promise, *how));
                    }
                }
                state.deeds.push_back(Deed::Tell(News::Notice(notice)));
            }
            Act::Quiet(is_quiet) => {
                state.is_quiet = is_quiet;
                if is_quiet {
                    let all = std::mem::take(&mut state.waits_for_quiet);
                    state.deeds.push_back(Deed::Quiet(all));
                }
            }
        }
    }

    /// Do the deeds, one thread at a time.
    fn tell<'a>(&'a self, mut state: MutexGuard<'a, State<C>>) {
        if state.is_telling {
            return;
        }
        state.is_telling = true;
        while let Some(deed) = state.deeds.pop_front() {
            drop(state);
            let how = catch_unwind(AssertUnwindSafe(|| self.does(deed)));
            state = locked(&self.0.state);
            if let Err(fault) = how {
                state.is_telling = false;
                drop(state);
                resume_unwind(fault);
            }
        }
        state.is_telling = false;
    }

    fn does(&self, deed: Deed<C>) {
        match deed {
            Deed::Settle(promise, how) => promise.keep(how),
            Deed::Leave(promises) => drop(promises),
            Deed::Quiet(all) => all.into_iter().for_each(|one| one.keep(())),
            Deed::Drop(tasks) => drop(tasks),
            Deed::Tell(news) => match &self.0.on_news {
                Some(on_news) => on_news(&news),
                None if matches!(news, News::Notice(_)) => {}
                None => eprintln!("karyo: {news}"),
            },
        }
    }

    fn loose(&self) -> Loose<C> {
        Loose(Arc::downgrade(&self.0))
    }

    fn wakes(&self, timer: TimerNo, after: Duration) {
        let kernel = self.loose();
        thread::spawn(move || {
            thread::sleep(after);
            if let Some(kernel) = kernel.upgrade() {
                kernel.within(|state| state.host.woke(&mut state.core, timer));
            }
        });
    }

    fn commit(&self, up_to: RowNo) {
        let Some(session) = &self.0.session else {
            return;
        };
        let how = session.commit(up_to);
        self.within(|state| match how {
            Ok(on_disk) => {
                state.commit_error = None;
                state.host.committed(&mut state.core, on_disk);
            }
            Err(why) => {
                state.commit_error = Some(why);
                state.host.not_committed(&mut state.core, up_to);
            }
        });
    }

    // What the loop does.

    pub(super) fn poll_next(&self, context: &mut Context<'_>) -> Poll<Option<Want<C>>> {
        self.0.readers.join(context.waker());
        loop {
            {
                let mut state = locked(&self.0.state);
                while let Some(want) = state.wants.pop_front() {
                    if state.host.taken(want.no()) {
                        return Poll::Ready(Some(want));
                    }
                }
                if state.is_over {
                    return Poll::Ready(None);
                }
            }
            if !self.poll_one() {
                return Poll::Pending;
            }
        }
    }

    /// Poll the first future that has something to do.
    fn poll_one(&self) -> bool {
        let mut state = locked(&self.0.state);
        let found = state.held.iter_mut().find_map(|(no, one)| {
            let (task, alarm) = one.task.as_mut()?;
            let rings = task.is_some() && alarm.rings.swap(false, Ordering::Acquire);
            rings.then(|| Some((*no, task.take()?, alarm.clone())))?
        });
        drop(state);
        let Some((no, mut task, alarm)) = found else {
            return false;
        };
        let polled = task.as_mut().poll(&mut Context::from_waker(&alarm.into()));
        self.within(|state| match polled {
            Poll::Ready(outcome) => state.is_done(no, outcome),
            Poll::Pending => match state.held.get_mut(&no) {
                Some(Held { cancelled, task: Some((place, _)), .. })
                    if !cancelled.load(Ordering::Acquire) =>
                {
                    *place = Some(task);
                }
                _ => {
                    state.held.remove(&no);
                    state.drops(no, task);
                }
            },
        });
        true
    }

    // What the wants use.

    /// `why`: what the model failed of.
    pub(super) fn answer(
        &self,
        of: &Of<C>,
        input: Input<C>,
        why: Option<String>,
    ) -> Result<(), Misuse> {
        self.within(|state| {
            if let Some(why) = why {
                state.host.because(of.no, why);
            }
            if state.host.answer(&mut state.core, of.no, input)? {
                state.is_answered(of.no);
            }
            Ok(())
        })
    }

    /// A piece of an answer. One that cannot be fails the request, whose end is `failed`.
    pub(super) fn piece(&self, of: &Of<C>, input: Input<C>, failed: Input<C>) {
        self.within(|state| {
            let Err(misuse) = state.host.step(&mut state.core, vec![input]) else {
                return;
            };
            of.cancelled.store(true, Ordering::Release);
            state.host.because(of.no, misuse.to_string());
            let answered = state.host.answer(&mut state.core, of.no, failed);
            if answered.is_ok_and(|was_open| was_open) {
                state.is_answered(of.no);
            }
        });
    }

    pub(super) fn start(&self, of: &Of<C>, task: Task<C>) {
        let readers = self.0.readers.clone();
        let alarm = Arc::new(Alarm { rings: AtomicBool::new(true), readers });
        self.within(|state| {
            state.host.started(of.no, PATIENCE);
            match state.held.get_mut(&of.no) {
                Some(one) => one.task = Some((Some(task), alarm)),
                None => state.drops(of.no, task),
            }
        });
    }

    pub(super) fn start_thread(
        &self,
        of: &Of<C>,
        work: impl FnOnce() -> Outcome<C> + Send + 'static,
    ) {
        self.within(|state| state.host.started(of.no, PATIENCE));
        let (kernel, no) = (self.loose(), of.no);
        thread::spawn(move || {
            let outcome = catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|fault| {
                Outcome::failed(format!("it has panicked: {}", said(&*fault)), false)
            });
            if let Some(kernel) = kernel.upgrade() {
                kernel.within(|state| state.is_done(no, outcome));
            }
        });
    }
}

/// What a panic says.
fn said(fault: &(dyn Any + Send)) -> &str {
    let text = fault.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| fault.downcast_ref::<&str>().copied())
        .unwrap_or("")
}
