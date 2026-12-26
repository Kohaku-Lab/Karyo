//! The program is killed while a tool runs, and opened again.

use std::error::Error;
use std::path::Path;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::thread::{sleep, spawn, JoinHandle};
use std::time::Duration;

use karyo::creature::conversation::Role;
use karyo::creature::kernel::{AskModel, CallTool, Failed, Retry};
use karyo::creature::session::Session;
use karyo::creature::storage::FileStorage;
use karyo::creature::vocab::{Named, ToolCall};
use karyo::creature::{Kernel, Want};

fn model(want: AskModel) -> Result<(), Failed> {
    if want
        .messages()
        .last()
        .is_some_and(|last| last.role == Role::User)
    {
        want.answer(ToolCall::new("a", "dig", String::new()));
    } else {
        want.answer("Shall I dig again?");
    }
    Ok(())
}

fn dig(want: CallTool, digs: Sender<()>) -> Result<String, String> {
    digs.send(()).unwrap();
    while !want.is_cancelled() {
        sleep(Duration::from_millis(1));
    }
    Err("stopped".into())
}

fn run(kernel: &Kernel, digs: Sender<()>) -> JoinHandle<()> {
    let kernel = kernel.clone();
    spawn(move || {
        for want in &kernel {
            match want {
                Want::AskModel(want) => want.start_thread(model),
                Want::MayCall(want) => want.run(),
                Want::CallTool(want) => {
                    let digs = digs.clone();
                    want.start_thread(|want| dig(want, digs));
                }
                _ => {}
            }
        }
    })
}

fn open(file: &Path) -> Result<Kernel, Box<dyn Error>> {
    let session = Session::open(Arc::new(FileStorage::open(file)?))?;
    let kernel = Kernel::builder().session(&session, "agent");
    Ok(kernel.retry(Retry::default()).open()?) // after a dropped connection it asks again
}

fn main() -> Result<(), Box<dyn Error>> {
    let file = std::env::temp_dir().join(format!("karyo-garden-{}", std::process::id()));
    let (digs, has_begun) = channel();

    let kernel = open(&file)?;
    let wants = run(&kernel, digs.clone());
    kernel.put("Dig a hole.");
    has_begun.recv()?;
    kernel.kill(); // as the end of the program would
    wants.join().unwrap();

    let kernel = open(&file)?;
    let wants = run(&kernel, digs);
    kernel.all_done().wait(); // it goes on by itself, for the turn had not ended
    for one in kernel.line().messages() {
        println!("{}: {}", one.role.name(), one.content().unwrap_or_else(|| &one.calls[0].name));
    }
    kernel.close().wait()?;
    wants.join().unwrap();
    Ok(())
}
