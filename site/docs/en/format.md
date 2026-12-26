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
| open beside | the options | a resume point: another agent in the session of this one, see "Rows" |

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
| `background_text`, `stopped_text`, `halfway_text`, `lost_text` | contents that the model reads of a call that goes on in the background, was stopped before it began, was stopped while it ran and said nothing itself (with `loop`), or was lost with the program; English sentences |
| `rows` | no session. With it, even with an empty list, `commit_rows` comes. The list has the rows that the host has kept |
| `name` | `agent`, the name under which the rows are written |
| `gaps` | false: a number that is missing between the rows is a row that was lost, and `open` fails. True: the host knows that nothing was lost |
| `loop`, `skip_commits` | false: see "The loop" |
| `retry` | false. With `loop`, the model is asked again when it does not answer and that may pass. True, or a map with those of `first` (1000), `longest` (60000) and `in_all` (600000) that are to be others, in milliseconds |

## A resume point and a state

Both are maps with `type` (`resume_point`, `state`), `in_turn`, `line`, `messages` and `open_calls`.

- `line`: the number of the line in use. The first is 1, and each switch counts one on.
- `messages`: the conversation, a list of messages (below).
- `open_calls` in a resume point: calls without an end, maps with `row`, `name`, `run`, `background`. In a state: calls that run or wait, maps with `call`, `id`, `name`, and with the option `loop` `stops`, true, when it was told to stop.
- `unread_events`, only in a resume point: maps with `row`, `content`, `sender`, `kind`, `when`, and `how` for the end of a call.
- `waiting_events`, only in a state: the tags of the events that no turn has taken.

## Parts

**A message**: `role` (`system`, `user`, `assistant`, `tool`); `content`, or `blocks` when it has several parts, a list of pairs `[calls before it, content]`; `calls`, a
list of tool calls; `call_rows`; `tool_call_id`, the call that it answers; `source_rows`. The two lists of rows are there with a session only.

What comes out has three fields more where they say something. `how`: how the call ended that the message tells of, so that a service that wants to know of a failure can be told. `sender`: who says
it, in a message with the role `user` that is not the user's. `call_id`: the call that has ended in the background, in the message that tells of that. The services know no role for the last two, so
they come as `user`, and only these fields tell them from what a person has said. They are made of the rows of a session, also of those that an older Karyo has kept.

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
| `how` of a call | `ok`, `error`, `refused`, `stopped`, `ignored_stop`, `lost`, which only comes out: the program ended while the call ran | `error` |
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
| `model_failed` | `request`, `temporary` (false), `instead` (none), content in the place of what was said; `forget` (false): what was said is taken back, when no call stands in it |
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
| `stop_all` | the turn and every call, those in the background too. The model reads of their ends with the next turn, and is not asked because of them |
| `move_to_background` | `call` |
| `unblock_behind` | `call` |
| `switch_line` | `pieces`: each is `[from, to]` of the line in use, `[from]` up to its end, or a new message; `line` (the one in use): with the number of a line that has been left nothing happens; `keep_turn` (false): the running turn goes on |
| `hold_events` | `let_waiting_join` (false) |
| `release_events` | |
| `pause_turns` | |
| `resume_turns` | |
| `close` | `stop` (false) |

A system prompt is `switch_line` with the pieces `[[0], {"role": "system", "content": ...}]` before the first event.

### With the option `loop`

| Type | Fields |
|---|---|
| `answer` | `want`, and as `input` one of the inputs above; `why` (none), a text: what a request failed of, or why it is not made. After a misuse the want is still open. One that has its answer, or is cancelled, takes no other: nothing happens |
| `taken` | `want`: somebody has it now |
| `started` | `want`, `patience` (5000), milliseconds: work for it has begun |
| `ended` | `want`, `how`: `ok`, `error`, `stopped` (`ok`); `content` (nil), what a tool has brought, or why it or the request failed; `temporary` (false): waiting may help |
| `woke` | `timer` |
| `save` | |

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
| `answer_taken_back` | `request`: what the model has said in it was taken back, as `forget` says, and with `retry` before the request is made again. It stands nowhere any more: a screen that shows it takes it away |

