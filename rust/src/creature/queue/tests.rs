//! The queue alone.

use super::{JoinLimits, Queue, QueuedEvent};
use crate::creature::vocab::{EventKind, When};

/// A queue with one event for each word: `who.when`, numbered from 1.
fn queue(events: &str) -> Queue {
    let mut queue = Queue::default();
    for (at, one) in events.split_whitespace().enumerate() {
        let (sender, when) = one.split_once('.').unwrap_or((one, "soon"));
        let when = match when {
            "alone" => When::OwnTurn,
            "later" => When::NoWake,
            "first" => When::First,
            _ => When::Shared,
        };
        let kind = match sender {
            "startup" => EventKind::Startup,
            "drive" => EventKind::Drive,
            "timer" => EventKind::Other,
            _ => EventKind::Person,
        };
        queue.put(QueuedEvent::new(at as u64 + 1, kind, Some(sender.into()), when));
    }
    queue
}

fn nos(events: Vec<QueuedEvent>) -> Vec<u64> {
    events.iter().map(|one| one.no).collect()
}

/// The turns that open one after the other, each with what it takes.
fn turns(mut queue: Queue) -> Vec<Vec<u64>> {
    std::iter::from_fn(|| Some(nos(queue.claim())).filter(|turn| !turn.is_empty())).collect()
}

#[test]
fn a_turn_takes_what_may_share_it() {
    let cases: &[(&str, &[&[u64]])] = &[
        ("ann ben ann", &[&[1, 2, 3]]),
        // One that keeps its turn holds back what its sender says after it, and nobody else.
        ("ann ben.alone ben cid", &[&[1, 4], &[2], &[3]]),
        ("ann.alone ann", &[&[1], &[2]]),
        ("startup ann", &[&[1], &[2]]),
        // What waits for company opens no turn, and goes along with the next.
        ("timer.later", &[]),
        ("timer.later ann", &[&[1, 2]]),
        ("ann timer.later ben.alone", &[&[1, 2], &[3]]),
        ("ann ben.first", &[&[2], &[1]]),
    ];
    for (events, expected) in cases {
        assert_eq!(turns(queue(events)), *expected, "{events}");
    }
}

#[test]
fn a_running_turn_takes_only_what_the_limits_allow() {
    let cases: &[(&str, JoinLimits, &[u64])] = &[
        ("ann ben", JoinLimits::default(), &[1, 2]),
        ("ann ben cid", JoinLimits { before: Some(2), ..JoinLimits::default() }, &[1, 2]),
        // What is older than the first message of the turn waits, with all its sender says.
        ("ann ben ann", JoinLimits { after: 2, ..JoinLimits::default() }, &[2]),
        ("timer.later", JoinLimits { not_only_aside: true, ..JoinLimits::default() }, &[]),
        ("timer.later", JoinLimits::default(), &[1]),
    ];
    for (events, limits, expected) in cases {
        assert_eq!(nos(queue(events).claim_more(*limits)), *expected, "{events} {limits:?}");
    }
}

#[test]
fn the_order_can_be_changed_while_events_wait() {
    let mut line = queue("ann ben timer.later cid");
    assert!(line.open_next_with(4));
    assert!(!line.open_next_with(3), "what waits for company is not in the line");
    line.wake_for(&[3]);
    assert_eq!(turns(line.clone()), [vec![4], vec![1, 2, 3]]);
    line.dont_wake_for(&[1, 2, 3]);
    let first = line.claim();
    assert_eq!(nos(first.clone()), [4]);
    assert!(line.is_empty() && line.claim().is_empty());
    line.put_back(first);
    assert_eq!(nos(line.remove(|one| one.kind == EventKind::Person)), [1, 2, 4]);
}
