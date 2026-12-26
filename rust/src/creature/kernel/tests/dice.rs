//! Kernels of all languages do the same with the same dice. See courses/kernels.md.

use std::collections::HashMap;
use std::fmt::Display;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use super::super::*;
use crate::creature::conversation::Message;
use crate::creature::core::{Options, Texts};
use crate::creature::storage::{Item, MemoryStorage, Storage};
use crate::creature::vocab::{Named, ToolCall, WaitEnd};

const STEPS: u32 = 60;
const NAMES: [&str; 3] = ["look", "dig", "ask"];

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = (self.0 * 1103515245 + 12345) & 0x7FFF_FFFF;
        (self.0 >> 8) as usize % sides
    }
}

/// It refuses some of the writes, by their number.
struct Disk {
    seed: u64,
    writes: Mutex<u64>,
    kept: MemoryStorage,
}

impl Storage for Disk {
    fn write(&self, batch: &[Item<'_>]) -> Result<(), StorageError> {
        let mut writes = locked(&self.writes);
        *writes += 1;
        if (*writes * 7 + self.seed).is_multiple_of(5) {
            return Err(StorageError("no room".into()));
        }
        self.kept.write(batch)
    }

    fn rows(&self, after: u64, each: &mut dyn FnMut(u64, &str, &[u8])) -> Result<(), StorageError> {
        self.kept.rows(after, each)
    }

    fn state(&self, name: &str, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        self.kept.state(name, key)
    }
}

/// What the kernel tells besides its wants goes here.
#[derive(Default)]
struct Told {
    trace: Vec<String>,
    names: HashMap<Tag, String>,
    refused: bool,
}

struct Course {
    dice: Dice,
    told: Arc<Mutex<Told>>,
    hands: Vec<Want>,
    count: u32,
    disk: Option<Arc<Disk>>,
    options: Options,
    last: Option<Tag>,
    kernel: Kernel,
}

fn yes(is: bool) -> &'static str {
    if is {
        "True"
    } else {
        "False"
    }
}

fn shown(one: &Message<String>) -> String {
    let said: Vec<&str> = one.said.iter().map(|(_, said)| said.as_str()).collect();
    let calls: Vec<&str> = one.calls.iter().map(|call| call.id.as_str()).collect();
    let answers = one.tool_call_id.as_deref().unwrap_or("");
    format!("{}[{}][{}][{answers}]", one.role.name(), said.join("|"), calls.join(","))
}

fn words(first: impl Display, rest: impl IntoIterator<Item = String>) -> String {
    rest.into_iter()
        .fold(first.to_string(), |all, one| format!("{all} {one}"))
}

impl Course {
    fn new(seed: u64) -> Self {
        let options = Options {
            choose: seed % 5 == 1,
            compose: seed % 7 == 2,
            wait: seed % 3 == 1,
            wrap_up: seed % 4 == 3,
            ..Options::default()
        };
        let disk = (seed % 2 == 1)
            .then(|| Arc::new(Disk { seed, writes: Mutex::default(), kept: Default::default() }));
        let mut one = Course {
            dice: Dice(seed),
            told: Arc::default(),
            hands: Vec::new(),
            count: 0,
            disk,
            options,
            last: None,
            kernel: Kernel::new(),
        };
        one.open();
        one
    }

    fn say(&self, said: impl Into<String>) {
        locked(&self.told).trace.push(said.into());
    }

    fn next(&mut self, letter: char) -> String {
        self.count += 1;
        format!("{letter}{}", self.count)
    }

    fn open(&mut self) {
        self.hands.clear();
        self.last = None;
        {
            let mut told = locked(&self.told);
            told.names.clear();
            told.refused = false;
        }
        let told = self.told.clone();
        let mut builder = Kernel::builder()
            .options(self.options)
            .rerun(|call| call.run.name == "ask")
            .on_news(move |news| notice(&mut locked(&told), news));
        if let Some(disk) = &self.disk {
            builder = builder.session(&Session::open(disk.clone()).unwrap(), "agent");
        }
        self.kernel = builder.open().unwrap();
    }

