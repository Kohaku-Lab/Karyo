# Changelog

What changed for somebody who uses Karyo, the newest first. While the first number is 0, a change of the second one
may ask you to change your program, and says so here.

## Not released yet

- On Linux and macOS, in Rust and Python, a single write to a session file waits a moment for another one that is under way, up to 0.2 s, as it does on Windows and in Node.
  Before, the program that writes could be refused because another one just tried to. No row was lost or mixed: such a write said that it had failed.
  A kernel that is opened directly after another one of the same file was killed waits in the same way.

## 0.2.0

The loop that Python had is there for TypeScript and Rust too. A session of 0.1 opens as it is, and 0.1 reads one that 0.2 has written.

**From 0.1, in Python**

1. Whoever waits for what `put` gives back, or matches it, meets `"suspended"` now, when the kernel is closed or killed while the event waits.
2. Two programs that write to one `VaultStorage`: the second gets an `OSError`. When yours has a lock of its own on the file, say `VaultStorage(path, lock=False)`.
3. `ModelDidNotAnswer` is `RequestFailed`, for your own code may have failed too; it has the exception, as `fault`.
4. A call that was running when the program ended has `how="lost"` in its message, not `"stopped"`. One that was stopped while `MayCall` was open stays in the conversation, with
   `stopped_text` for an answer, as `docs/choices.md` always had it.
5. What a tool returns or raises after it was told to stop is the result of a call with `how="stopped"`; it was `ok` or `error`. One that says nothing has `halfway_text`, and `stopped_text` is
   left to calls that never began.
6. `kernel.open_calls` and `stop()` give a `RunningCall` with `call`, `id` and `name`. It is still a tuple of the three.
7. `kill()` frees the name in the session at once, and after a `Misuse` from `kernel.step(...)` what stood before the wrong input holds: do not give it again.

**From 0.1, in TypeScript**

1. A program that uses `Core` works as before; new ones begin with `Kernel`.
2. `ToolCall` is a class: `new ToolCall(id, name, args)`. A plain object with the same fields goes in as before, also where its type is written.
3. The wants of a `Core` are the same, with `answer_taken_back` for one who says `forget`; `how` of a call can be `lost`, and one that was stopped before you had decided about it stays,
   with `stopped_text` for an answer.

**From 0.1, in Rust**

1. Rust 1.89 is the oldest that builds it (1.87 before).
2. `NameTaken` is `NoWriter::NameTaken`, beside `NoWriter::Storage` for a storage that lets nobody write.
3. New fields: `forget` in `Input::ModelFailed`, `no_wake` in `Row::CallEnded`, how a call ended as the fourth of `ResumePoint::ended_calls` and of `Message::answer`; and `Input::StopAll`, `Notice::AnswerTakenBack`, `CallEnd::Lost` and `Texts::halfway_text`.

**What is new**

- TypeScript and Rust have a `Kernel` with its loop, as Python has: `for await (const want of kernel)`, and `for want in &kernel` or `kernel.next().await`.
  The three are tried against each other. For C and every other language the option `loop` does that part of the work.
- `FileStorage` keeps a session in one file, for Rust, Python and Node, which read each other's. A commit is on the disk itself, also when
  the power fails. While one program writes to it a second one is refused, until the first has ended or was killed, in Deno too. `PageStorage` keeps one in the IndexedDB of a browser.
- In TypeScript and C several agents can share a session, as in Python and Rust.
- `want.start(tools)` runs the tool that the model named, with the arguments that it wrote, from all that you give. A wrong name or argument is told to the model, and no longer ends your loop.
- What goes wrong is told to the program too, with the exception itself: `RequestFailed`, `WorkFailed` for a tool or other work, `TurnOver.fault`. Python writes the traceback to the log.
- `AnswerTakenBack` says that half an answer is gone because the request is made again.
- `stop` takes what it gives back, a `CallTool`, a number, or the id that the model gave the call. One that is over needs nothing.
- **Changed:** what `put` gives back is told `suspended` when the kernel is closed or killed. In Python it waited for ever.
- **Changed:** when something in `kernel.step(...)` does not fit, what stood before it holds, as with `Core`. In Python its wants were lost.
- `retry=True` asks the model again when it does not answer and that may pass, and `Retry` says when. A turn that failed says why: `TurnOver` has `why`.
- `stop()` gives back the calls that go on in the background, and `stop_all()` stops those too.
- A message has `how`, by which an adapter sees that a call failed, and `sender` and `call_id`, which tell the end of a call in the background from a word of the
  user. Sessions of older versions have them too.
- `last_answer` is what the model has said last, or nothing when something else stands at the end.
- **Changed:** `VaultStorage` keeps a second program out too. Before, two that wrote to one file were both told that all was well, and the rows of one took the
  place of the other's. `lock=False` leaves that to your program.
- **Changed:** `kill()` frees the name in the session, as the end of the program does.
- **Changed:** In Python more faults of a model count as such that may pass: those of httpx, aiohttp and the clients made of them, by their class or status.
- In TypeScript a `ToolCall` is a class now. A plain object with the same fields is taken as before.

## 0.1.1

- Wheels for Android, 64-bit ARM and x86.

## 0.1.0

The first version.

- The kernel of one agent: when a message is read, which calls run beside each other, what a stop does, when a turn ends.
  Every one of these is yours to decide.
- A conversation that never changes and can branch, and a session in which an agent goes on after its program was killed.
- For Python 3.10 and newer with asyncio, for TypeScript and JavaScript through WebAssembly, and as a Rust library without
  dependencies.
- For every other language a C library, in the files of the release on GitHub.
