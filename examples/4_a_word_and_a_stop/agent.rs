//! Somebody speaks while a tool runs, and somebody stops the next one.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, spawn};
use std::time::Duration;

use karyo::creature::kernel::{AskModel, CallTool, Failed};
use karyo::creature::vocab::{Named, ToolCall};
use karyo::creature::{Kernel, Want};

fn model(want: AskModel) -> Result<(), Failed> {
    let last = want.messages().last().unwrap();
    if last.call_id.is_some() {
        // Nobody has said this: a call has ended in the background, and comes as the user's too.
        want.answer("The pond is there.");
        return Ok(());
    }
    match last.content().map_or("", String::as_str) {
        "Dig a pond." => want.answer(ToolCall::new("a", "dig", String::new())),
        "Are you there?" => want.answer("Yes. I am still digging."),
        "Look through every file." => want.answer(ToolCall::new("b", "search", String::new())),
        _ => {}
    }
    Ok(())
}

fn tool(
    want: CallTool,
    begins: Sender<()>,
    may_end: Arc<Mutex<Receiver<()>>>,
) -> Result<String, String> {
    begins.send(()).unwrap();
    if want.name == "dig" {
        may_end.lock().unwrap().recv().unwrap();
        return Ok("A pond, two metres deep.".into());
    }
    while !want.is_cancelled() {
        sleep(Duration::from_millis(1)); // the next file
    }
    Err("stopped".into())
}

fn main() {
    let ((begins, has_begun), (end, may_end)) = (channel(), channel());
    let may_end = Arc::new(Mutex::new(may_end));

    let kernel = Kernel::new();
    let wants = kernel.clone(); // the same agent
    let run = spawn(move || {
        for want in &wants {
            match want {
                Want::AskModel(want) => want.start_thread(model),
                Want::MayCall(want) => want.run(),
                Want::CallTool(want) => {
                    let (begins, may_end) = (begins.clone(), may_end.clone());
                    want.start_thread(|want| tool(want, begins, may_end));
                }
                _ => {}
            }
        }
    });

    kernel.put("Dig a pond.");
    has_begun.recv().unwrap();
    kernel.put("Are you there?").wait(); // answered while the tool digs
    println!("{}", kernel.last_answer().unwrap());
    end.send(()).unwrap();
    kernel.all_done().wait();
    println!("{}", kernel.last_answer().unwrap());

    let turn = kernel.put("Look through every file.");
    has_begun.recv().unwrap();
    kernel.stop(); // the turn; stop_all() ends what runs in the background too
    println!("the turn: {}", turn.wait().name());
    kernel.all_done().wait();
    let line = kernel.line();
    println!("{}", line.messages().last().unwrap().content().unwrap()); // no call is left without an answer
    kernel.close().wait().unwrap();
    run.join().unwrap();
}