    fn settle(&mut self) {
        let is_busy = || {
            let state = locked(&self.kernel.0.state);
            state.host.commits() || state.is_telling
        };
        while is_busy() {
            thread::sleep(Duration::from_micros(50));
        }
        while let Some(want) = self.kernel.try_next() {
            let line = match &want {
                Want::AskModel(one) => format!(
                    "ask {} {} {} {}",
                    one.messages().len(),
                    yes(one.new_input),
                    yes(one.half_answer),
                    shown(&one.messages()[one.messages().len() - 1])
                ),
                Want::MayCall(one) => format!("may {} {}", one.name, one.id),
                Want::CallTool(one) => format!("call {} {} {}", one.call, one.name, one.id),
                Want::ChooseEvents(one) => words(
                    format!("choose {}", one.at.name()),
                    one.events.iter().map(|one| one.what.content.clone()),
                ),
                Want::ComposeMessages(one) => words(
                    format!("compose {} {}", one.now_in_background.len(), yes(one.busy)),
                    one.events
                        .iter()
                        .map(|one| format!("{}:{}", one.sender, one.content)),
                ),
                Want::WaitForModel(_) => "wait".into(),
                Want::WrapUpTurn(one) => words(
                    format!("wrap {}", one.how.name()),
                    one.background.iter().map(CallNo::to_string),
                ),
                Want::TurnOver(over) => format!("over {}", over.how),
            };
            self.say(line);
            if !matches!(want, Want::TurnOver(_)) {
                self.hands.push(want);
            }
        }
        let is_gone = |want: &Want| match want {
            Want::AskModel(one) => one.is_cancelled(),
            Want::MayCall(one) => one.is_cancelled(),
            Want::ChooseEvents(one) => one.is_cancelled(),
            Want::ComposeMessages(one) => one.is_cancelled(),
            Want::WaitForModel(one) => one.is_cancelled(),
            Want::WrapUpTurn(one) => one.is_cancelled(),
            _ => false,
        };
        let before = self.hands.len();
        self.hands.retain(|want| !is_gone(want));
        for _ in self.hands.len()..before {
            self.say("gone");
        }
    }

    fn answer(&mut self, at: usize) {
        match self.hands.remove(at) {
            Want::AskModel(want) => match self.dice.roll(6) {
                0 | 1 => {
                    want.answer(self.next('t'));
                    self.hands.insert(at, Want::AskModel(want));
                }
                2 | 3 => {
                    let name = NAMES[self.dice.roll(3)];
                    want.answer(ToolCall::new(self.next('c'), name, "x".into()));
                    self.hands.insert(at, Want::AskModel(want));
                }
                4 => want.end(),
                _ => {
                    let temporary = self.dice.roll(2) == 0;
                    want.fail(Failed { why: "away".into(), temporary }, None);
                }
            },
            Want::MayCall(want) => match self.dice.roll(4) {
                0 => want.refuse("no"),
                1 => want.run(),
                2 => want.ordered(true).run(),
                _ => want.background(true).run(),
            },
            Want::CallTool(want) if want.is_cancelled() => {
                want.stopped(Texts::default().halfway_text)
            }
            Want::CallTool(want) => match self.dice.roll(3) {
                0 => want.fail(self.next('f')),
                _ => want.done(self.next('r')),
            },
            Want::ChooseEvents(want) => {
                let events = want.events.iter().map(|one| one.event);
                let taken: Vec<u64> = events.filter(|_| self.dice.roll(2) == 1).collect();
                want.take(taken);
            }
            Want::ComposeMessages(want) => {
                let count = want.now_in_background.len();
                let texts = (0..count).map(|_| self.next('b')).collect();
                let want = want.background_texts(texts);
                let messages: Vec<String> = want
                    .events
                    .iter()
                    .map(|one| format!("m:{}", one.content))
                    .collect();
                want.write(messages).unwrap();
            }
            Want::WaitForModel(want) => want.over(match self.dice.roll(3) {
                0 => WaitEnd::GaveUp,
                _ => WaitEnd::Time,
            }),
            Want::WrapUpTurn(want) => want.done(),
            Want::TurnOver(_) => {}
        }
    }

    fn named(&mut self, name: String, put: impl FnOnce(&Kernel, String) -> Option<Turn>) {
        // The kernel may tell of the event before `put` returns.
        let tag = locked(&self.kernel.0.state).last_tag + 1;
        locked(&self.told).names.insert(tag, name.clone());
        match put(&self.kernel, name) {
            Some(turn) => self.last = Some(turn.tag()),
            None => self.say("no line"),
        }
    }

    fn put(&mut self, how: usize) {
        let name = self.next('u');
        let sender = if self.dice.roll(3) == 0 {
            "ann"
        } else {
            "user"
        };
        let when = [When::Shared, When::Shared, When::OwnTurn, When::NoWake][how];
        self.named(name, |kernel, name| Some(kernel.put(Event::new(name).from(sender).when(when))));
    }

