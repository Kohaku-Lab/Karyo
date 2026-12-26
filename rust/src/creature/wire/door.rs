//! One core that takes bytes and gives bytes.

use std::fmt;
use std::sync::Arc;

use super::raw::Raw;
use super::read::{input, items, said, Given, Said, Tags, Why};
use super::shelf::Shelf;
use super::write::{act, messages, resume_point, want, Around};
use crate::creature::conversation::Line;
use crate::creature::core::{Core, Misuse, Options, Texts};
use crate::creature::host::{Act, End, Host, WantNo, Words};
use crate::creature::packed::write::Fields;
use crate::creature::protocol::{Input, NoRecorder, Notice, Recorder, ResumePoint, Want};
use crate::creature::session::Session;
use crate::creature::vocab::{Content, Packer, Reader, RowNo};

/// The version of the format. A new field, or a new word that a host may pass over, does not
/// change it.
pub const FORMAT: u64 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireError {
    /// It cannot have happened. Nothing has changed by it; what stood before it in the list
    /// holds. `at`: which input it was, counted from 0; none when it was no step.
    Misuse { at: Option<usize>, why: String },
    /// The bytes are not what they should be. Nothing of them was taken in. `at`: the first
    /// input that cannot be read; none when it is about the whole.
    Unreadable { at: Option<usize>, why: String },
}

impl WireError {
    pub fn at(&self) -> Option<usize> {
        let (WireError::Misuse { at, .. } | WireError::Unreadable { at, .. }) = self;
        *at
    }
}

impl fmt::Display for WireError {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (WireError::Misuse { why, .. } | WireError::Unreadable { why, .. }) = self;
        to.write_str(why)
    }
}

impl std::error::Error for WireError {}

fn unreadable(why: Why) -> WireError {
    WireError::Unreadable { at: None, why }
}

/// What a core is made of, until it is.
struct Parts {
    point: ResumePoint<Raw>,
    record: Box<dyn Recorder<Raw> + Send + Sync>,
    texts: Texts<Raw>,
    options: Options,
}

pub struct Wire {
    core: Option<Core<Raw>>,
    parts: Option<Parts>,
    /// With the option `loop`: it says what a program has to do for the wants.
    host: Option<Host<Raw>>,
    tags: Tags,
    /// Counts the lines that were in use.
    line_no: u64,
    kept: Kept,
    asked: (RowNo, RowNo),
}

impl Wire {
    /// The options are a map; empty bytes are one without any. Returns besides where it goes on.
    pub fn open(options: &[u8]) -> Result<(Self, Vec<u8>), WireError> {
        Self::made(options, None)
    }

    /// Another agent in the session of this one, under a `name` that nobody has there. `rows` are
    /// those that the host has kept by now.
    pub fn open_beside(&self, options: &[u8]) -> Result<(Self, Vec<u8>), WireError> {
        if self.kept.is_none() {
            return Err(unreadable("the other one has no session".into()));
        }
        Self::made(options, self.kept.clone())
    }

    fn made(options: &[u8], beside: Kept) -> Result<(Self, Vec<u8>), WireError> {
        let given = Given::new("the options", or_none(options)).map_err(unreadable)?;
        let (parts, kept) = parts(&given, beside).map_err(unreadable)?;
        let host = host(&given).map_err(unreadable)?;
        let told = resume_point(&parts.point, 1);
        let wire = Wire {
            core: None,
            parts: Some(parts),
            host,
            tags: Tags::default(),
            line_no: 1,
            kept,
            asked: (0, 0),
        };
        Ok((wire, told))
    }

