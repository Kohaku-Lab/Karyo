use std::sync::Arc;

use karyo::creature::protocol::{Recorder, Row};
use karyo::creature::session::{content, Session};
use karyo::creature::storage::MemoryStorage;
use karyo::creature::vocab::Content;

fn main() {
    let session = Session::open(Arc::new(MemoryStorage::default())).unwrap();
    let mut ann = session.writer("ann").unwrap();
    let mut costs = session.writer("ann/costs").unwrap();
    ann.row(Row::Other {
        kind: "note",
        content: &"moved the fern".to_string(),
    });
    let last = costs.row(Row::Other {
        kind: "cost",
        content: &"0.01 dollars".to_string(),
    });
    session.commit(last).unwrap();

    session
        .rows(None, 0, &mut |no, writer, bytes| {
            println!(
                "{no} {writer} {:?}",
                content(bytes).and_then(String::unpack)
            );
        })
        .unwrap();
}
