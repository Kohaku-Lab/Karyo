# Changelog

What changed for somebody who uses Karyo, the newest first. While the first number is 0, a change of the second one
may ask you to change your program, and says so here.

## Not released

- TypeScript and Rust have a `Kernel` with its loop, as Python has: `for await (const want of kernel)`, and `for want in &kernel` or `kernel.next().await`.
  The three are tried against each other. For C and every other language the option `loop` does that part of the work.
- `FileStorage` keeps a session in one file, for Rust, Python and Node, which read each other's. A commit is on the disk itself, also when
  the power fails. While one program writes to it a second one is refused, until the first has ended or was killed. `PageStorage` keeps one in the IndexedDB of a browser.
- In TypeScript and C several agents can share a session, as in Python and Rust.
- **Changed:** what `put` gives back is told `suspended` when the kernel is closed or killed. In Python it waited for ever.
- **Changed:** when something in `kernel.step(...)` does not fit, what stood before it holds, as with `Core`. In Python its wants were lost.
- `retry=True` asks the model again when it does not answer and that may pass, and `Retry` says when. A turn that failed says why: `TurnOver` has `why`.
- `stop()` gives back the calls that go on in the background, and `stop_all()` stops those too.
- A message has `how`, by which an adapter sees that a call failed, and `sender` and `call_id`, which tell the end of a call in the background from a word of the
  user. Sessions of older versions have them too.
- `last_answer` is what the model has said last, or nothing when something else stands at the end.
- **Changed:** `VaultStorage` keeps a second program out too. Before, two that wrote to one file were both told that all was well, and the rows of one took the
  place of the other's.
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
