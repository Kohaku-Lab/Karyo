# Karyo

The kernel of an agent, and nothing else: something happened goes in, what is to be done comes out. The model, the
tools and the screen are yours. No async runtime, no dependency.

The word is from *karyon*, Greek for nut and kernel; *karyo-* names the nucleus of a cell.

```rust
use karyo::creature::kernel::{AskModel, Failed};
use karyo::creature::{Kernel, Want};

fn model(want: AskModel) -> Result<(), Failed> {
    // Send want.messages() to your model, and give on what it says.
    want.answer("It is dry.");
    Ok(())
}

let kernel = Kernel::new();
kernel.put("How is the fern?");
for want in &kernel {
    match want {
        Want::AskModel(want) => want.start_thread(model),
        Want::MayCall(want) => want.run(),
        Want::TurnOver(_) => break,
        _ => {}
    }
}
assert_eq!(kernel.last_answer().unwrap(), "It is dry.");
```

`Kernel::builder().retry(Retry::default())` asks again after a dropped connection; without it the turn fails, and `Want::TurnOver` says why. `kernel.stop()` ends a turn and
gives back the calls that go on in the background, `stop_all()` ends those too.

With futures it is `while let Some(want) = kernel.next().await`, in any runtime or none, and `want.start(...)`. [Five
programs](https://github.com/Kohaku-Lab/Karyo/tree/main/examples) begin with the smallest and end with one that is killed and goes on.

Under it lies the core, which is stepped and has no thread and no clock:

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
| `kernel` | the whole, with its loop |
| `core` | the course of a turn, over all the others |
| `host` | what every loop around a core has to keep in mind |
| `queue` | events that wait, and which of them a turn may take |
| `calls` | which call runs when, who waits for whom, one result for each |
| `conversation` | messages that never change, and lines of them |
| `session`, `storage` | rows of many writers in one order, and where their bytes are |
| `protocol` | what goes in, what comes out, what is written down |

What a program around it has to do is in [docs/host.md](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/host.md).
