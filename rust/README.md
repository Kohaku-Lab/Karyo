# Karyo

Karyo is a library that runs the loop of an agent: ask the model, run the tool calls it makes, send the results back, ask again. This is the crate for Rust, without any dependency.

It never calls a model or runs a tool itself. It gives your code one request at a time, called a **want**: ask the model, may this call run, run this tool, the turn is over. It keeps the order of the calls, stopping, messages that arrive while a tool runs, branches of the conversation and the record to go on from.

```sh
cargo add karyo
```

A whole agent, with a stand-in for the model:

<!-- code: rust/examples/smallest.rs -->
```rust
//! The smallest whole agent: a model, one tool, one message.

use karyo::creature::conversation::Role;
use karyo::creature::kernel::{AskModel, CallTool, Failed};
use karyo::creature::vocab::{Named, ToolCall};
use karyo::creature::{Kernel, Want};

/// Your model service goes here. This one calls the tool, then answers.
fn model(want: AskModel) -> Result<(), Failed> {
    let last = want.messages().last().expect("a message").role;
    if last == Role::User {
        want.answer(ToolCall::new("a", "look", "fern".into()));
    } else {
        want.answer("It is dry.");
    }
    Ok(())
}

/// What goes wrong in here is told to the model.
fn tool(want: CallTool) -> Result<String, String> {
    match want.name.as_str() {
        "look" => Ok("dry".into()),
        other => Err(format!("there is no tool {other}")),
    }
}

fn main() {
    let kernel = Kernel::new();
    kernel.put("How is the fern?");
    for want in &kernel {
        match want {
            Want::AskModel(want) => want.start_thread(model),
            Want::MayCall(want) => want.run(), // may this call run? yes
            Want::CallTool(want) => want.start_thread(tool),
            Want::TurnOver(_) => break,
            _ => {}
        }
    }
    for message in kernel.line().messages() {
        let text = message.content().map_or("(tool call: look)", |one| one);
        println!("{:10}{text}", message.role.name());
    }
}
```

What a tool returns as `Err`, and a panic in it, is told to the model.

With futures it is `while let Some(want) = kernel.next().await`, in any runtime or none, and `want.start(...)`.

`Kernel::builder()` has the options. With `.session(...)` and a `FileStorage` the agent goes on where it stood when the program was killed. With `.retry(Retry::default())` a request that failed is made again when waiting may help; when a turn fails, `Want::TurnOver` says why. `kernel.stop()` ends a turn, but not its calls in the background, which it gives back; `kernel.stop_all()` ends those too.

[Five programs](https://github.com/Kohaku-Lab/Karyo/tree/main/examples) go from the smallest to one that is killed and goes on. [What Karyo decides, and how to choose otherwise](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/choices.md).

Under `kernel` lies `core`, which is stepped and has no thread and no clock: [the same agent that way](https://github.com/Kohaku-Lab/Karyo/blob/main/rust/examples/steps.rs).

A content is any type with the trait `Content`; `String` has it.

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

What a program around `core` has to do is in [docs/host.md](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/host.md). Karyo is also there for [Python, TypeScript and C](https://github.com/Kohaku-Lab/Karyo).
