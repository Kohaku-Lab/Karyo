use std::collections::HashMap;
use std::error::Error;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use karyo::creature::conversation::Line;
use karyo::creature::core::{Core, Options, Texts};
use karyo::creature::protocol::{Input, Notice, ResumePoint, Want};
use karyo::creature::session::{Session, Writer};
use karyo::creature::vocab::{
    CallEnd, CallNo, Decision, EventKind, Run, ToolCall, When, Work,
};

pub type Fault = Box<dyn Error>;
pub type Opened = (Session, ResumePoint<String>, Box<Writer>);

/// What a model gives, piece by piece.
pub enum Piece {
    Text(String),
    Call(ToolCall<String>),
    Failed,
}

/// What is yours: a model, tools, and whether a call may run.
pub trait Agent: Send + Sync + 'static {
    fn model(&self, line: &Line<String>) -> impl Iterator<Item = Piece>;

    /// `stopped` has something to say when nobody needs the result any more.
    fn tool(
        &self,
        run: &Run<String>,
        stopped: &Receiver<()>,
    ) -> Result<String, String>;

    fn may(&self, call: &ToolCall<String>) -> Decision<String> {
        Decision::Run(Run::new(&call.name, call.args.clone()))
    }

    /// To show what goes on.
    fn notice(&self, _notice: &Notice) {}
}

/// What a person says.
pub fn event(content: &str) -> Input<String> {
    static TAG: AtomicU64 = AtomicU64::new(1);
    Input::Event {
        tag: TAG.fetch_add(1, Ordering::Relaxed),
        content: content.into(),
        kind: EventKind::Person,
        sender: "user".into(),
        when: When::Shared,
    }
}

/// Carries out what a core wants, with an agent of yours.
pub struct Host<A> {
    pub core: Core<String>,
    session: Session,
    agent: Arc<A>,
    happened: Sender<Input<String>>,
    inbox: Receiver<Input<String>>,
    /// What tells a call to stop, and whether it was told.
    running: HashMap<CallNo, (Sender<()>, bool)>,
}

impl<A: Agent> Host<A> {
    pub fn new(
        agent: A,
        (session, resume, writer): Opened,
    ) -> Result<Self, Fault> {
        let (texts, options) = (Texts::default(), Options::default());
        let mut core = Core::new(resume, writer, texts, options);
        let wants = core.start();
        let (happened, inbox) = mpsc::channel();
        let agent = Arc::new(agent);
        let running = HashMap::new();
        let mut host =
            Host { core, session, agent, happened, inbox, running };
        host.carry_out(wants)?;
        Ok(host)
    }

    /// Through this another thread says what happened.
    pub fn sender(&self) -> Sender<Input<String>> {
        self.happened.clone()
    }

    pub fn put(&mut self, content: &str) -> Result<(), Fault> {
        self.step([event(content)])
    }

    /// What happened goes in, and what comes out is carried out in its order.
    pub fn step(
        &mut self,
        happened: impl IntoIterator<Item = Input<String>>,
    ) -> Result<(), Fault> {
        let wants = self.core.step_all(happened).map_err(|(why, _)| why)?;
        self.carry_out(wants)
    }

    /// Goes on until nothing runs and nothing is left to answer.
    pub fn run(&mut self) -> Result<(), Fault> {
        while self.core.in_turn()
            || !self.running.is_empty()
            || !self.core.waiting_events().is_empty()
        {
            let mut input = self.inbox.recv()?;
            if let Input::ToolResult { call, how, .. } = &mut input {
                let was = self.running.remove(call);
                if *how == CallEnd::Error && was.is_some_and(|(_, told)| told)
                {
                    *how = CallEnd::Stopped;
                }
            }
            self.step([input])?;
        }
        Ok(())
    }

    /// Nothing here waits but the disk; one that refuses ends the program.
    fn carry_out(&mut self, wants: Vec<Want<String>>) -> Result<(), Fault> {
        for want in wants {
            let (agent, happened) = (self.agent.clone(), self.sender());
            match want {
                Want::AskModel { request, .. } => {
                    let line = self.core.line().clone();
                    thread::spawn(move || {
                        let mut end = Input::ModelDone {
                            request,
                            instead: None,
                            ask_again: false,
                        };
                        for piece in agent.model(&line) {
                            let input = match piece {
                                Piece::Text(content) => {
                                    Input::ModelSaid { request, content }
                                }
                                Piece::Call(tool_call) => {
                                    Input::ModelCalled {
                                        request,
                                        tool_call,
                                        decision: None,
                                    }
                                }
                                Piece::Failed => {
                                    end = Input::ModelFailed {
                                        request,
                                        temporary: false,
                                        instead: None,
                                    };
                                    break;
                                }
                            };
                            let _ = happened.send(input);
                        }
                        let _ = happened.send(end);
                    });
                }
                Want::MayCall { question, tool_call } => {
                    let decision = agent.may(&tool_call);
                    happened
                        .send(Input::CallDecided { question, decision })?;
                }
                Want::CommitRows(up_to) => {
                    let row =
                        self.session.commit(up_to).map_err(|why| why.0)?;
                    happened.send(Input::RowsCommitted(row))?;
                }
                Want::CallTool { call, run, .. } => {
                    let (stop, stopped) = mpsc::channel();
                    self.running.insert(call, (stop, false));
                    thread::spawn(move || {
                        let (content, how) = match agent.tool(&run, &stopped)
                        {
                            Ok(content) => (content, CallEnd::Ok),
                            Err(why) => (why, CallEnd::Error),
                        };
                        happened.send(Input::ToolResult {
                            call,
                            content,
                            how,
                        })
                    });
                }
                Want::Cancel(Work::Call(call)) => {
                    if let Some((stop, told)) = self.running.get_mut(&call) {
                        *told = true;
                        let _ = stop.send(());
                    }
                }
                Want::Tell(notice) => agent.notice(&notice),
                _ => {}
            }
        }
        Ok(())
    }
}
