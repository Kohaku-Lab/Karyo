---
title: C and other languages
summary: The library, its functions and what goes through them.
---

For every language that can call C. The library has the core; the loop around it is yours, and you keep the rows of a session. With the option `loop` it also knows which wants are open, goes on without work that does not stop, and has a refused commit tried again: [The loop](format.md#the-loop). What goes in and comes out is MessagePack, for which most languages have a library.

The [files of a release](https://github.com/Kohaku-Lab/Karyo/releases/latest) have it as `karyo-c-VERSION-SYSTEM`, for Windows, macOS and Linux on x86-64 and ARM: the shared and the static library, two headers and the example below. In C, `karyo_pack.h` packs and reads the bytes.

## The functions

| Function | What it does |
|---|---|
| `karyo_open(options, length, &one)` | opens a core. The options hold the rows of a session, among others |
| `karyo_start(one, how, length)` | once after opening: goes on with what was not done |
| `karyo_step(one, inputs, length)` | takes a list of what happened, all of one moment |
| `karyo_look(one)` | the conversation, the open calls and what waits |
| `karyo_out(one, &length)` | what the last call gave: the wants, or what `karyo_look` saw |
| `karyo_error(one)`, `karyo_error_at(one)` | why the last call failed, and which input it was |
| `karyo_free(one)` | ends it |

Nothing here waits. A core may move from one thread to another, but only one may use it at a time.

## The smallest agent

<!-- code: smallest.c -->

On Linux and macOS, beside the unpacked files:

```bash
cc -std=c11 -Iinclude smallest.c -Llib -lkaryo_c -o smallest
```

The program has to find the shared library when it runs. On Windows, link `lib/karyo_c.dll.lib`, or with MinGW `lib/karyo_c.dll`.

## Read on

- [The written format](format.md): every input, every want and the rows of a session
- [The duties of a host](host.md): order, what never to do, and what a session needs