    /// Go on with what was not done when the program ended. `how` is a map, or empty: `rerun`,
    /// the rows of open calls that are to run again, and `tags`, pairs of the row of an unread
    /// event and its name.
    pub fn start(&mut self, how: &[u8]) -> Result<Vec<u8>, WireError> {
        let Some(parts) = &mut self.parts else {
            return Err(WireError::Misuse { at: None, why: "it has begun already".into() });
        };
        let given = Given::new("how to start", or_none(how)).map_err(unreadable)?;
        let rerun = given.numbers("rerun").map_err(unreadable)?;
        let mut names = Vec::new();
        for pair in given.list("tags").map_err(unreadable)? {
            let read = |pair: Vec<&[u8]>| match pair[..] {
                [row, name] => Some((Reader(row).uint()?, Reader(name).str()?.to_string())),
                _ => None,
            };
            let pair = items(Reader(pair)).and_then(read);
            names.push(pair.ok_or_else(|| unreadable("tags are no pairs of row and text".into()))?);
        }
        for one in &mut parts.point.open_calls {
            one.rerun = rerun.contains(&one.row);
        }
        for one in &mut parts.point.unread_events {
            if let Some((_, name)) = names.iter().find(|(row, _)| *row == one.row) {
                one.tag = Some(self.tags.number(name));
            }
        }
        self.core();
        let (Some(core), host) = (&mut self.core, &mut self.host) else {
            return Ok(Vec::new());
        };
        if let Some(host) = host {
            host.start(core);
            return Ok(self.acts(false));
        }
        let wants = core.start();
        Ok(self.told(wants))
    }

    /// A list of inputs, all of one moment. Returns the list of wants, with a misuse also: they
    /// come of what stood before it.
    pub fn step(&mut self, inputs: &[u8]) -> (Vec<u8>, Result<(), WireError>) {
        self.core();
        if self.host.is_some() {
            return self.say(inputs);
        }
        let mut read = match self.read(inputs, input) {
            Ok(read) => read,
            Err(fault) => return (self.told(Vec::new()), Err(fault)),
        };
        for one in &mut read {
            if let Input::RowsCommitted(up_to) = one {
                *up_to = self.has(*up_to);
            }
        }
        match self.core().step_all(read) {
            Ok(wants) => (self.told(wants), Ok(())),
            Err((misuse, wants)) => {
                let (at, why) = (Some(misuse.at), misuse.to_string());
                (self.told(wants), Err(WireError::Misuse { at, why }))
            }
        }
    }

    /// What is there now: whether a turn runs, the conversation, open calls, waiting events.
    pub fn look(&mut self) -> Vec<u8> {
        self.core();
        let mut to = Vec::new();
        let Some(core) = &self.core else {
            return to;
        };
        let mut fields = Fields::of(&mut to, "state");
        fields.field("in_turn", |to| to.bool(core.in_turn()));
        fields.no("line", self.line_no);
        fields.field("messages", |to| messages(to, core.line()));
        fields.field("open_calls", |to| {
            let open = core.open_calls();
            to.list(open.len());
            for (call, id, name) in open {
                let mut fields = Fields::new(to.0);
                fields.no("call", call);
                fields.str("id", id);
                fields.str("name", name);
                if self.host.as_ref().is_some_and(|host| host.stops(call)) {
                    fields.field("stops", |to| to.bool(true));
                }
                fields.done();
            }
        });
        fields.field("waiting_events", |to| {
            let waiting = core.waiting_events().into_iter();
            let names: Vec<_> = waiting.filter_map(|tag| self.tags.name(tag)).collect();
            to.list(names.len());
            names.into_iter().for_each(|name| to.str(name));
        });
        fields.done();
        to
    }

    fn core(&mut self) -> &mut Core<Raw> {
        let parts = self.parts.take();
        self.core.get_or_insert_with(|| {
            let parts = parts.unwrap_or_else(Parts::empty);
            Core::new(parts.point, parts.record, parts.texts, parts.options)
        })
    }

    /// The host has kept what it was asked for up to this row. Returns the last that it has.
    fn has(&self, up_to: RowNo) -> RowNo {
        let Some((_, shelf)) = &self.kept else {
            return up_to;
        };
        let (asked, last) = self.asked;
        let up_to = if up_to >= asked {
            up_to.max(last)
        } else {
            up_to
        };
        shelf.has(up_to);
        up_to
    }

