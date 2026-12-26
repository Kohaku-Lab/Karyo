//! What goes into a core and what comes out, as Python classes.

use pyo3::prelude::*;

use super::conversation::PyLine;
use super::vocab::classes;
pub(crate) use super::vocab::{Event, Refuse, Run, ToolCall};

classes! {
    /// Answer the end of the line once more.
    AskAgain {} ();
    /// Events that came with `wakes=False` open a turn now.
    WakeFor { tags: Vec<PyObject> } (tags);
    /// These open no turn; the next one takes them along.
    DontWakeFor { tags: Vec<PyObject> } (tags);
    /// Drop the event if no turn has it. `stop_turn`: when one has it, stop that turn.
    DropEvent { tag: PyObject, stop_turn: bool } (tag, stop_turn = false);
    /// The next piece of the answer.
    ModelSaid { request: u64, content: PyObject } (request, content);
    /// The model wrote a call. `decision` is a `Run` or a `Refuse`. Without it the core asks with
    /// `MayCall`, and what comes behind waits for that.
    ModelCalled {
        request: u64, tool_call: Py<ToolCall>, decision: Option<PyObject>,
    } (request, tool_call, decision = None);
    /// What becomes of the call of a `MayCall`: a `Run` or a `Refuse`.
    CallDecided { question: u64, decision: PyObject } (question, decision);
    /// The answer is whole.
    ModelDone {
        request: u64, instead: Option<PyObject>, ask_again: bool,
    } (request, instead = None, ask_again = false);
    /// The request failed. `temporary`: waiting may help. `instead` replaces what was said.
    /// `forget`: what was said is taken back, when no call stands in it.
    ModelFailed {
        request: u64, temporary: bool, instead: Option<PyObject>, forget: bool,
    } (request, temporary = false, instead = None, forget = false);
    /// The turn ends so: ok when there is nothing left to do, refused, failed, or suspended when
    /// it goes on in a later one.
    ModelNotAsked { request: u64, how: String } (request, how = "refused".into());
    /// `how`: ok, error, stopped or ignored_stop.
    ToolResult {
        call: u64, content: PyObject, how: String,
    } (call, content, how = String::from("ok"));
    /// `messages` for the events of a `ComposeMessages`, `background_texts` for the calls that are
    /// in the background now. `drop_events`: the events say nothing and get no message.
    /// `also`: the tags of events that still waited and that these messages hold too.
    /// `ask_anyway`: the model is asked also when no message was written.
    MessagesComposed {
        ticket: u64, messages: Vec<PyObject>, background_texts: Vec<PyObject>, drop_events: bool,
        also: Vec<PyObject>, ask_anyway: bool,
    } (
        ticket, messages, background_texts = Vec::new(), drop_events = false, also = Vec::new(),
        ask_anyway = false
    );
    /// The answer to a `ChooseEvents`: the numbers of the events that are taken in, in this order.
    EventsChosen { ticket: u64, events: Vec<u64> } (ticket, events = Vec::new());
    TurnWrappedUp { ticket: u64 } (ticket);
    RowsCommitted { up_to: u64 } (up_to);
    /// The disk refused, and `why`. Calls wait until `CommitAgain` or `SkipCommit`.
    RowsNotCommitted { up_to: u64, why: String } (up_to, why = String::new());
    /// Try again to put on disk what it refused.
    CommitAgain {} ();
    /// Go on although these rows are not on disk. They go there with the next commit.
    SkipCommit {} ();
    /// `why`: time, person, new_model or gave_up.
    WaitOver { request: u64, why: String } (request, why = String::from("time"));
    /// `for_event`: the tag of an event that the turn makes way for. `for_waiting`: the same for
    /// all that waits. `not_needed`: nobody waits for the result.
    StopTurn {
        for_event: Option<PyObject>, for_waiting: bool, not_needed: bool,
    } (for_event = None, for_waiting = false, not_needed = false);
    StopCall { call: u64 } (call);
    /// Stop the turn and every call, those in the background too. The model reads of their ends
    /// with the next turn, and is not asked because of them.
    StopAll {} ();
    MoveToBackground { call: u64 } (call);
    /// The calls behind this one wait no longer.
    UnblockBehind { call: u64 } (call);
    /// Go on with this line: one that was grown from the present one, or with `any_origin` any
    /// line. When the core has left the line it was grown from, nothing happens.
    /// `keep_turn`: the running turn goes on, whatever the line ends with.
    SwitchLine {
        line: Py<PyLine>, any_origin: bool, keep_turn: bool,
    } (line, any_origin = false, keep_turn = false);
    /// No turn opens. `let_waiting_join`: what is there may still join the running one.
    HoldEvents { let_waiting_join: bool } (let_waiting_join = false);
    ReleaseEvents {} ();
    /// Turns wait until `ResumeTurns`; the running one goes on.
    PauseTurns {} ();
    ResumeTurns {} ();
    Close { stop: bool } (stop = false);

    /// Send the line to the model. `new_input`: something was said since the last request.
    /// `half_answer`: the line ends with half an answer, which goes on.
    AskModel {
        request: u64, line: Py<PyLine>, new_input: bool, half_answer: bool,
    } (request, line, new_input, half_answer);
    /// May this call run, and how?
    MayCall { question: u64, tool_call: Py<ToolCall> } (question, tool_call);
    /// Run this. `id` is what the model calls it.
    CallTool { call: u64, id: String, run: Py<Run> } (call, id, run);
    /// End a request, a call or a wait, or take back a question about a call.
    Cancel {
        request: Option<u64>, call: Option<u64>, wait: Option<u64>, question: Option<u64>,
    } (request = None, call = None, wait = None, question = None);
    /// Make the messages of these events, and the texts of the calls that are in the background
    /// now. `cut_requests`: what a stop left unfinished.
    ComposeMessages {
        ticket: u64, events: Vec<Py<TurnEvent>>, now_in_background: Vec<u64>,
        cut_requests: Vec<PyObject>, busy: bool,
    } (ticket, events, now_in_background, cut_requests, busy);
    /// Which of these are taken in here? What is not chosen waits on. `at`: idle, when no turn
    /// runs; running, when a person has spoken while calls run, which go on in the background if
    /// something is taken; calls, when those of an answer are over and the model is asked next; end, when the
    /// turn would end.
    ChooseEvents {
        ticket: u64, at: String, events: Vec<Py<WaitingEvent>>,
    } (ticket, at, events);
    /// Have the rows up to this one written.
    CommitRows { up_to: u64 } (up_to);
    /// The turn is about to end. `background`: calls in the background that have not ended.
    WrapUpTurn {
        ticket: u64, how: String, background: Vec<u64>,
    } (ticket, how, background);
    /// Wait for the service of the model.
    WaitForModel { request: u64 } (request);
    TurnBegan {} ();
    CallWaits { call: u64, behind: u64 } (call, behind);
    /// A call goes on in the background. `still_blocks`: those behind it still wait.
    CallInBackground { call: u64, still_blocks: bool } (call, still_blocks);
    TurnOver { how: String } (how);
    /// The turn that took the event `tag` has ended.
    EventSettled { tag: Option<PyObject>, how: String } (tag, how);
    /// Another line is in use.
    LineSwitched { line: u64 } (line);
    /// What the model has said in this request was taken back, as before the request is made
    /// again. It stands nowhere any more: a screen that shows it takes it away.
    AnswerTakenBack { request: u64 } (request);

    /// An event that no turn has taken. `event`: its number, for `EventsChosen`. `when`: shared,
    /// own_turn or no_wake.
    WaitingEvent {
        event: u64, content: PyObject, sender: String, tag: Option<PyObject>, call: Option<u64>,
        how: Option<String>, kind: String, when: String,
    } (event, content, sender, tag, call, how, kind, when);

    /// An event as a turn takes it. `call` and `how`: the end of a call, whose name is `sender`.
    TurnEvent {
        content: PyObject, sender: String, tag: Option<PyObject>, call: Option<u64>,
        how: Option<String>,
    } (content, sender, tag = None, call = None, how = None);
}
