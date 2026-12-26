//! Every error that a program can meet goes through `?` into whatever it uses, between threads too.

use std::error::Error;
use std::io;
use std::sync::Arc;

use karyo::creature::conversation::{LineError, Message};
use karyo::creature::core::Misuse;
use karyo::creature::kernel::Failed;
use karyo::creature::session::{NoWriter, Session};
use karyo::creature::storage::{MemoryStorage, StorageError};
use karyo::creature::wire::{Wire, WireError};
use karyo::creature::Kernel;

fn is_an_error<T: Error + Send + Sync + 'static>() {}

#[test]
fn each_of_them_is_one() {
    is_an_error::<Failed>();
    is_an_error::<LineError>();
    is_an_error::<Misuse>();
    is_an_error::<NoWriter>();
    is_an_error::<StorageError>();
    is_an_error::<WireError>();
}

#[test]
fn a_question_mark_is_enough_and_the_reason_stays() {
    type Boxed = Box<dyn Error + Send + Sync>;
    let failed = || -> Result<(), Boxed> {
        let asked = || -> Result<(), Failed> { Err(io::Error::other("the line is down"))? };
        Ok(asked()?)
    };
    let taken = || -> Result<(), Boxed> {
        let session = Session::open(Arc::new(MemoryStorage::default()))?;
        let _first = session.writer("fern")?;
        session.writer("fern")?;
        Ok(())
    };
    let line = || -> Result<(), Boxed> {
        let answer = Message::answer("a".into(), String::from("done"), 0, None);
        Kernel::new().line().push(answer.into())?;
        Ok(())
    };
    let wire = || -> Result<(), Boxed> { Ok(Wire::open(&[1]).map(drop)?) };
    for (how, says) in [
        (failed(), "the line is down"),
        (taken(), "fern"),
        (line(), ""),
        (wire(), "map"),
    ] {
        let why = how.expect_err("it fails").to_string();
        assert!(!why.is_empty() && why.contains(says), "{why}");
    }
}
