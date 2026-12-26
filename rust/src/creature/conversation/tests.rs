//! The conversation alone.

use super::{rebase, Line, LineError, LineRecorder, Message, Piece, Role};
use crate::creature::vocab::testing::{text, Text};
use crate::creature::vocab::{RowNo, ToolCall};

struct NoRecorder;

impl LineRecorder<Text> for NoRecorder {
    fn line(&mut self, _of: RowNo, _pieces: &[Piece<Text>]) -> RowNo {
        0
    }

    fn message(&mut self, _line: RowNo, _message: &Message<Text>) -> RowNo {
        0
    }
}

fn asks(ids: &[&str]) -> Message<Text> {
    let call = |id: &&str| ToolCall::new(*id, "tool", text(""));
    Message { calls: ids.iter().map(call).collect(), ..Message::new(Role::Assistant, text("")) }
}

fn says(said: &str) -> Message<Text> {
    Message::new(Role::User, text(said))
}

fn answer(id: &str) -> Message<Text> {
    Message::answer(id.into(), text("done"), 0, None)
}

/// question, two calls, both answers, next question
fn line() -> Line<Text> {
    let mut line = Line::default();
    for one in [
        says("one"),
        asks(&["a", "b"]),
        answer("b"),
        answer("a"),
        says("two"),
    ] {
        line.add(one, &mut NoRecorder).unwrap();
    }
    line
}

#[test]
fn what_no_model_could_read_does_not_fit() {
    let mut line = Line::default();
    assert_eq!(
        line.add(asks(&["a", "a"]), &mut NoRecorder),
        Err(LineError::DuplicateId("a".into()))
    );
    line.add(asks(&["a", "b"]), &mut NoRecorder).unwrap();
    let open = LineError::OpenCalls(vec!["a".into(), "b".into()]);
    assert_eq!(line.add(says("and"), &mut NoRecorder), Err(open));
    assert_eq!(line.add(answer("c"), &mut NoRecorder), Err(LineError::NoSuchCall("c".into())));
    line.add(answer("a"), &mut NoRecorder).unwrap();
    assert_eq!(line.add(answer("a"), &mut NoRecorder), Err(LineError::NoSuchCall("a".into())));
    assert_eq!((line.messages().len(), line.open_calls().len()), (2, 1));
}

#[test]
fn a_new_line_shares_the_messages_of_the_old_one() {
    let old = line();
    let summary = Piece::New(says("in short"));
    let new = old
        .grow(&[summary, Piece::Old { from: 4, to: None }], &mut NoRecorder)
        .unwrap();
    assert!(new.owes_answer() && !Line::<Text>::default().owes_answer());
    let mut prompt = Line::default();
    prompt
        .add(Message::new(Role::System, text("be kind")), &mut NoRecorder)
        .unwrap();
    assert!(!prompt.owes_answer());
    assert!(!new.is(&old) && old.is(&old.clone()));
    assert_eq!((old.messages().len(), new.messages().len()), (5, 2));
    assert!(std::sync::Arc::ptr_eq(&old.messages()[4], &new.messages()[1]));
}

#[test]
fn a_piece_that_does_not_fit_makes_no_line() {
    let old = line();
    let of = |from, to| {
        old.grow_unrecorded(&[Piece::Old { from, to }])
            .map(|line| line.open_calls().len())
    };
    assert_eq!(of(0, Some(2)), Ok(2), "calls at the end may still be answered");
    assert_eq!(of(2, None), Err(LineError::NoSuchCall("b".into())));
    assert_eq!(of(0, Some(6)), Err(LineError::OutOfRange));
    assert_eq!(of(3, Some(1)), Err(LineError::OutOfRange));
}

#[test]
fn a_line_grown_from_a_grown_one_is_made_of_the_first() {
    let first = line();
    let old = |from, to| Piece::Old { from, to };
    let inner = [Piece::New(says("in short")), old(0, Some(1)), old(4, None)];
    let grown = first.grow_unrecorded(&inner).unwrap();
    for outer in [
        vec![old(0, None)],
        vec![old(1, Some(3))],
        vec![old(0, Some(1)), Piece::New(says("more")), old(2, None)],
        vec![old(2, Some(2)), old(3, None)],
    ] {
        let pieces = rebase(&first, &inner, &outer).unwrap();
        let (one, other) =
            (first.grow_unrecorded(&pieces).unwrap(), grown.grow_unrecorded(&outer).unwrap());
        assert_eq!(one.messages(), other.messages(), "{outer:?}");
        // What came to the first line meanwhile is there when the end was open.
        let mut later = first.clone();
        later.add(says("three"), &mut NoRecorder).unwrap();
        let ends_open = matches!(outer.last(), Some(Piece::Old { to: None, .. }));
        let more = later.grow_unrecorded(&pieces).unwrap().messages().len() - one.messages().len();
        assert_eq!(more, ends_open as usize, "{outer:?}");
    }
    assert!(rebase(&first, &inner, &[old(0, Some(4))]).is_err());
}
