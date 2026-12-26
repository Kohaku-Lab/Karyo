---
title: "The duties of a host"
summary: "What a host has to do, in which order, and what it must never do."
---

A host is what stands around a `Core`: it carries wants to the model, the tools and the disk, and brings back what came of
them. `Kernel` is one: for asyncio in Python, for JavaScript, and in Rust for threads or any async runtime. This is for whoever writes another. Who uses `Kernel` need
not read it. Much of what follows, all that needs no clock and no tasks, is done already in `karyo::creature::host` for Rust, and with the option `loop` for the doors that take
bytes: "The loop" in [The written format](format.md).
The names here are those of Rust and Python.

```
wants = core.start()                 # once, after opening
while the program runs:
    carry out every want, in order   # none of them may be left out
    wants = core.step(inputs)        # as soon as something came of one, or somebody said something
```

The names tell the direction. A verb in front is something to do: `AskModel`, `StopTurn`. A noun in front is something that
has happened: `ModelDone`, `RowsCommitted`, `TurnOver`.

Every want, input and notice has one name, written as each language writes it:

| | Python (`karyo.creature.core`) | TypeScript, and maps for C | Rust |
|---|---|---|---|
| Open | `Core(choose=True)`, `Core.open(session, "agent")` | `(await load()).open({ choose: true })` | `Core::new(point, record, texts, options)` |
| Step | `core.step(one, other)` | `core.step(one, other)` | `core.step(one)`, `core.step_all([one, other])` |
| A want | `case MayCall(question, tool_call):` | `{ type: "may_call", question, tool_call }` | `Want::MayCall { question, tool_call }` |
| An input | `ToolResult(call, content, "ignored_stop")` | `{ type: "tool_result", call, content, how: "ignored_stop" }` | `Input::ToolResult { call, content, how: CallEnd::IgnoredStop }` |
| A notice | `TurnOver(how)` | `{ type: "turn_over", how }` | `Want::Tell(Notice::TurnOver(how))` |
| A decision | `CallDecided(question, Refuse(why))` | `{ type: "call_decided", question, decision: { refuse: why } }` | `Input::CallDecided { question, decision: Decision::Refuse(why) }` |

[The written format](format.md) lists the fields of each with their defaults, as TypeScript and C take them. In Rust a field without a default is written out.

## What each want asks

| Want | What to do | What to answer | Without an answer |
|---|---|---|---|
| `AskModel(request, line)` | send the line to the model | `ModelSaid` and `ModelCalled`, piece by piece as they come, then once `ModelDone` or `ModelFailed`. Or, before the first piece, `ModelNotAsked` | the turn never ends, unless it is stopped |
| `MayCall(question, call)` | decide, at once or after asking somebody | once `CallDecided` with a `Run` or a `Refuse` | everything that the model wrote behind this call waits |
| `CallTool(call, id, run)` | start the tool | once `ToolResult` | the turn waits, and after a stop no other turn begins |
| `Cancel(request=)`, `Cancel(question=)`, `Cancel(wait=)` | end it | nothing | |
| `Cancel(call=)` | tell the tool to stop | its `ToolResult` all the same: `stopped`, or `ok` if it was quicker | no other turn begins |
| `CommitRows(up_to)` | put the rows up to this one on disk, beside everything else | `RowsCommitted(up_to)` or `RowsNotCommitted(up_to)` | calls whose rows wait never begin |
| `ComposeMessages(ticket, ...)`, only with `compose` | make the messages for these events | `MessagesComposed`: at least one message if there were events, unless you say `drop_events` because they say nothing (then the model is asked only if the line owes an answer, or with `ask_anyway`), and one text for each of `now_in_background`. What came meanwhile can stand in them too: name it in `also` | the turn stands still |
| `ChooseEvents(ticket, at, events)`, only with `choose` | say which of these the turn takes in: a person has spoken while calls run (`running`; they go to the background if something is taken), the calls of an answer are over (`calls`), the turn would end (`end`), or none runs (`idle`) | once `EventsChosen(ticket, numbers)`, also with none; a turn goes on or ends then | the turn stands still, and none opens; at `running` it goes on when the calls are over |
| `WrapUpTurn(ticket, ...)`, only with `wrap_up` | what belongs to the end of a turn | `TurnWrappedUp(ticket)` | no other turn begins |
| `WaitForModel(request)`, only with `wait` | wait until the service is there again | `WaitOver(request, why)` | the turn stands still, until a person says something (not with `retry_on_message=False`) or it is stopped |

These only say what goes on, and nobody has to answer: `TurnBegan`, `TurnOver(how)`, `CallWaits(call, behind)`,
`CallInBackground(call)`, `EventSettled(tag, how)`, `LineSwitched(line)`, `AnswerTakenBack(request)`: what the model has said in this request stands nowhere any more, for you said `forget`. Whoever waits for the turn of an event has to be told as well when you
end without one: `Kernel` says `suspended`. In Python all of these are in `karyo.creature.core`. Those that need an answer, and `TurnOver`, have a namesake in `karyo.creature`, which `Kernel` gives and which has its answers on it.

What each default is and how to have it otherwise stands in [What Karyo decides, and how to choose otherwise](choices.md).

