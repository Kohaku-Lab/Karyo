---
title: "The written format"
summary: "What goes in and out as bytes, through the C library and WebAssembly."
---

Version 1. What goes into a core and what comes out, as bytes. It is a promise like that of the rows of a session: what is written here stays.
New fields, new words, new inputs, and wants that only come when an option asks for them may be added. Anything else is a new version.

Rust and Python have objects of their own instead, with the same names and fields: `ask_model` here is `AskModel` there. What each means, and what a host has
to do, is in [The duties of a host](host.md); how to change what Karyo does by itself is in [What Karyo decides, and how to choose otherwise](choices.md).

## The bytes

Everything is [MessagePack](https://github.com/msgpack/msgpack/blob/master/spec.md), with these rules:

1. The names of fields are texts. A field that a reader does not know is passed over.
2. A text is UTF-8.
3. Numbers that count something are whole, not negative, and below 2**53, so that a program in JavaScript can hold them.
4. An optional field may be missing or nil.
5. The extension types of MessagePack are not used, nor its timestamp. A time is a text or a number, as you like.
6. Karyo writes every number and every length in the shortest form, and fields in the order given here. It reads any form and any order.

Where this page says *content*, any value may stand: text, a number, bytes, a list, a map. Karyo carries it and gives it back byte for byte, a text in
its shortest form. It looks into it in two cases only: texts that a model writes one after the other are joined, and a sender is put in front of an event (see `compose_messages`).

JSON is for people. `python courses/pack.py show FILE` prints packed bytes as JSON, `python courses/pack.py pack FILE` does the reverse.

## The calls

| Call | Goes in | Comes out |
|---|---|---|
| open | the options, a map; no bytes, or nil, are none | a resume point |
| start | a map, no bytes or nil | a list of wants |
| step | a list of inputs, all of one moment | a list of wants, to be carried out in their order |
| look | | the state |

`start` comes once, right after `open`, and has the core go on by itself with what was not done when the program ended. Without it the model hears of that with the
next turn. Its map: `rerun`, a list of the rows of open calls that are to run again; `tags`, a list of pairs `[row, tag]` that name unread events.

Two things can go wrong. A failure says which input it was, counted from 0 (none when it is not about one of a step), and why, in a sentence for people. In C that is
`karyo_error_at` and `karyo_error`, in TypeScript `at` and `message` of what is thrown.

- **Misuse**: this input cannot have happened. It has changed nothing. Those before it in the list hold, and their wants come out all the same: carry them out. Those behind
  it were not looked at: put the list right and send it again from this place on.
- **Unreadable**: the bytes are not as this page says. Nothing of the list was taken in, and no wants come out. Which input it was is the first that cannot be read.

Bytes that are cut off, damaged, or promise more than is there are unreadable and nothing worse, however deep lists lie in each other. No memory is taken for what is only
promised. Should there still be a fault inside Karyo, that one core ends: C says `KARYO_BROKEN` to every further call, TypeScript throws `Broken`. Open another from its rows.

## Options

| Field | Without it |
|---|---|
| `format` | the version that the host speaks. With a later one than Karyo knows `open` fails |
| `compose`, `wrap_up`, `wait`, `choose` | false: `compose_messages`, `wrap_up_turn`, `wait_for_model` and `choose_events` do not come |
| `background_on_message`, `retry_on_message` | true |
| `background_text`, `stopped_text`, `lost_text` | contents that the model reads; English sentences |
| `rows` | no session. With it, even with an empty list, `commit_rows` comes. The list has the rows that the host has kept |
| `name` | `agent`, the name under which the rows are written |

## A resume point and a state

Both are maps with `type` (`resume_point`, `state`), `in_turn`, `line`, `messages` and `open_calls`.

- `line`: the number of the line in use. The first is 1, and each switch counts one on.
- `messages`: the conversation, a list of messages (below).
- `open_calls` in a resume point: calls without an end, maps with `row`, `name`, `run`, `background`. In a state: calls that run or wait, maps with `call`, `id`, `name`.
- `unread_events`, only in a resume point: maps with `row`, `content`, `sender`, `kind`, `when`, and `how` for the end of a call.
- `waiting_events`, only in a state: the tags of the events that no turn has taken.

## Parts

**A message**: `role` (`system`, `user`, `assistant`, `tool`); `content`, or `blocks` when it has several parts, a list of pairs `[calls before it, content]`; `calls`, a
list of tool calls; `call_rows`; `tool_call_id`, the call that it answers; `source_rows`. The two lists of rows are there with a session only.

**A tool call**, as the model wrote it: `id`, `name`, `args` (content), `extra` (content), which is what the service of the model wants back with it.

**A run**, how a call runs: `name`, `args` (content), `ordered` (false), `background` (false), `notify` (true), `after` (none), a list of ids.

**A decision**: a map with one field, `run` or `refuse` (content, which the model reads). In a `run` here `name` and `args` may be missing; then they are those of the
call. So `{"run": {}}` lets it run as the model wrote it.

**Ids of calls** count within one answer only. No two calls of an answer have the same: the second is a misuse. A later answer may use one again. When a service gives none, make
one yourself, such as `call_1`. An empty text as id is for a call that the model wrote into its text: no message answers it, see "Calls in the text" in [The duties of a host](host.md). `after` names earlier calls of the same answer, those that were refused or have ended too, which nobody waits for; an id that no earlier call of
this answer has is a misuse, also when an older answer had it.

## Words

Where a field has one of a few words, Karyo refuses a word from a host that it does not know. Later versions may add words. When one comes out that you do not know,
take it for the word in the last column.

| Field | Words | One that you do not know is like |
|---|---|---|
| `how` of a call | `ok`, `error`, `refused`, `stopped`, `ignored_stop` | `error` |
| `how` of a turn, or of an event | `ok`, `stopped`, `failed`, `refused`, `suspended`, `dropped` | `failed` |
| `at` | `idle`, `running`, `calls`, `end` | `calls` |
| `kind` | `person`, `drive`, `startup`, `other` | `other` |
| `when` | `shared`, `own_turn`, `no_wake`, `first` | `shared` |

`why` and `role` have words too. The one only goes in; the other gets no more.

## Inputs

Each is a map whose first field is `type`. Fields with a value in brackets may be missing, and mean that then.

| Type | Fields |
|---|---|
| `event` | `content`; `sender` (`user`); `tag`, a text by which you speak of it later; `kind`: `person`, `drive`, `startup`, `other` (`person` from `user`, else `other`); `own_turn` (false), `first` (false), `wakes` (true) |
| `ask_again` | |
| `wake_for` | `tags` |
| `dont_wake_for` | `tags` |
| `drop_event` | `tag`, `stop_turn` (false) |
| `model_said` | `request`, `content` |
| `model_called` | `request`, `tool_call`, `decision` (none: `may_call` comes) |
| `model_done` | `request`, `instead` (none), `ask_again` (false) |
| `model_failed` | `request`, `temporary` (false), `instead` (none), content in the place of what was said |
| `model_not_asked` | `request`, `how`: `ok`, `refused`, `failed`, `suspended` (`refused`) |
| `call_decided` | `question`, `decision` |
| `tool_result` | `call`, `content`, `how`: `ok`, `error`, `stopped`, `ignored_stop` (`ok`) |
| `messages_composed` | `ticket`, `messages`, a list of contents; `background_texts`, a list of contents (none); `also`, tags of events that came meanwhile and that the messages hold too (none); `drop_events` (false): the events say nothing and get no message; `ask_anyway` (false): the model is asked all the same |
| `events_chosen` | `ticket`, `events`, a list of numbers (none) |
| `turn_wrapped_up` | `ticket` |
| `rows_committed` | `up_to` |
| `rows_not_committed` | `up_to` |
| `commit_again` | |
| `skip_commit` | |
| `wait_over` | `request`, `why`: `time`, `person`, `new_model`, `gave_up` (`time`) |
| `stop_turn` | one of `for_event`, a tag, `for_waiting`, `not_needed`, or none |
| `stop_call` | `call` |
| `move_to_background` | `call` |
| `unblock_behind` | `call` |
| `switch_line` | `pieces`: each is `[from, to]` of the line in use, `[from]` up to its end, or a new message; `line` (the one in use): with the number of a line that has been left nothing happens; `keep_turn` (false): the running turn goes on |
| `hold_events` | `let_waiting_join` (false) |
| `release_events` | |
| `pause_turns` | |
| `resume_turns` | |
| `close` | `stop` (false) |

A system prompt is `switch_line` with the pieces `[[0], {"role": "system", "content": ...}]` before the first event.

## Wants

Each is a map whose first field is `type`. Those above the notices have to be carried out. A host passes over a type that it does not know: a new one that needs an answer
only comes when an option has asked for it.

| Type | Fields |
|---|---|
| `ask_model` | `request`, `new_input`, `half_answer`, `line`, `messages`: the whole conversation |
| `may_call` | `question`, `tool_call` |
| `call_tool` | `call`, `id`, `run` |
| `cancel` | one of `request`, `call`, `wait`, `question` |
| `compose_messages` | `ticket`; `events`, maps with `content`, `sender`, `tag`, and for the end of a call `call` and `how`; `now_in_background`, calls; `cut_requests`, contents; `busy` |
| `choose_events` | `ticket`; `at`: `idle`, `running`, `calls`, `end`; `events`, maps with `event`, the number for `events_chosen`, the fields above, `kind` and `when`: `shared`, `own_turn`, `no_wake` |
| `commit_rows` | `up_to`, `rows` (below) |
| `wrap_up_turn` | `ticket`, `how`, `background`, calls |
| `wait_for_model` | `request` |
| `turn_began` | |
| `call_waits` | `call`, `behind` |
| `call_in_background` | `call`, `still_blocks` |
| `turn_over` | `how`: `ok`, `stopped`, `failed`, `refused`, `suspended` |
| `event_settled` | `tag`, `how`: the same, or `dropped`. Events without a tag have none |
| `line_switched` | `line` |

Without `compose` an event becomes one message. With a sender other than `user` that stands in front: `[ann] ` before a text, `[look has ended] ` for the end of a call. In
front of a list it is the first item, and any other content becomes a list with it.

## Rows

With `rows` in the options the host keeps the session: where and how is its own affair. `commit_rows` has everything that is not kept yet, a list of maps with `no`,
`name` and `bytes`. Keep the bytes as they are, by their number, a later one in place of an earlier one of the same number. Then say `rows_committed` with the `up_to` of
the want. When it fails, say `rows_not_committed`; the same rows come again with the next `commit_rows`.

The numbers begin with 0, a row that says which format the others have, and have no gaps, whatever `name` a row has. A refused or skipped commit makes none either: its rows
come again with the same numbers.

To go on with a session, give all of its rows to `open`, in any order. Of two with one number the later in the list counts, so a file that is only added to will do. A row that
is missing between others, or cannot be read, fails `open`, and the error names its number. Only rows missing at the end cannot be noticed: to Karyo they are what the
program had not kept yet when it ended. Once the last `commit_rows` of a core that does nothing any more is answered, nothing is left to keep.

A session that Rust or Python has kept in a storage of their own can have gaps, because the states of plugins are numbered with the rows. These doors have no states, and do
not open such a session.

One session belongs to one open core. For several agents, keep a session for each.

What stands in a row is MessagePack too, a map with `type`. A host need not read it.

## Courses

`courses/*.json` are courses that every door has to pass: what goes in, and what has to come out, field by field and in this order. They have each input and each want at least
once. In JSON, `{"$bytes": "00ff"}` stands for bytes, and `{"$packed": value}` for bytes that hold a packed value.
