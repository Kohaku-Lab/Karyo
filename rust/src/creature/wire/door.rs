//! One core that takes bytes and gives bytes.

use std::fmt;
use std::sync::Arc;

use super::raw::Raw;
use super::read::{input, items, Given, Tags, Why};
use super::shelf::Shelf;
use super::write::{messages, resume_point, want, Around};
use crate::creature::core::{Core, Options, Texts};
use crate::creature::packed::write::Fields;
use crate::creature::protocol::{Input, NoRecorder, Notice, Recorder, ResumePoint, Want};
use crate::creature::session::Session;
use crate::creature::vocab::{Packer, Reader};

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
    tags: Tags,
    /// Counts the lines that were in use.
    line_no: u64,
    kept: Option<(Session, Arc<Shelf>)>,
}

impl Wire {
    /// The options are a map; empty bytes are one without any. Returns besides where it goes on.
    pub fn open(options: &[u8]) -> Result<(Self, Vec<u8>), WireError> {
        let given = Given::new("the options", or_none(options)).map_err(unreadable)?;
        let (parts, kept) = parts(&given).map_err(unreadable)?;
        let told = resume_point(&parts.point, 1);
        let wire = Wire { core: None, parts: Some(parts), tags: Tags::default(), line_no: 1, kept };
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
        let wants = self.core().start();
        Ok(self.told(wants))
    }

    /// A list of inputs, all of one moment. Returns the list of wants, with a misuse also: they
    /// come of what stood before it.
    pub fn step(&mut self, inputs: &[u8]) -> (Vec<u8>, Result<(), WireError>) {
        self.core();
        let mut read = match self.read(inputs) {
            Ok(read) => read,
            Err(fault) => return (self.told(Vec::new()), Err(fault)),
        };
        for one in &mut read {
            if let (Input::RowsCommitted(up_to), Some((_, shelf))) = (one, &self.kept) {
                *up_to = shelf.has(*up_to);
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

    fn read(&mut self, inputs: &[u8]) -> Result<Vec<Input<Raw>>, WireError> {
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
            if let Want::Tell(Notice::LineSwitched(_)) = one {
                self.line_no += 1;
            }
            if let (Want::CommitRows(_), Some((session, _))) = (one, &self.kept) {
                // The shelf takes everything.
                let _ = session.commit(0);
            }
            let Some(core) = &self.core else {
                break;
            };
            let mut around = Around {
                line: core.line(),
                line_no: self.line_no,
                tags: &mut self.tags,
                shelf: self.kept.as_ref().map(|(_, shelf)| &**shelf),
            };
            count += want(&mut all, one, &mut around) as usize;
        }
        let mut to = Vec::with_capacity(all.len() + 5);
        Packer(&mut to).list(count);
        to.extend(all);
        to
    }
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
                lost_text: Raw::Text(texts.lost_text),
            },
            options: Options::default(),
        }
    }
}

type Kept = Option<(Session, Arc<Shelf>)>;

fn parts(given: &Given<'_>) -> Result<(Parts, Kept), Why> {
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
    let texts = &mut parts.texts;
    for (name, text) in [
        ("background_text", &mut texts.background_text),
        ("stopped_text", &mut texts.stopped_text),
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
    let shelf = Shelf::new(rows)?;
    let session = Session::open(shelf.clone()).map_err(|why| why.0)?;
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