## What you may say at any time

| Say | What it does |
|---|---|
| `Event(content, sender, tag=)` | somebody said something. `own_turn`, `first` and `wakes=False` say how it comes into a turn |
| `DropEvent(tag)` | takes it back; with `stop_turn` it stops the turn that has it |
| `WakeFor(tags)`, `DontWakeFor(tags)` | whether events that wait open a turn |
| `HoldEvents()`, `ReleaseEvents()` | no turn takes an event until then |
| `PauseTurns()`, `ResumeTurns()` | no turn opens until then; the running one goes on |
| `StopTurn()`, `StopCall(call)` | end the turn, or one call. `for_event`, `for_waiting` and `not_needed` say for what |
| `StopAll()` | end the turn and every call, those in the background too, and ask nobody because of their ends |
| `MoveToBackground(call)`, `UnblockBehind(call)` | the turn, or the calls behind it, wait for it no longer |
| `SwitchLine(line)`, `AskAgain()` | go on with another line; have its end answered once more. With `keep_turn` the running turn goes on, as when you shorten the line for the request that is wanted |
| `CommitAgain()`, `SkipCommit()` | what follows after a refused commit |
| `Close(stop=)` | no turn opens any more |

## Order

1. Carry out the wants of a step in the order of the list, and those of the next step behind them. A step that is taken while
   wants are carried out does not overtake what is left of them.
2. One step at a time. A core has no lock.
3. Start a `CallTool` at once. Whatever waits between the want and the start, waits where a stop does not see it: the tool
   would run although it was cancelled. What has to be asked before belongs to `MayCall`.
4. Do not wait for one thing before beginning the next. A request, several calls and a commit are under way at the same time.
5. Give the pieces of an answer on as they come, in their order. A call that the model has written begins while it writes on.
6. What belongs to one moment goes in with one step: `step(SwitchLine(line), Event("something else"))` is an edit. In two steps
   a turn can open between them with something that was waiting.

## Calls in the text

A model without calls of its own writes them into its answer, and you find them there. Give them in with an empty `id`:
`ModelCalled(request, ToolCall("", name, args))`. The message of the model then says only its text. No message answers such
a call by itself: when the turn has waited for all of them, their ends come with `ComposeMessages`, together with whatever
else was said, and you write one message for all or one for each. A call that goes to the background is named in
`now_in_background`; say so in a message, for its text among the `background_texts` is not used. What ends after a stop is a
message of the user, in the words of its `ToolResult`.

## Never

- **Never say `RowsCommitted` when it is not so.** Say `RowsNotCommitted(up_to)`. Then no call begins whose row is not on disk,
  the model goes on writing, and you decide: `CommitAgain` brings a new `CommitRows`; `SkipCommit` lets these calls begin
  without a record. The rows are in the session either way and go to the disk with the next commit that succeeds.
  "On disk" is what your storage promises. A `FileStorage` keeps what was committed also when the power fails. A `VaultStorage` keeps what was committed when the program is killed. When the
  power fails or the system crashes, the last commits may be missing; the file stays whole.
- **Never run a call twice.** After a restart the core asks for a `CallTool` again only if you have set `rerun` for it in the
  `ResumePoint`, because it does nothing twice, such as a question to the user. All others are told to the model as lost, and their messages have `how="lost"`.
- **Never have two cores write under one name.** `session.writer(name)` refuses the second.
- **Never change a content that you have given in.** Grow a line with `line[3].changed(content=...)` instead: it still counts as the same message. The core holds the object itself. In Python that may be an object of your
  own class: with a method `__content__()` it says what it is as text, numbers, lists and dicts, and a session keeps that.

## What comes too late, twice, or not at all

- A number that is over is ignored: a piece of a request that was cancelled, a second `ToolResult`, a second `CallDecided`.
- A number that never was, one id for two calls of an answer, a line that does not fit, a call `after` one that is not in the answer: `Misuse`. Nothing has changed by it, and
  it says what went in last. It is a fault of the host.
- Several things in one step hold up to the one that does not fit. The error says which it was (`at`, counted from 0) and has
  the wants of those before it: carry them out. What stood behind it was not looked at: say it again.

## Time

There is no clock inside. These are yours, with any limit you like:

| When | Say |
|---|---|
| a tool was told to stop and does not | `ToolResult(call, ..., "ignored_stop")`: nobody waits for it any more. When it does end, a second `ToolResult` is allowed |
| a call holds up the ordered calls behind it for too long | `UnblockBehind(call)` |
| a call takes long and the turn should go on | `MoveToBackground(call)` |
| the time has come for an event that was to wake nobody | `WakeFor(tags)` |
| the service was away | `WaitOver(request, "time")`, or `"gave_up"` |
| the disk refused | `CommitAgain()`, after a while |

## After a restart

1. Open the session. `session.resume_point(name)` says where to go on.
2. Set `rerun` for the open calls whose end is still awaited, and a `tag` for unread events that you want to speak of.
3. Make the core with the resume point and the writer of that name, and call `start()`. A turn that had not ended goes on, one
   that was stopped does not. Without `start()` nothing begins by itself, and the model hears what was lost with the next turn.
