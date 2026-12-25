# Karyo

The kernel of an agent, and nothing else: something happened goes in, a list of what is to be done comes out. The model, the
tools, the screen, the clock and the disk are yours. No thread, no async runtime, no dependency.

The word is from *karyon*, Greek for nut and kernel; *karyo-* names the nucleus of a cell.

```rust
use karyo::creature::core::{Core, Options, Texts};
use karyo::creature::protocol::{Input, NoRecorder, ResumePoint, Want};
use karyo::creature::vocab::{EventKind, When};

let mut core = Core::<String>::new(
    ResumePoint::default(),
    Box::new(NoRecorder),
    Texts::default(),
    Options::default(),
);
core.start();
let wants = core
    .step(Input::Event {
        tag: 1,
        content: "How is the fern?".into(),
        kind: EventKind::Person,
        sender: "user".into(),
        when: When::Shared,
    })
    .unwrap();
assert!(wants.iter().any(|want| matches!(want, Want::AskModel { .. })));
```

`examples/smallest.rs` goes on from here to a tool and an answer. A content is any type with the trait `Content`; `String` has it.

| Module of `creature` | What it is |
|---|---|
| `core` | the course of a turn, over all the others |
| `queue` | events that wait, and which of them a turn may take |
| `calls` | which call runs when, who waits for whom, one result for each |
| `conversation` | messages that never change, and lines of them |
| `session`, `storage` | rows of many writers in one order, and where their bytes are |
| `protocol` | what goes in, what comes out, what is written down |

What a program around it has to do is in [docs/host.md](https://github.com/KohakuBlueleaf/Karyo/blob/main/docs/host.md).
