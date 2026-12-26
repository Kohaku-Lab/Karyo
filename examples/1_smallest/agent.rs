//! The smallest agent: a model, one message, an answer.

use karyo::creature::kernel::{AskModel, Failed};
use karyo::creature::{Kernel, Want};

fn model(want: AskModel) -> Result<(), Failed> {
    want.answer("Hello! ");
    want.answer("What shall we grow?");
    Ok(())
}

fn main() {
    let kernel = Kernel::new();
    kernel.put("Hi.");
    for want in &kernel {
        match want {
            Want::AskModel(want) => want.start_thread(model),
            Want::TurnOver(_) => break,
            _ => {}
        }
    }
    println!("{}", kernel.last_answer().unwrap());
}