    /// The same as `step`, when the loop is here.
    fn say(&mut self, inputs: &[u8]) -> (Vec<u8>, Result<(), WireError>) {
        let read = match self.read(inputs, said) {
            Ok(read) => read,
            // Nothing comes out; what waits does with the next step.
            Err(fault) => return (listed(0, Vec::new()), Err(fault)),
        };
        let mut saves = false;
        // Inputs of the core that stand behind each other are of one moment.
        let mut together = Vec::new();
        let count = read.len();
        let mut how = Ok(());
        for (at, one) in read.into_iter().map(Some).chain([None]).enumerate() {
            if let Some(Said::Input(input)) = one {
                together.push(input);
                continue;
            }
            let (Some(core), Some(host)) = (&mut self.core, &mut self.host) else {
                break;
            };
            if !together.is_empty() || count == 0 {
                let first = at - together.len();
                how = host
                    .step(core, std::mem::take(&mut together))
                    .map_err(|misuse| (first + misuse.at, misuse));
            }
            let Some(one) = one.filter(|_| how.is_ok()) else {
                break;
            };
            if let Said::Answer(no, ..)
            | Said::Taken(no)
            | Said::Started(no, _)
            | Said::Ended(no, ..) = &one
            {
                if !host.knows(*no) {
                    let what = format!("there never was a want {no}");
                    how = Err((at, Misuse { what, at, lately: Vec::new() }));
                    break;
                }
            }
            match one {
                Said::Input(_) => {}
                Said::Answer(want, input, why) => {
                    if let Some(why) = why {
                        host.because(want, why);
                    }
                    how = host
                        .answer(core, want, input)
                        .map(drop)
                        .map_err(|misuse| (at, misuse));
                }
                Said::Taken(want) => drop(host.taken(want)),
                Said::Started(want, patience) => host.started(want, patience),
                Said::Ended(want, end, why) => {
                    if let (Some(why), End::Failed { .. }) = (why, &end) {
                        host.because(want, why);
                    }
                    host.ended(core, want, end);
                }
                Said::Woke(timer) => host.woke(core, timer),
                Said::Committed(up_to) => {
                    let up_to = self.has(up_to);
                    if let (Some(core), Some(host)) = (&mut self.core, &mut self.host) {
                        host.committed(core, up_to);
                    }
                }
                Said::NotCommitted(up_to) => host.not_committed(core, up_to),
                Said::CommitAgain => host.commit_again(core),
                Said::SkipCommit => host.skip_commit(core),
                Said::Save => saves = true,
            }
            if how.is_err() {
                break;
            }
        }
        let how = how.map_err(|(at, misuse): (usize, Misuse)| WireError::Misuse {
            at: Some(at),
            why: misuse.to_string(),
        });
        (self.acts(saves), how)
    }

    fn read<T>(&mut self, inputs: &[u8], input: Reads<T>) -> Result<Vec<T>, WireError> {
        let whole = |why: &str| unreadable(why.into());
        let all = items(Reader(inputs)).ok_or_else(|| whole("inputs are no list"))?;
        let core = self
            .core
            .as_ref()
            .ok_or_else(|| whole("it has not begun"))?;
        let read = |(at, one)| {
            input(one, &mut self.tags, core, self.line_no)
                .map_err(|why| WireError::Unreadable { at: Some(at), why })
        };
        all.into_iter().enumerate().map(read).collect()
    }

    fn told(&mut self, wants: Vec<Want<Raw>>) -> Vec<u8> {
        let (mut all, mut count) = (Vec::new(), 0);
        for one in &wants {
            count += self.tell(&mut all, one, 0, None) as usize;
        }
        listed(count, all)
    }

    /// One want, and whether there is anything in it for the host.
    fn tell(
        &mut self,
        to: &mut Vec<u8>,
        one: &Want<Raw>,
        no: WantNo,
        line: Option<&Line<Raw>>,
    ) -> bool {
        if let Want::Tell(Notice::LineSwitched(_)) = one {
            self.line_no += 1;
        }
        if let (Want::CommitRows(_), Some((session, _))) = (one, &self.kept) {
            // The shelf takes everything.
            let _ = session.commit(0);
        }
        let Some(core) = &self.core else {
            return false;
        };
        let mut around = Around {
            line: line.unwrap_or(core.line()),
            line_no: self.line_no,
            tags: &mut self.tags,
            shelf: self.kept.as_ref().map(|(_, shelf)| &**shelf),
            asked: &mut self.asked,
            want: no,
        };
        want(to, one, &mut around)
    }