    fn switch(&mut self, says: bool) {
        let line = self.kernel.line();
        let end = self.dice.roll(line.messages().len() + 1);
        let parts = vec![Part::Old { from: 0, to: Some(end) }];
        if says {
            let name = self.next('e');
            self.named(name, |kernel, name| kernel.switch_and_put(line, parts, name).ok());
        } else if self.kernel.switch(line, parts).is_err() {
            self.say("no line");
        }
    }

    fn step(&mut self) {
        if std::mem::take(&mut locked(&self.told).refused) {
            return match self.dice.roll(2) {
                0 => self.kernel.commit_again(),
                _ => self.kernel.skip_commit(),
            };
        }
        let what = self.dice.roll(20);
        if what < 12 && !self.hands.is_empty() {
            let at = self.dice.roll(self.hands.len());
            return self.answer(at);
        }
        let calls = self.kernel.open_calls();
        match (what, self.last) {
            (13, _) => drop(self.kernel.stop()),
            (14, _) if !calls.is_empty() => {
                self.kernel.stop_call(&calls[self.dice.roll(calls.len())]);
            }
            (15, _) if !calls.is_empty() => {
                self.kernel
                    .to_background(&calls[self.dice.roll(calls.len())]);
            }
            (16, Some(tag)) => self.kernel.drop_event(tag, self.dice.roll(2) == 1),
            (17, _) => {
                let says = self.dice.roll(2) == 1;
                self.switch(says);
            }
            (18, _) if self.disk.is_some() => {
                self.kernel.kill();
                self.say("again");
                self.open();
            }
            _ => {
                let how = self.dice.roll(4);
                self.put(how);
            }
        }
    }

    fn run(mut self) -> (Vec<String>, u32) {
        for at in 0..STEPS {
            self.settle();
            self.say(format!("{at}."));
            self.step();
        }
        self.settle();
        self.say("the end");
        for one in self.kernel.line().messages() {
            self.say(shown(one));
        }
        let calls = self.kernel.open_calls().into_iter();
        let calls: Vec<String> = calls
            .map(|one| format!("{}:{}", one.call, one.name))
            .collect();
        self.say(calls.join(" "));
        self.kernel.kill();
        let mut rows = Vec::new();
        if let Some(disk) = &self.disk {
            disk.rows(0, &mut |_, _, bytes| rows.extend(bytes)).unwrap();
        }
        let trace = std::mem::take(&mut locked(&self.told).trace);
        (trace, crc32(&rows))
    }
}

fn notice(told: &mut Told, news: &News) {
    let line = match news {
        News::Notice(Notice::TurnBegan) => "- began".into(),
        News::Notice(Notice::CallWaits { call, behind }) => format!("- waits {call} {behind}"),
        News::Notice(Notice::CallInBackground { call, still_blocks }) => {
            format!("- background {call} {}", yes(*still_blocks))
        }
        News::Notice(Notice::EventSettled { tag, how }) => match told.names.get(tag) {
            Some(name) => format!("- settled {name} {}", how.name()),
            None => return,
        },
        News::Notice(Notice::LineSwitched(_)) => "- switched".into(),
        News::CommitRefused { up_to, .. } => {
            told.refused = true;
            format!("- refused {up_to}")
        }
        _ => return,
    };
    told.trace.push(line);
}

/// Written anew here, one bit after the other.
fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            (sum >> 1) ^ (0xEDB8_8320 & (sum & 1).wrapping_neg())
        })
    })
}

#[test]
fn the_kernels_of_all_languages_do_the_same() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../courses/kernels.txt");
    let record = std::fs::read_to_string(path).unwrap();
    let wanted = std::env::var("KARYO_TRACE").unwrap_or_default();
    let mut wrong = Vec::new();
    let mut count = 0;
    for line in record.lines() {
        let seed = line.split(' ').next().unwrap();
        let (trace, rows) = Course::new(seed.parse().unwrap()).run();
        let text = trace.join("\n");
        if wanted == seed {
            println!("{text}");
        }
        if line != format!("{seed} {} {} {rows}", trace.len(), crc32(text.as_bytes())) {
            wrong.push(seed);
        }
        count += 1;
    }
    assert!(wrong.is_empty(), "KARYO_TRACE shows one of these seeds: {wrong:?}");
    assert!(count >= 400);
}
