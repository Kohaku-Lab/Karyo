//! What a program relies on: the cases of `Kernel` in python/tests.

use std::collections::BTreeSet;
use std::future::{pending, ready, Future};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use super::super::*;
use crate::creature::core::Options;
use crate::creature::storage::{Item, MemoryStorage, Storage};
use crate::creature::vocab::{Boundary, CallEnd, Named, ToolCall, WaitEnd};

fn call(id: &str, name: &str, args: &str) -> ToolCall<String> {
    ToolCall::new(id, name, args.into())
}

fn contents(kernel: &Kernel) -> Vec<String> {
    let line = kernel.line();
    let said = line.messages().iter().map(|one| one.content().cloned());
    said.map(|said| said.unwrap_or("-".into())).collect()
}

/// Run the loop on a thread of its own: the answers in their order, everything allowed.
fn bus(
    kernel: &Kernel,
    answers: Vec<Vec<Piece>>,
    tool: impl Fn(CallTool) -> Result<String, String> + Clone + Send + 'static,
) -> thread::JoinHandle<()> {
    let kernel = kernel.clone();
    let mut answers = answers.into_iter();
    thread::spawn(move || {
        for want in &kernel {
            match want {
                Want::AskModel(want) => {
                    let pieces = answers.next().expect("the model is asked once more");
                    want.start(|want| {
                        pieces.into_iter().for_each(|piece| want.answer(piece));
                        ready(Ok(()))
                    });
                }
                Want::MayCall(want) => want.run(),
                Want::CallTool(want) => want.start_thread(tool.clone()),
                _ => {}
            }
        }
    })
}

/// It refuses the writes with these numbers.
#[derive(Default)]
struct Moody {
    kept: MemoryStorage,
    writes: AtomicUsize,
    refused: Mutex<BTreeSet<usize>>,
}

impl Moody {
    fn new(refused: impl IntoIterator<Item = usize>) -> Arc<Self> {
        let refused = Mutex::new(refused.into_iter().collect());
        Arc::new(Moody { refused, ..Moody::default() })
    }

    fn has(&self, what: &str) -> bool {
        let mut found = false;
        let mut look = |_, _: &str, bytes: &[u8]| {
            found |= bytes
                .windows(what.len())
                .any(|part| part == what.as_bytes());
        };
        self.kept.rows(0, &mut look).unwrap();
        found
    }
}