    /// What the loop has the program do. `saves`: and to keep whatever is not kept.
    fn acts(&mut self, saves: bool) -> Vec<u8> {
        let (mut all, mut count) = (Vec::new(), 0);
        while let (Some(core), Some(host)) = (&mut self.core, &mut self.host) {
            let Some(one) = host.next(core) else {
                break;
            };
            count += match one {
                Act::Give { no, want, line } => self.tell(&mut all, &want, no, line.as_ref()),
                Act::Commit(up_to) => self.tell(&mut all, &Want::CommitRows(up_to), 0, None),
                Act::Tell(notice) => self.tell(&mut all, &Want::Tell(notice), 0, None),
                _ => {
                    act(&mut all, &one);
                    true
                }
            } as usize;
        }
        if saves {
            count += self.tell(&mut all, &Want::CommitRows(0), 0, None) as usize;
        }
        listed(count, all)
    }
}

/// How one input is read: with the names of events, the core, and the number of the line.
type Reads<T> = fn(&[u8], &mut Tags, &Core<Raw>, u64) -> Result<T, Why>;

fn listed(count: usize, all: Vec<u8>) -> Vec<u8> {
    let mut to = Vec::with_capacity(all.len() + 5);
    Packer(&mut to).list(count);
    to.extend(all);
    to
}

impl Parts {
    fn empty() -> Self {
        let texts = Texts::<String>::default();
        Parts {
            point: ResumePoint::default(),
            record: Box::new(NoRecorder),
            texts: Texts {
                background_text: Raw::Text(texts.background_text),
                stopped_text: Raw::Text(texts.stopped_text),
                halfway_text: Raw::Text(texts.halfway_text),
                lost_text: Raw::Text(texts.lost_text),
            },
            options: Options::default(),
        }
    }
}

type Kept = Option<(Session, Arc<Shelf>)>;

fn host(given: &Given<'_>) -> Result<Option<Host<Raw>>, Why> {
    let skips_commits = given.is("skip_commits", false)?;
    if !given.is("loop", false)? {
        return Ok(None);
    }
    let retry = given.retry()?;
    let mut words = Words::plain().map(Raw::Text);
    words.nothing = Raw::unpack(&[0xc0]).ok_or("nil is a value")?;
    Ok(Some(Host::new(words, skips_commits).with_retry(retry)))
}

fn parts(given: &Given<'_>, beside: Kept) -> Result<(Parts, Kept), Why> {
    let format = given.number("format")?.unwrap_or(FORMAT);
    if format > FORMAT {
        return Err(format!("the host speaks format {format}, this is {FORMAT}"));
    }
    let mut parts = Parts::empty();
    let options = &mut parts.options;
    for (name, option) in [
        ("compose", &mut options.compose),
        ("wrap_up", &mut options.wrap_up),
        ("wait", &mut options.wait),
        ("choose", &mut options.choose),
        ("background_on_message", &mut options.background_on_message),
        ("retry_on_message", &mut options.retry_on_message),
    ] {
        *option = given.is(name, *option)?;
    }
    // Only a loop has a clock to ask again by.
    options.wait |= given.is("loop", false)? && given.retry()?.is_some();
    let texts = &mut parts.texts;
    for (name, text) in [
        ("background_text", &mut texts.background_text),
        ("stopped_text", &mut texts.stopped_text),
        ("halfway_text", &mut texts.halfway_text),
        ("lost_text", &mut texts.lost_text),
    ] {
        if let Some(said) = given.some_content(name)? {
            *text = said;
        }
    }
    let Some(rows) = given.rows()? else {
        return Ok((parts, None));
    };
    let name = given.text("name")?.unwrap_or("agent");
    let gaps = given.is("gaps", false)?;
    let (session, shelf) = match beside {
        Some((session, shelf)) => {
            shelf.give(rows, gaps)?;
            (session, shelf)
        }
        None => {
            let shelf = Arc::<Shelf>::default();
            shelf.give(rows, gaps)?;
            (Session::open(shelf.clone()).map_err(|why| why.0)?, shelf)
        }
    };
    parts.point = session.resume_point(name).map_err(|why| why.0)?;
    shelf.is_read();
    parts.record = Box::new(session.writer(name).map_err(|taken| taken.to_string())?);
    Ok((parts, Some((session, shelf))))
}

/// No bytes, and nil, are a map without fields.
fn or_none(bytes: &[u8]) -> &[u8] {
    match bytes {
        [] | [0xc0] => &[0x80],
        _ => bytes,
    }
}

// A host keeps it where it likes.
const _: fn() = || {
    fn moves<T: Send>() {}
    moves::<Wire>();
};
