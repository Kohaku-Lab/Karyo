//! How a kernel begins.

use std::sync::{Arc, Mutex};

use super::run::{Inside, OnNews, Shared, State};
use super::{Carried, Kernel, News};
use crate::creature::core::{Core, Options, Texts};
use crate::creature::host::{Host, Retry, Words};
use crate::creature::protocol::{NoRecorder, OpenCall, Recorder, ResumePoint};
use crate::creature::session::{NoWriter, Session};
use crate::creature::storage::StorageError;

type Rerun<C> = Box<dyn Fn(&OpenCall<C>) -> bool>;

/// Everything that can be chosen when a kernel begins.
pub struct Builder<C = String> {
    session: Option<(Session, String)>,
    rerun: Option<Rerun<C>>,
    on_news: Option<OnNews>,
    starts: bool,
    skips_commits: bool,
    retry: Option<Retry>,
    options: Options,
    texts: Texts<C>,
}

impl Default for Builder {
    fn default() -> Self {
        Builder::new(Texts::default())
    }
}

impl<C: Carried> Builder<C> {
    /// `texts`: what the model reads as the answer to a call without a result.
    pub fn new(texts: Texts<C>) -> Self {
        Builder {
            session: None,
            rerun: None,
            on_news: None,
            starts: true,
            skips_commits: false,
            retry: None,
            options: Options::default(),
            texts,
        }
    }

    /// Everything is written there under `name`, and it goes on where that name stands.
    pub fn session(mut self, session: &Session, name: &str) -> Self {
        self.session = Some((session.clone(), name.into()));
        self
    }

    /// Whether a call without a result is called again, such as a question to the user. The
    /// model hears that the others were lost.
    pub fn rerun(mut self, rerun: impl Fn(&OpenCall<C>) -> bool + 'static) -> Self {
        self.rerun = Some(Box::new(rerun));
        self
    }

    /// Who hears of what may be shown besides. It is told of one thing after the other.
    pub fn on_news(mut self, on_news: impl Fn(&News) + Send + Sync + 'static) -> Self {
        self.on_news = Some(Box::new(on_news));
        self
    }

    /// Without it an unfinished turn does not go on by itself, and the model hears of lost calls
    /// with the next one.
    pub fn starts(mut self, starts: bool) -> Self {
        self.starts = starts;
        self
    }

    /// When the disk refuses, it goes on without it.
    pub fn skip_commits(mut self, skips: bool) -> Self {
        self.skips_commits = skips;
        self
    }

    /// Ask the model again when it does not answer and that may pass, such as after a dropped
    /// connection. `Retry::default()` waits 1 s, 2 s, 4 s and so on, for ten minutes; a word of
    /// the user ends the wait at once, and so does `stop`. Without it the turn fails. A host that
    /// waits itself takes `Options::wait`, and gets `Want::WaitForModel`.
    pub fn retry(mut self, retry: Retry) -> Self {
        self.retry = Some(retry);
        self
    }

    /// Which of the wants that need an option come, and what a message does to calls that run.
    pub fn options(mut self, options: Options) -> Self {
        self.options = options;
        self
    }

    pub fn open(mut self) -> Result<Kernel<C>, StorageError> {
        self.options.wait |= self.retry.is_some();
        let mut point = ResumePoint::default();
        let mut recorder: Box<dyn Recorder<C> + Send + Sync> = Box::new(NoRecorder);
        let writer = Shared::default();
        let session = match self.session {
            Some((session, name)) => {
                point = session.resume_point(&name)?;
                if let Some(rerun) = &self.rerun {
                    for one in &mut point.open_calls {
                        one.rerun = rerun(one);
                    }
                }
                let writes = session.writer(&name).map_err(|why| match why {
                    NoWriter::Storage(why) => why,
                    taken => StorageError(taken.to_string()),
                })?;
                *super::locked(&writer) = Some(writes);
                recorder = Box::new(super::run::Writes(writer.clone()));
                Some(session)
            }
            None => None,
        };
        let core = Core::new(point, recorder, self.texts, self.options);
        let host =
            Host::new(Words::plain().map(C::from), self.skips_commits).with_retry(self.retry);
        let kernel = Kernel(Arc::new(Inside {
            state: Mutex::new(State::new(core, host)),
            readers: Arc::default(),
            session,
            writer,
            on_news: self.on_news,
        }));
        kernel.within(|state| match self.starts {
            true => state.host.start(&mut state.core),
            false => drop(state.host.step(&mut state.core, Vec::new())),
        });
        Ok(kernel)
    }
}
