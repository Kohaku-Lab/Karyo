# Changelog

What changed for somebody who uses Karyo, the newest first. While the first number is 0, a change of the second one
may ask you to change your program, and says so here.

## Not released

- TypeScript and Rust have a `Kernel` with its loop, as Python has: `for await (const want of kernel)`, and `for want in &kernel` or `kernel.next().await`.
  The three are tried against each other. For C and every other language the option `loop` does that part of the work.
- `FileStorage` keeps a session in one file, for Rust, Python and Node, which read each other's. A commit is on the disk itself, also when
  the power fails. `PageStorage` keeps one in the IndexedDB of a browser.
- In TypeScript and C several agents can share a session, as in Python and Rust.
- **Changed:** what `put` gives back is told `suspended` when the kernel is closed or killed. In Python it waited for ever.
- **Changed:** when something in `kernel.step(...)` does not fit, what stood before it holds, as with `Core`. In Python its wants were lost.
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
