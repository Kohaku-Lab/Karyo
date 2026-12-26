use karyo::creature::queue::{Queue, QueuedEvent};
use karyo::creature::vocab::{EventKind::Other, When};

fn main() {
    let said = ["Hello.", "The timer rang.", "Me too."];
    let mut queue = Queue::default();
    queue.put(QueuedEvent::new(0, Other, Some("ann".into()), When::Shared));
    queue.put(QueuedEvent::new(
        1,
        Other,
        Some("timer".into()),
        When::OwnTurn,
    ));
    queue.put(QueuedEvent::new(2, Other, Some("bob".into()), When::Shared));

    loop {
        let events = queue.claim();
        if events.is_empty() {
            break;
        }
        let words: Vec<&str> =
            events.iter().map(|event| said[event.no as usize]).collect();
        println!("{words:?}");
    }
}
