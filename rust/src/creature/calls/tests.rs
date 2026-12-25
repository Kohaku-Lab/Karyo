//! The calls alone.

use super::{Calls, Started};
use crate::creature::vocab::{CallEnd, CallNo};

/// Ordered calls 1, 2, .. of one answer, of which the first runs.
fn ordered(count: u64) -> Calls {
    let mut calls = Calls::default();
    for _ in 0..count {
        calls.add(1, true, true, false, vec![]);
    }
    assert_eq!(runs(&mut calls), [1]);
    calls
}

fn runs(calls: &mut Calls) -> Vec<CallNo> {
    let begun = |turned| {
        if let Started::Runs(no) = turned {
            Some(no)
        } else {
            None
        }
    };
    calls.start_ready(1).into_iter().filter_map(begun).collect()
}

#[test]
fn ordered_calls_run_one_after_the_other() {
    let mut calls = ordered(3);
    let free = calls.add(1, false, true, false, vec![]);
    assert!(!calls.is_waiting(free) && calls.is_waiting(2));
    calls.end(1, CallEnd::Ok);
    assert_eq!(runs(&mut calls), [2]);
    calls.unblock_behind(2);
    assert_eq!(runs(&mut calls), [3]);
}

#[test]
fn a_call_beside_the_turn_keeps_its_place_unless_it_is_passed() {
    for (passes, expected) in [(true, vec![2]), (false, vec![])] {
        let mut calls = ordered(2);
        calls.move_to_background(1, passes);
        assert_eq!(runs(&mut calls), expected);
        calls.end(1, CallEnd::Ok);
        assert_eq!(runs(&mut calls).len() + expected.len(), 1);
    }
}

#[test]
fn every_call_is_answered_once() {
    let mut calls = ordered(2);
    let refused = calls.add(1, false, true, true, vec![]);
    assert_eq!(calls.take_ended(), [(refused, CallEnd::Refused)]);
    calls.end(1, CallEnd::IgnoredStop);
    assert_eq!(calls.take_ended(), [(1, CallEnd::IgnoredStop)]);
    assert!(calls.end(1, CallEnd::Ok).is_none(), "its answer was given");
    calls.release_from_turn();
    assert!(!calls.blocks_turn() && calls.blocks_line());
    calls.end(2, CallEnd::Ok);
    assert_eq!(calls.take_ended(), [(2, CallEnd::Ok)]);
    assert!(!calls.blocks_line() && calls.take_ended().is_empty());
}

#[test]
fn the_next_answer_waits_for_an_ordered_call_of_a_line_that_was_left() {
    let mut calls = ordered(1);
    assert!(calls.abandon(1));
    calls.add(2, true, true, false, vec![]);
    assert_eq!(calls.start_ready(2), [Started::Waits { call: 2, behind: 1 }]);
    calls.end(1, CallEnd::Stopped);
    assert_eq!(calls.start_ready(2), [Started::Runs(2)]);
}

#[test]
fn a_call_waits_for_those_that_it_names() {
    // Two that read, one that writes behind both, one that reads behind that.
    let mut calls = Calls::default();
    let reads = [1, 2].map(|_| calls.add(1, false, true, false, vec![]));
    let write = calls.add(1, false, true, false, reads.to_vec());
    let last = calls.add(1, false, true, false, vec![write]);
    assert_eq!(
        calls.start_ready(1),
        [
            Started::Waits { call: write, behind: 1 },
            Started::Waits { call: last, behind: write },
        ]
    );
    calls.end(2, CallEnd::Ok);
    assert!(calls.start_ready(1).is_empty(), "the other one still runs");
    calls.end(1, CallEnd::Ok);
    assert_eq!(runs(&mut calls), [write]);
    assert!(calls.blocks(write) && !calls.blocks(last));
    calls.move_to_background(write, false);
    assert_eq!(runs(&mut calls), [], "beside the turn it goes before the other still");
    calls.unblock_behind(write);
    assert_eq!(runs(&mut calls), [last]);
}