impl Storage for Moody {
    fn write(&self, batch: &[Item<'_>]) -> Result<(), StorageError> {
        let write = self.writes.fetch_add(1, Ordering::SeqCst) + 1;
        match locked(&self.refused).contains(&write) {
            true => Err(StorageError("no room".into())),
            false => self.kept.write(batch),
        }
    }

    fn rows(&self, after: u64, each: &mut dyn FnMut(u64, &str, &[u8])) -> Result<(), StorageError> {
        self.kept.rows(after, each)
    }

    fn state(&self, name: &str, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        self.kept.state(name, key)
    }
}

/// Without anybody to hear of the faults that a test brings about.
fn quiet() -> Builder {
    Kernel::builder().on_news(|_| {})
}

#[test]
fn a_kernel_can_be_carried_anywhere() {
    fn carried<T: Send + Sync>() {}
    fn sent<T: Send>(_: T) {}
    carried::<Kernel>();
    sent(Kernel::new().next());
    sent(Kernel::new().put("x"));
}

#[test]
fn a_thread_that_does_not_stop_holds_up_nobody_for_long() {
    let kernel = Kernel::new();
    let (begins, has_begun) = channel();
    let (end, may_end) = channel::<()>();
    let turn = kernel.put("work");
    let may_end = Mutex::new(Some(may_end));
    let answers = vec![vec![call("a", "work", "").into()], vec!["Done.".into()]];
    let begins = Mutex::new(begins);
    let tool = Arc::new(move || {
        locked(&begins).send(()).unwrap();
        let may_end = locked(&may_end).take();
        may_end.unwrap().recv().unwrap();
        Ok::<_, String>("late".into())
    });
    let way = bus(&kernel, answers, move |_| tool());
    has_begun.recv().unwrap();
    kernel.stop();
    // The patience of the kernel is over.
    let timer = 1;
    kernel.within(|state| {
        assert!(state.host.needs(timer));
        state.host.woke(&mut state.core, timer);
    });
    assert_eq!(turn.wait(), TurnEnd::Stopped);
    assert_eq!(kernel.put("and now?").wait(), TurnEnd::Ok);
    assert!(contents(&kernel)[2].contains("still running"));
    let done = kernel.all_done();
    end.send(()).unwrap();
    done.wait();
    kernel.close().wait().unwrap();
    way.join().unwrap();
}

#[test]
fn a_stop_drops_a_future_and_whoever_took_nothing_is_not_waited_for() {
    struct Closed(Arc<AtomicBool>);
    impl Drop for Closed {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }
    let (kernel, closed) = (Kernel::new(), Arc::<AtomicBool>::default());
    let turn = kernel.put("work");
    let Some(Want::AskModel(ask)) = kernel.try_next() else {
        panic!("it asks the model");
    };
    let guard = Closed(closed.clone());
    ask.start(|ask| async move {
        let _guard = guard;
        ask.answer(call("a", "work", ""));
        pending().await
    });
    let Some(Want::MayCall(may)) = kernel.try_next() else {
        panic!("it asks for the call");
    };
    may.run();
    kernel.stop();
    assert_eq!(turn.wait(), TurnEnd::Stopped);
    kernel.all_done().wait();
    assert_eq!(contents(&kernel), ["work", "-", "[stopped]"]);
    assert!(closed.load(Ordering::SeqCst));
    assert!(
        matches!(kernel.try_next(), Some(Want::TurnOver(over)) if over.how == TurnEnd::Stopped)
    );
    assert!(kernel.try_next().is_none());
}

#[test]
fn a_future_that_stops_its_own_turn_is_dropped() {
    let kernel = Kernel::new();
    let turn = kernel.put("go");
    let Some(Want::AskModel(ask)) = kernel.try_next() else {
        panic!("it asks the model");
    };
    let own = kernel.clone();
    ask.start(|ask| async move {
        ask.answer("Half ");
        own.stop();
        ask.answer("never read");
        pending().await
    });
    kernel.try_next();
    assert_eq!(turn.wait(), TurnEnd::Stopped);
    kernel.all_done().wait();
    assert_eq!(contents(&kernel), ["go", "Half "]);
}

#[test]
fn futures_wait_for_each_other_without_a_runtime() {
    let kernel = Kernel::new();
    let over = kernel.put("dig");
    let (promise, spade) = later::promise(());
    let mut spade = Some(spade);
    let how = block_on(async {
        thread::spawn(move || promise.keep(()));
        while let Some(want) = kernel.next().await {
            match want {
                Want::AskModel(want) if want.messages().len() == 1 => {
                    want.start(|want| async move {
                        want.answer(call("a", "dig", ""));
                        Ok(())
                    });
                }
                Want::AskModel(want) => {
                    want.answer("There it is.");
                    want.end();
                }
                Want::MayCall(want) => want.run(),
                Want::CallTool(want) => {
                    let spade = spade.take().unwrap();
                    want.start(|_| async move {
                        spade.await;
                        Ok::<_, String>("a hole".into())
                    });
                }
                Want::TurnOver(over) => return over.how,
                _ => {}
            }
        }
        TurnEnd::Failed
    });
    assert_eq!((how, over.wait()), (TurnEnd::Ok, TurnEnd::Ok));
    assert_eq!(contents(&kernel), ["dig", "-", "a hole", "There it is."]);
}

#[test]
fn no_call_begins_before_the_disk_has_its_row() {
    for refused in [vec![1], vec![2], vec![1, 2, 3]] {
        let count = refused.len();
        let (disk, told) = (Moody::new(refused), Arc::<AtomicUsize>::default());
        let heard = told.clone();
        let kernel = Kernel::builder()
            .session(&Session::open(disk.clone()).unwrap(), "a")
            .on_news(move |news| {
                heard.fetch_add(
                    matches!(news, News::CommitRefused { .. }) as usize,
                    Ordering::SeqCst,
                );
            })
            .open()
            .unwrap();
        let answers = |id: &str| [vec![call(id, "work", "").into()], vec!["Done.".into()]];
        let answers = [answers("a"), answers("b")].concat();
        let look = disk.clone();
        let way = bus(&kernel, answers, move |_| Ok::<_, String>(look.has("work").to_string()));
        for _ in 0..2 {
            let mut turn = kernel.put("Begin.");
            let nobody = &mut Context::from_waker(Waker::noop());
            let how = loop {
                match Pin::new(&mut turn).poll(nobody) {
                    Poll::Ready(how) => break how,
                    // Without the pause before the next try.
                    Poll::Pending if kernel.commit_error().is_some() => kernel.commit_again(),
                    Poll::Pending => thread::yield_now(),
                }
            };
            let said = contents(&kernel);
            assert_eq!((how, said[said.len() - 2].as_str()), (TurnEnd::Ok, "true"));
        }
        kernel.close().wait().unwrap();
        way.join().unwrap();
        assert_eq!(told.load(Ordering::SeqCst), count);
    }
}

#[test]
fn a_disk_that_always_refuses() {
    let disk = Moody::new(1..1000);
    let session = Session::open(disk.clone()).unwrap();
    let began = Arc::<AtomicUsize>::default();
    let tool = |began: &Arc<AtomicUsize>| {
        let began = began.clone();
        move |_| {
            began.fetch_add(1, Ordering::SeqCst);
            Ok::<_, String>("done".into())
        }
    };
    let kernel = quiet().session(&session, "a").open().unwrap();
    let way = bus(&kernel, vec![vec![call("a", "work", "").into()]], tool(&began));
    let turn = kernel.put("Begin.");
    for _ in 0..3 {
        while kernel.open_calls().is_empty() || kernel.commit_error().is_none() {
            thread::yield_now();
        }
        kernel.commit_again();
    }
    assert_eq!(began.load(Ordering::SeqCst), 0);
    kernel.stop();
    assert_eq!(turn.wait(), TurnEnd::Stopped);
    assert!(kernel.close().wait().is_err());
    way.join().unwrap();
    // The name is free, and the next one goes on knowingly without the disk.
    let kernel = quiet().session(&session, "a").skip_commits(true);
    let kernel = kernel.open().unwrap();
    let answers = vec![vec![call("b", "work", "").into()], vec!["Done.".into()]];
    let way = bus(&kernel, answers, tool(&began));
    assert_eq!(kernel.put("Again.").wait(), TurnEnd::Ok);
    kernel.all_done().wait();
    assert_eq!(began.load(Ordering::SeqCst), 1);
    assert!(kernel.commit_error().is_some() && !disk.has("work"));
    // Once there is room everything is saved.
    locked(&disk.refused).clear();
    kernel.close().wait().unwrap();
    way.join().unwrap();
    let read = Kernel::open(&Session::open(disk).unwrap(), "a").unwrap();
    assert_eq!(contents(&read), contents(&kernel));
}

#[test]
fn a_question_outlives_a_word_and_a_restart() {
    let storage = Arc::<MemoryStorage>::default();
    let session = Session::open(storage.clone()).unwrap();
    let opened = |session: &Session| {
        let builder = Kernel::builder().session(session, "agent");
        builder.rerun(|call| call.name == "ask").open().unwrap()
    };
    let kernel = opened(&session);
    kernel.put("Paint it.");
    let mut said = false;
    let mut turns = 0;
    for want in &kernel {
        match want {
            Want::AskModel(want) => {
                match std::mem::replace(&mut said, true) {
                    false => want.answer(call("a", "ask", "red?")),
                    true => want.answer("I still wait."),
                }
                want.end();
            }
            Want::MayCall(want) => want.run(),
            // The question goes on in the background.
            Want::CallTool(_) => drop(kernel.put("Are you there?")),
            Want::TurnOver(_) => turns += 1,
            _ => {}
        }
        if turns == 1 {
            break;
        }
    }
    session.commit(0).unwrap();
    kernel.kill();
    let kernel = opened(&Session::open(storage).unwrap());
    let Some(Want::CallTool(want)) = kernel.try_next() else {
        panic!("the question comes again");
    };
    assert_eq!((&*want.name, &*want.args, &*want.id), ("ask", "red?", "a"));
    assert!(!kernel.in_turn());
    want.done("red");
    let Some(Want::AskModel(want)) = kernel.try_next() else {
        panic!("the model hears of the answer");
    };
    assert_eq!(want.messages().last().unwrap().content().unwrap(), "[ask has ended] red");
}

#[test]
fn work_that_panics_and_a_second_call_with_one_id_fail_and_hold_nothing_up() {
    let news = Arc::<Mutex<Vec<String>>>::default();
    let heard = news.clone();
    let on_news = move |one: &News| {
        if matches!(one, News::RequestFailed { again: None, .. } | News::WorkFailed { .. }) {
            locked(&heard).push(one.to_string());
        }
    };
    let kernel = Kernel::builder().on_news(on_news).open().unwrap();
    let answers = vec![
        vec![call("a", "work", "").into()],
        vec![call("b", "work", "").into(), call("b", "work", "").into()],
    ];
    let way = bus(&kernel, answers, |_| panic!("on purpose"));
    assert_eq!(kernel.put("one").wait(), TurnEnd::Failed);
    kernel.all_done().wait();
    assert!(contents(&kernel)[2].contains("on purpose"));
    // Whoever runs the program hears of both, and not the model alone.
    let news = std::mem::take(&mut *locked(&news));
    assert_eq!(news[0], "the tool work failed: it has panicked: on purpose");
    assert!(news.len() == 2 && news[1].contains("has a call \"b\" already"), "{news:?}");
    kernel.close().wait().unwrap();
    way.join().unwrap();
}

#[test]
fn a_line_that_is_edited_and_one_that_is_left() {
    let kernel = Kernel::new();
    let answers = ["One.", "Two.", "Three."].map(|said| vec![said.into()]);
    let way = bus(&kernel, answers.into(), |_| Ok::<_, String>(String::new()));
    kernel.put("first").wait();
    let old = kernel.line();
    let short = || {
        let said = Message::new(Role::User, String::from("in short"));
        vec![Part::New(said), Part::Old { from: 2, to: None }]
    };
    kernel.put("second").wait();
    kernel.switch(old.clone(), short()).unwrap();
    assert_eq!(contents(&kernel), ["in short", "second", "Two."]);
    kernel.switch(old, short()).unwrap(); // too late: that line is left
    assert_eq!(contents(&kernel).len(), 3);
    let first = vec![Part::Old { from: 0, to: Some(0) }];
    let turn = kernel
        .switch_and_put(kernel.line(), first, "third")
        .unwrap();
    assert_eq!(turn.wait(), TurnEnd::Ok);
    assert_eq!(contents(&kernel), ["third", "Three."]);
    kernel.close().wait().unwrap();
    way.join().unwrap();
}

#[test]
fn whoever_waits_when_it_is_closed_is_told() {
    let kernel = Kernel::new();
    let (one, other) = (kernel.put("one"), kernel.put("other"));
    let wants = kernel.clone();
    let way = thread::spawn(move || (&wants).into_iter().count());
    kernel.kill();
    assert_eq!((one.wait(), other.wait()), (TurnEnd::Suspended, TurnEnd::Suspended));
    assert_eq!(kernel.put("late").wait(), TurnEnd::Suspended);
    way.join().unwrap();
}

#[test]
fn the_other_questions_have_their_answers_on_them() {
    let options = Options { compose: true, wrap_up: true, wait: true, ..Options::default() };
    let kernel = Kernel::builder().options(options).open().unwrap();
    let turn = kernel.put(Event::new("Look.").from("ann"));
    let mut order = Vec::new();
    for want in &kernel {
        match want {
            Want::ComposeMessages(want) => {
                assert!(want.write([]).is_err());
                let said = |one: &crate::creature::protocol::TurnEvent<String>| {
                    format!("{} says: {}", one.sender, one.content)
                };
                want.write(want.events.iter().map(said).collect::<Vec<_>>())
                    .unwrap();
            }
            Want::AskModel(want) if order.is_empty() => {
                order.push("fails");
                want.fail(Failed::for_now("away"), None);
            }
            Want::WaitForModel(want) => {
                order.push("waits");
                want.start(|_| ready(()));
            }
            Want::AskModel(want) => {
                order.push("answers");
                want.answer("Green.");
                want.end();
            }
            Want::WrapUpTurn(want) => {
                assert_eq!(want.how, TurnEnd::Ok);
                order.push("last things");
                want.start_thread(|_| {});
            }
            Want::TurnOver(_) => break,
            _ => {}
        }
    }
    assert_eq!(order, ["fails", "waits", "answers", "last things"]);
    assert_eq!(turn.wait().name(), "ok");
    assert_eq!(contents(&kernel), ["ann says: Look.", "Green."]);
}

#[test]
fn what_is_not_chosen_waits() {
    let options = Options { choose: true, ..Options::default() };
    let kernel = Kernel::builder().options(options).open().unwrap();
    let (first, later) = (kernel.put("first"), kernel.put("later"));
    let Some(Want::ChooseEvents(want)) = kernel.try_next() else {
        panic!("it asks what to take in");
    };
    assert_eq!((want.at, want.events.len()), (Boundary::Idle, 1));
    let tag = want.events[0].what.tag;
    assert_eq!(tag, Some(first.tag()));
    let number = want.events[0].event;
    want.take([number]);
    assert_eq!(kernel.waiting_events(), [later.tag()]);
    let Some(Want::AskModel(want)) = kernel.try_next() else {
        panic!("it asks the model");
    };
    assert_eq!(want.messages().len(), 1);
    kernel.drop_event(later.tag(), false);
    assert_eq!(later.wait(), TurnEnd::Dropped);
}

#[test]
fn a_stop_ends_the_wait_for_the_model() {
    let options = Options { wait: true, ..Options::default() };
    let kernel = Kernel::builder().options(options).open().unwrap();
    let turn = kernel.put("Look.");
    let Some(Want::AskModel(want)) = kernel.try_next() else {
        panic!("it asks the model");
    };
    want.fail(Failed::for_now("away"), None);
    let Some(Want::WaitForModel(want)) = kernel.try_next() else {
        panic!("it waits");
    };
    want.start(|_| pending());
    kernel.stop();
    assert_eq!(turn.wait(), TurnEnd::Stopped);
    kernel.all_done().wait();
    // One that is over does not count any more.
    kernel.put("Look again.");
    let Some(Want::TurnOver(_)) = kernel.try_next() else {
        panic!("the first turn is over");
    };
    let Some(Want::AskModel(want)) = kernel.try_next() else {
        panic!("it asks again");
    };
    want.fail(Failed::for_now("away"), None);
    let Some(Want::WaitForModel(want)) = kernel.try_next() else {
        panic!("it waits again");
    };
    want.over_after(Duration::ZERO);
    let asks = block_on(kernel.next());
    assert!(matches!(asks, Some(Want::AskModel(_))));
    let _ = WaitEnd::Time;
}

/// The next want that is no end of a turn. It may wait for the disk.
fn wanted(kernel: &Kernel) -> Option<Want> {
    let mut all = kernel.into_iter();
    all.find(|want| !matches!(want, Want::TurnOver(_)))
}

/// The next want, which has to be a request.
fn asked(kernel: &Kernel) -> AskModel {
    match wanted(kernel) {
        Some(Want::AskModel(want)) => want,
        _ => panic!("it asks the model"),
    }
}

/// The model calls `name`, and the call runs.
fn runs(kernel: &Kernel, id: &str, name: &str) -> CallTool {
    let ask = asked(kernel);
    ask.answer(call(id, name, ""));
    ask.end();
    let Some(Want::MayCall(may)) = wanted(kernel) else {
        panic!("it asks for the call");
    };
    may.run();
    let Some(Want::CallTool(tool)) = wanted(kernel) else {
        panic!("the call runs");
    };
    tool
}

#[test]
fn a_dropped_line_is_asked_again_with_one_option_and_without_it_the_turn_says_so() {
    let told = Arc::<Mutex<Vec<String>>>::default();
    let heard = told.clone();
    let news = move |one: &News| {
        if matches!(one, News::RequestFailed { .. }) {
            locked(&heard).push(one.to_string());
        } else if matches!(one, News::Notice(Notice::AnswerTakenBack(_))) {
            locked(&heard).push("taken back".into());
        }
    };
    let first = Duration::from_millis(1);
    let retry = Retry { first, ..Retry::default() };
    let kernel = Kernel::builder().on_news(news).retry(retry).open().unwrap();
    let turn = kernel.put("Hi.");
    let mut tries = 0;
    for want in &kernel {
        match want {
            Want::AskModel(want) => {
                tries += 1;
                // Half an answer is not left behind.
                assert_eq!((want.messages().len(), want.half_answer), (1, false));
                want.start_thread(move |want| {
                    want.answer("Hel");
                    if tries < 3 {
                        Err(std::io::Error::from(std::io::ErrorKind::ConnectionReset))?;
                    }
                    want.answer("lo.");
                    Ok(())
                });
            }
            Want::TurnOver(over) => {
                assert_eq!(over.to_string(), "ok");
                break;
            }
            _ => {}
        }
    }
    assert_eq!((turn.wait(), kernel.last_answer()), (TurnEnd::Ok, Some("Hello.".into())));
    let told = locked(&told);
    assert!(told.len() == 4 && told[2] == "taken back", "{told:?}");
    assert!(told[3].ends_with("made again in 2ms"), "{told:?}");

    let kernel = quiet().open().unwrap();
    let turn = kernel.put("Hi.");
    asked(&kernel).fail(Failed::for_now("too much to do"), None);
    let Some(Want::TurnOver(over)) = kernel.try_next() else {
        panic!("the turn has ended");
    };
    let why = over.why.unwrap();
    assert!(why.starts_with("too much to do") && why.contains("`retry`"), "{why}");
    assert_eq!((turn.wait(), kernel.last_answer()), (TurnEnd::Failed, None));
    kernel.put("Hi.");
    asked(&kernel).fail("there is no such model", None);
    let Some(Want::TurnOver(over)) = kernel.try_next() else {
        panic!("the turn has ended");
    };
    assert_eq!(over.to_string(), "failed: there is no such model");
}

#[test]
fn a_stop_says_what_goes_on_and_everything_is_stopped_with_one_call() {
    let storage = Arc::new(MemoryStorage::default());
    let open = || {
        let session = Session::open(storage.clone()).unwrap();
        quiet().session(&session, "agent").open().unwrap()
    };
    let kernel = open();
    kernel.put("Look.");
    let search = runs(&kernel, "a", "search");
    kernel.put("Are you there?");
    let ask = asked(&kernel);
    let going = kernel.stop();
    let [one] = &going[..] else {
        panic!("one goes on: {going:?}");
    };
    assert_eq!((one.call, &*one.id, &*one.name), (search.call, "a", "search"));
    assert!(ask.is_cancelled() && !search.is_cancelled());
    kernel.stop_call("another");
    kernel.stop_call(99);
    assert!(!search.is_cancelled());
    kernel.stop_all();
    assert!(search.is_cancelled() && kernel.stop().is_empty());
    search.stopped("three files read");
    // Nobody is asked because of it, also after a restart; the next turn tells.
    let over = std::iter::from_fn(|| kernel.try_next()).all(|one| matches!(one, Want::TurnOver(_)));
    assert!(over && !kernel.in_turn());
    kernel.close().wait().unwrap();
    let kernel = open();
    assert!(!kernel.in_turn() && kernel.try_next().is_none());
    kernel.put("And now?");
    let told = asked(&kernel);
    let [.., end, last] = told.messages() else {
        panic!("both are there");
    };
    assert_eq!(end.content().unwrap(), "[search has ended] three files read");
    assert_eq!(
        (end.how, last.content().unwrap().as_str()),
        (Some(CallEnd::Stopped), "And now?")
    );
}

#[test]
fn what_a_tool_says_after_a_stop_is_how_far_it_came() {
    let news = Arc::<Mutex<Vec<String>>>::default();
    let heard = news.clone();
    let on_news = move |one: &News| {
        if !matches!(one, News::Notice(_)) {
            locked(&heard).push(one.to_string());
        }
    };
    let kernel = Kernel::builder().on_news(on_news).open().unwrap();
    let far = "97 of 200 files";
    let halfway = "[stopped while it ran: it may have done some of its work]";
    for (how, says) in [(Some(Ok(far)), far), (Some(Err(far)), far), (None, halfway)] {
        let turn = kernel.put("Look.");
        let search = runs(&kernel, "a", "search");
        match how {
            Some(how) => search.start_thread(move |want| {
                while !want.is_cancelled() {
                    thread::yield_now();
                }
                how.map(String::from)
            }),
            None => search.start(|_| pending::<Result<String, String>>()),
        }
        kernel.stop();
        assert_eq!(turn.wait(), TurnEnd::Stopped);
        kernel.all_done().wait();
        let line = kernel.line();
        let end = line.messages().last().unwrap();
        assert_eq!((end.content().unwrap().as_str(), end.how), (says, Some(CallEnd::Stopped)));
    }
    assert!(locked(&news).is_empty());
}

#[test]
fn a_message_says_whose_it_is_and_whether_a_call_failed() {
    let storage = Arc::new(MemoryStorage::default());
    let open = || {
        let session = Session::open(storage.clone()).unwrap();
        quiet().session(&session, "agent").open().unwrap()
    };
    let marks = |kernel: &Kernel| -> Vec<_> {
        let line = kernel.line();
        let one = |one: &Arc<Message<String>>| {
            (one.role, one.sender.clone(), one.how.map(CallEnd::name), one.call_id.clone())
        };
        line.messages().iter().map(one).collect()
    };
    let kernel = open();
    kernel.put("Dig.");
    runs(&kernel, "a", "dig").fail("the spade is broken");
    let search = runs(&kernel, "b", "search");
    kernel.put("Are you there?");
    asked(&kernel).end();
    search.done("nothing");
    asked(&kernel).end();
    kernel.put(Event::new("It is noon.").from("clock"));
    let ask = asked(&kernel);
    ask.answer("Yes.");
    ask.end();
    let (some, none) = (|text: &str| Some(String::from(text)), || None::<String>);
    let expected = [
        (Role::User, none(), None, none()),
        (Role::Assistant, none(), None, none()),
        (Role::Tool, none(), Some("error"), none()),
        (Role::Assistant, none(), None, none()),
        (Role::Tool, none(), None, none()),
        (Role::User, none(), None, none()),
        (Role::User, some("search"), Some("ok"), some("b")),
        (Role::User, some("clock"), None, none()),
        (Role::Assistant, none(), None, none()),
    ];
    assert_eq!(marks(&kernel), expected);
    let line = kernel.line();
    kernel.close().wait().unwrap();
    // By the rows that were there always: nothing more is written.
    let again = open();
    assert_eq!(marks(&again), expected);
    assert_eq!(again.line().messages(), line.messages());
}

#[test]
fn one_program_at_a_time_writes_to_a_file() {
    use crate::creature::storage::FileStorage;
    let folder = std::env::temp_dir().join(format!("karyo-claim-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let open = || {
        let storage = FileStorage::open(folder.join("session"))?;
        Kernel::open(&Session::open(Arc::new(storage))?, "agent")
    };
    let refused = || open().map(drop).expect_err("somebody has it").to_string();
    let one = open().unwrap();
    assert!(refused().contains("this program has it open already"));
    // Two agents of one session are no two programs.
    let other = Kernel::open(one.0.session.as_ref().unwrap(), "other").unwrap();
    one.close().wait().unwrap();
    refused();
    other.kill();
    assert!(!folder.join("session.lock").exists());
    drop(open().unwrap());
    open().unwrap().close().wait().unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}
