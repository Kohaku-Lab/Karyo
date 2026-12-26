---
title: "What Karyo decides, and how to choose otherwise"
summary: "What Karyo does unless you say otherwise, and how to say it."
---

Karyo has no opinion on what an agent is. It keeps the order of a turn and has a default for each decision, so that the smallest agent is short.
Every default can be changed: with an option, with a word that you say at the right moment, or by answering a want differently.
Options are those of `Kernel(...)` and `Core(...)`. A name with a capital that is no want is an input: `kernel.step(PauseTurns())`, from `karyo.creature.core`.

Three programs show how far that goes, each in the way of a known agent. At their heads stands what was compared with what, and what differs:
`examples/in_the_way_of_pi.py`, `examples/in_the_way_of_claude_code.py`, `examples/in_the_way_of_agy.py`.

## In your language

The tables below speak Python. The other two have the same words:

| | Python | TypeScript | Rust |
|---|---|---|---|
| An option | `Kernel(choose=True)` | `Kernel.open({ choose: true })` | `Kernel::builder().options(Options { choose: true, ..Options::default() })` |
| What the model reads | `Kernel(lost_text="gone")` | `Kernel.open({ lost_text: "gone" })` | `Builder::new(Texts { lost_text: "gone".into(), ..Texts::default() })` |
| Where it is kept | `Kernel(session, "agent")` | `Kernel.open({ storage, name: "agent" })` | `Kernel::builder().session(&session, "agent")` |
| Ask again | `Kernel(retry=Retry(first=2))` | `Kernel.open({ retry: { first: 2000 } })` | `.retry(Retry { first: Duration::from_secs(2), ..Retry::default() })` |
| Call again after a restart | `Kernel(session, rerun=lambda run: run.name == "ask")` | `rerun: (run) => run.name === "ask"` | `.rerun(\|one\| one.run.name == "ask")` |
| Not begin by itself | `Kernel(session, start=False)` | `start: false` | `.starts(false)` |
| Go on without the disk | `Kernel(session, skip_commits=True)`, `commit_again()`, `skip_commit()` | `skip_commits: true`, `commitAgain()`, `skipCommit()` | `.skip_commits(true)`, `commit_again()`, `skip_commit()` |
| Hear what happens besides | `Kernel(on_notice=show)` | `on_notice: show` | `.on_news(show)` |
| Say something | `kernel.put("Hi.", sender="ann", own_turn=True)` | `kernel.put("Hi.", { sender: "ann", own_turn: true })` | `kernel.put(Event::new("Hi.").from("ann").when(When::OwnTurn))` |
| Take it back | `kernel.drop(turn, stop=True)` | `kernel.drop(turn, { stop: true })` | `kernel.drop_event(turn.tag(), true)` |
| Stop | `kernel.stop()`, `stop(one)`, `stop_all()` | `kernel.stop()`, `stop(one)`, `stopAll()` | `kernel.stop()`, `stop_call(one)`, `stop_all()` |
| Into the background | `kernel.to_background(one)` | `kernel.toBackground(one)` | `kernel.to_background(one)` |
| An input | `kernel.step(PauseTurns())` | `kernel.step({ type: "pause_turns" })` | `kernel.step([Input::PauseTurns])` |
| Have it done | `want.start(work, patience=1)` | `want.start(work, { patience: 1000 })` | `want.start(work)`, a future; `want.start_thread(work)`, a function |
| `MayCall`: how it runs | `want.run(ordered=True, after=["a"])`, `background=True`, `notify=False` | `want.run({ ordered: true, after: ["a"] })`, `background: true`, `notify: false` | `want.ordered(true).after(["a"]).run()`, `.background(true)`, `.notify(false)` |
| `MayCall`: another tool | `want.run("search", {"limit": 5})` | `want.run({ name: "search", args: { limit: 5 } })` | `want.with_name("search").with_args("5").run()` |
| `AskModel`: not at all | `want.skip()`, `refuse()`, `refuse(suspend=True)` | `want.skip()`, `refuse()`, `refuse({ suspend: true })` | `want.skip()`, `refuse()`, `suspend()` |
| `AskModel`: once more | `want.end(ask_again=True)` | `want.end({ ask_again: true })` | `want.done(None, true)` |
| `AskModel`: it failed | `want.fail(why, temporary=True)` | `want.fail(why, { temporary: true })` | `want.fail(Failed::for_now(why), None)` |
| `ChooseEvents` | `want.take(*events)` | `want.take(...events)` | `want.take(numbers)`, `take_all()` |
| `ComposeMessages` | `want.write("one text")` | `want.write(["one text"])` | `want.write(["one text".into()])` |
| `WrapUpTurn`, `WaitForModel` | `want.done()`, `want.over("time")` | `want.done()`, `want.over("time")` | `want.done()`, `want.over(WaitEnd::Time)` |

In TypeScript a want is known by `want.type`, `"may_call"` for `MayCall`, and times are milliseconds. In Rust it is `Want::MayCall(want)`.

## When something that was said is heard

