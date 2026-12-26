use karyo::creature::conversation::{Line, LineError, Message, Piece, Role};
use karyo::creature::protocol::NoRecorder;
use karyo::creature::vocab::ToolCall;

fn main() -> Result<(), LineError> {
    let read = ToolCall::new("a", "read", "{}".to_string());
    let long = Message::answer(
        "a".into(),
        "three thousand lines".to_string(),
        0,
        None,
    );
    let short =
        Message::answer("a".into(), "(shortened)".to_string(), 0, None);

    let mut line = Line::default();
    line.add(
        Message::new(Role::User, "Read the contract.".into()),
        &mut NoRecorder,
    )?;
    line.add(Message::of_model(vec![], vec![(0, read)]), &mut NoRecorder)?;
    line.add(long, &mut NoRecorder)?;

    let other = line.grow(
        &[Piece::Old { from: 0, to: Some(2) }, Piece::New(short)],
        &mut NoRecorder,
    )?;
    println!(
        "{:?} | {:?}",
        line.messages()[2].content(),
        other.messages()[2].content()
    );
    Ok(())
}