### With the option `loop`

| Type | Fields |
|---|---|
| `commit_refused` | `up_to`; `timer` and `after`, unless the loop goes on without the disk |
| `request_failed` | `why`, a text; `timer` and `after` when it is made again |
| `turn_over` | besides, `why`, a text, when it has failed or the model was not asked |
| `wake` | `timer`, `after`, milliseconds |
| `quiet` | `is_quiet` |

### Events as messages

Without `compose` an event becomes one message. With a sender other than `user` that stands in front: `[ann] ` before a text, `[look has ended] ` for the end of a call. In
front of a list it is the first item, and any other content becomes a list with it.

## The loop

A program that runs an agent has to know which wants are open, tell work to stop, go on without work that does not, and try a refused commit again. With the option
`loop` Karyo does that part, and the program is left with tasks, a clock and the disk. The `Kernel` of TypeScript is made of it, and those of Python and Rust stand on
the same code. Then:

1. A want that needs an answer has a number besides, `want`. Say `taken` when somebody gets it. Give its answer with `answer`.
2. Work of your own, a request or a tool, begins with `started` and ends with `ended`. What the end means follows from the want: a request that ends `ok` is whole, a tool
   has brought its `content`, a call about which nobody said anything is refused. What a tool brings after a `cancel`, `ok` or `error`, is how far it came: the call is `stopped`, and with that `content`. When the end is `stopped` itself, `halfway_text` stands there. When the want had an answer before, the end says nothing more.
3. `cancel` has `want` instead of the numbers of the core. Tell the work to end, and pass over a want that nobody has taken yet. It is no answer: a call that nobody
   has taken or that ends then is `stopped` by itself, and one whose work goes on for longer than its `patience` is `ignored_stop`.
4. `wake`, `commit_refused` and `request_failed` have a `timer`: say `woke` with it after so many milliseconds. One that is not needed any more does nothing.
5. `commit_rows` is answered as always. After `rows_not_committed` it comes again after 1 s, then after twice as long each time, up to 30 s; at once after `commit_again`.
   With `skip_commits` the loop goes on without the disk each time, as after `skip_commit`.
   In the same way a request that failed and that may pass is made again with `retry`: after `first`, then after twice as long each time, up to `longest`, until it has waited for `in_all`. What
   such a request had said is taken back, unless it made a call, and `answer_taken_back` says so. A word of a person ends the wait. Without `retry` and without `wait` the turn fails, and `why` says that nothing asks again.
6. `quiet` says whether anything runs: a turn, a call, work of yours, a commit.
7. At the end say `close` with `stop`, wait until it is quiet, and then `save`: if `commit_rows` comes, it has all that is not kept yet.

## Rows

With `rows` in the options the host keeps the session: where and how is its own affair. `commit_rows` has everything that is not kept yet, a list of maps with `no`,
`name` and `bytes`. Keep the bytes as they are, by their number, a later one in place of an earlier one of the same number. Then say `rows_committed` with the `up_to` of
the want. When it fails, say `rows_not_committed`; the same rows come again with the next `commit_rows`.

The numbers begin with 0, a row that says which format the others have, and have no gaps, whatever `name` a row has. A refused or skipped commit makes none either: its rows
come again with the same numbers.

To go on with a session, give all of its rows to `open`, in any order. Of two with one number the later in the list counts, so a file that is only added to will do. A row that
is missing between others, or cannot be read, fails `open`, and the error names its number. Only rows missing at the end cannot be noticed: to Karyo they are what the
program had not kept yet when it ended. Once the last `commit_rows` of a core that does nothing any more is answered, nothing is left to keep.

A session that Rust or Python has kept can have gaps, because the states of plugins are numbered with the rows. These doors have no states, and open such a session only
with `gaps`: say so when your storage notices itself that a row was lost.

Several agents may have one session, each under a `name` of its own. The first is opened with `open`, each further one beside one that is open, with
`karyo_open_beside` in C and `openBeside` in TypeScript, and with the `rows` that are kept by now. The `commit_rows` of any of them has what all have written. So do one
thing after the other: neither open an agent while rows are written nor write the rows of two at the same time. When the last is gone, begin with `open` again.