| Decision | By default | Otherwise |
|---|---|---|
| when a waiting event joins a running turn | when the calls of an answer are over, and when the turn would end; all of them at once | `choose=True`: `ChooseEvents` asks at each of these moments, and you `take` some, in your order. What you leave out waits on and has no effect until you take it. So messages go one at a time, or some only at the end. Not asked about is what was put `first`, and what a stop has made way for |
| what opens a turn | all that waits, but one with a turn of its own is alone | `choose=True` with `at="idle"`; or `own_turn`, `wakes=False`, `WakeFor`, `DontWakeFor` for one event |
| that a turn opens at once | yes | `PauseTurns`, `HoldEvents` |
| what a person's word does to calls that run | they go on in the background, and the word is heard at once | `background_on_message=False`: it waits for them. With `choose=True` you are asked, `at="running"`, and they go only if you take something. `kernel.to_background(call)` for a single one, whenever you like |
| what it does while the model's service is away | the wait ends and the model is asked again | `retry_on_message=False` |
| how events become messages | each is one, with its sender in front | `compose=True`: `ComposeMessages` has you write them, one for each or one for all |

## Which calls run, and when

| Decision | By default | Otherwise |
|---|---|---|
| whether a call may run | `MayCall` asks you, always | |
| when it begins | as soon as you allow it, while the model still writes | allow it later, such as when the answer is whole. What the model wrote behind it waits so long |
| what runs together | everything | `ordered=True`: one after the other among such calls. `after=[ids]`: behind these calls of the same answer. With the two any order can be said: all in a row, readers together and writers alone, a graph |
| whether the turn waits for a call | yes | `background=True`, or `kernel.to_background(call)` later |
| whether a call waits for its record on disk | with a session, yes | `skip_commits=True`: it begins all the same, and the record goes to the disk when that takes it again |
| what happens when the disk refuses | `Kernel` tries again after 1 s, then after twice as long each time, up to 30 s | `commit_again()` at once, `skip_commit()` for this time; without `Kernel` all of it is yours |
| what goes on while a call waits for permission | nothing that was written behind it begins, and a new message is read after the decision | allow the call at once and [ask inside the tool](rules.md#while-somebody-is-asked) |

## How a turn goes on and ends

| Decision | By default | Otherwise |
|---|---|---|
| after calls the model is asked again | yes | `AskModel.skip()` ends the turn as `ok`, `refuse()` as `refused`; with `suspend=True` it goes on later |
| after an answer without calls the turn ends | yes | `ModelDone(ask_again=True)`; an event taken at `at="end"` |
| when the model fails | what it had written stays, the turn ends as `failed` | `retry=True`: the kernel asks again by itself, after 1 s, 2 s, 4 s and so on for ten minutes, or as a `Retry` says, and takes a half answer back, which the notice `AnswerTakenBack` tells a screen. `wait=True`: `WaitForModel` asks you to wait, and the model goes on behind its half answer. Both only when waiting may help: an `OSError`, a lost line of httpx, aiohttp and the clients made of them, a `status_code` as below, and `Temporary` in Python; `io::Error` and `Failed::for_now` in Rust; in TypeScript a line that `fetch` has lost, a time that ran out, whatever has a `status` of 408, 409, 425, 429 or 500 and more, so `throw answer`, and `Temporary` for the rest. `fail(why, temporary=)` decides it by yourself |
| what happens before the end | nothing | `wrap_up=True`: `WrapUpTurn` waits for you |

## What a stop does

| Decision | By default | Otherwise |
|---|---|---|
| calls of the turn | are told to stop | `kernel.to_background()` first |
| calls in the background | go on, and `kernel.stop()` gives them back | `kernel.stop_all()`, or `kernel.stop(one)` for one of them |
| what waits | opens the next turn. Only events of the kind `drive` are dropped: those by which an agent wakes itself | `kernel.drop(...)`, `PauseTurns`; or give them another `kind` |
| half an answer | stays in the conversation, with the calls in it, each of which has an answer | `SwitchLine` to a line without it |
| a call that does not stop | the next turn waits for it | `ToolResult(call, content, "ignored_stop")` whenever you like; `Kernel` says so after 5 s, `start(patience=)` |
| that a stop made way for something else | the next message of a person can name what was left undone, with `compose=True` | without it nothing is said |

## What the model reads

| Decision | By default | Otherwise |
|---|---|---|
| a call that goes on in the background | `background_text` | the option, or `compose=True` for a text per call |
| a call that was stopped before it began, also while you were deciding about it | `stopped_text`, with `how` `stopped` | the option |
| a call that was stopped while it ran | what the tool still says: whatever it returns or raises after the stop is how far it came. `halfway_text` when it says nothing. `how` is `stopped` each time | the option |
| a call that ran when the program ended | `lost_text`, with `how` `lost` | the option; `rerun` has it run again |
| the end of a call in the background | an event of its own, which opens a turn | `notify=False`, and an `Event` of your own if you want one |

## Where the conversation goes on

| Decision | By default | Otherwise |
|---|---|---|
| after an edit | the new turn begins at once. Only its first ordered call waits for an ordered one of the old line that still runs | `UnblockBehind(call)` |
| calls of the old line | are stopped, their results are not read | one in the background goes on when the new line still has the message that made it |
| what waited before the edit | is heard after it | `kernel.drop(...)` |

## What cannot be chosen

| Rule | Why |
|---|---|
| the model is never asked while a call has no answer | the services refuse such a conversation |
| the answers to calls stand directly behind the message that has them | the same |
| one turn at a time | a conversation is one line. Two lines are two kernels, in one session if you like |
| a call has one result, and the model reads it once | whoever reads the conversation has to be able to rely on it |
| an answer is taken in the order in which it is written | the rows of a session are in that order, and a restart reads them so |