What stands in a row is MessagePack too, a map with `type`. A host need not read it.

## A session in one file

`FileStorage` in Rust, Python and Node keeps a session in a file that all three read and write. Numbers are little-endian.

The file begins with 8 bytes: `karyo`, a zero, and the version of this format as 2 bytes, now 1. Behind that stands a record for each commit:

| Bytes | |
|---|---|
| 4 | how many bytes the batch has |
| 4 | the gap: how many bytes before this record are of none |
| 8 | the place of this record in the file |
| 4 | the CRC-32 of the batch |
| 4 | the CRC-32 of the 20 bytes before |
| | the batch: a list in MessagePack, as Karyo writes it (above) |

An item of a batch is a row, `[number, name, bytes]`, or a state, `[name, key, bytes]`. Of two rows with one number, and of two states with one name and key, the later
counts. The format of the rows, which is row 0 at the doors, is the state `["", "format", bytes]`.

The file only grows. Nothing in it is ever changed, and to open it changes nothing.

| What happens | What comes of it |
|---|---|
| the program is killed, or the power fails while a record is written | Bytes that are no whole record are passed over. The next record stands behind them and says so in its gap |
| a record that was whole is damaged later | To open fails, with the place. It is told from the case above because the next record knows of no gap. Damage to the very last record cannot be told from a failure of the power: that commit is missing |
| the disk is full, or refuses | `write` fails, and nothing of the batch stays. The rows are in the session still, and come with the next commit |
| another program has the file open to write | It holds `<file>.lock` beside it, and whoever opens a kernel on the file is refused and told who that is. When a program ends, however that ends, the system lets go of it |
| another program writes all the same | A record counts only when it stands at its own place, right behind what its writer had read. So of two that write at the same moment one wins, and the other's `write` fails then and from then on, until the file is opened again. Whoever only reads disturbs nobody |
| the file is of a later format, or something else | To open fails, and the file stays as it is |

When `write` returns the batch is on the disk itself: it is written with `fdatasync` (`FlushFileBuffers` on Windows, `F_FULLFSYNC` on macOS), and a new file with its
folder. The model does not wait for that, only a call whose row is not there yet. On the SSD of a desktop of 2026 a commit takes 0.25 ms in Rust and Python and 1 ms in
Node; on a hard disk or a cheap card it can be 10 ms and more. The file belongs on a disk of the computer: network drives do not promise that bytes are added at the end.

The lock is held by the system: `flock` on Linux, which Node reaches through the program of that name, the same through `O_EXLOCK` on macOS and the BSDs, and on Windows a file that nobody else may
open to write. What stands in it, the number and the name of the program, is for people; on Windows a program in Node writes that into the stream `who` of the file. The holder removes the file at the
end; one that a killed program has left means nothing. Where the lock cannot be had, on a disk without locks, on a Linux without `flock`, or by Bun on Windows, only the row above protects: nothing is lost, but the
second program learns of it when it writes.

**Which storage?** `FileStorage` needs nothing besides, three languages read it, and a commit survives a failure of the power. `VaultStorage`, in Python, is a KohakuVault
file: take it when other data of your program lies in the same file, when others read the session while it grows, or when plugins set large states often, each of which stays in a
`FileStorage` for good. Its commit takes 0.02 ms and survives the end of the program, but not always that of the power.
It keeps a second program that writes a session out in the same way; whoever reads, or uses other tables of the file, is let in.
A program that has a lock of its own on the file says `VaultStorage(path, lock=False)`.

A page has `PageStorage`: the rows lie in the IndexedDB `karyo` of its site, one entry for each. There the browser says when something is kept, and its locks (`navigator.locks`, in pages with https)
keep a second page out.

## Courses

`courses/*.json` are courses that every door has to pass: what goes in, and what has to come out, field by field and in this order. They have each input and each want at least
once. Those in `courses/loop/` are of cores with the option `loop`. `courses/files/` has a session in one file from each language, and `courses/kernels.md` is about whole
kernels. In JSON, `{"$bytes": "00ff"}` stands for bytes, and `{"$packed": value}` for bytes that hold a packed value.
