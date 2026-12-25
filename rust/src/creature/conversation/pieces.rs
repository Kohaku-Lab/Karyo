//! New lines made of old ones.

use std::sync::Arc;

use super::{Line, LineError, LineRecorder, Message};
use crate::creature::vocab::Content;

/// A part of a new line.
#[derive(Clone, Debug)]
pub enum Piece<C> {
    /// The messages `from..to` of the old line; without `to` all up to its end.
    Old {
        from: usize,
        to: Option<usize>,
    },
    New(Message<C>),
}

impl<C: Content> Line<C> {
    /// A new line of pieces of this one, which stays as it is.
    pub fn grow(
        &self,
        pieces: &[Piece<C>],
        to: &mut (impl LineRecorder<C> + ?Sized),
    ) -> Result<Self, LineError> {
        let mut new = self.grow_unrecorded(pieces)?;
        // The row names the messages by their places, so what is open is said for good. Those
        // of a line that is written nowhere are written now.
        let mut named = Vec::with_capacity(pieces.len());
        for piece in pieces {
            match piece {
                Piece::Old { from, to } => {
                    let to = to.unwrap_or(self.messages.len());
                    match self.row {
                        0 => named.extend(
                            self.messages[*from..to]
                                .iter()
                                .map(|one| Piece::New((**one).clone())),
                        ),
                        _ => named.push(Piece::Old { from: *from, to: Some(to) }),
                    }
                }
                Piece::New(_) => named.push(piece.clone()),
            }
        }
        new.row = to.line(self.row, &named);
        Ok(new)
    }

    /// The same, written nowhere.
    pub fn grow_unrecorded(&self, pieces: &[Piece<C>]) -> Result<Self, LineError> {
        let mut messages = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Old { from, to } => {
                    let to = to.unwrap_or(self.messages.len());
                    messages.extend_from_slice(
                        self.messages.get(*from..to).ok_or(LineError::OutOfRange)?,
                    );
                }
                Piece::New(one) => messages.push(Arc::new(one.clone())),
            }
        }
        Line::read(0, messages)
    }
}

/// The same line as pieces of the first line: `outer` are pieces of a line that was grown from
/// it by `inner`. What was open at the end stays open.
pub fn rebase<C: Clone>(
    first: &Line<C>,
    inner: &[Piece<C>],
    outer: &[Piece<C>],
) -> Result<Vec<Piece<C>>, LineError> {
    let length = first.messages.len();
    let long = |piece: &Piece<C>| match piece {
        Piece::Old { from, to } => to.unwrap_or(length).saturating_sub(*from),
        Piece::New(_) => 1,
    };
    let total = inner.iter().map(long).sum();
    let mut found = Vec::new();
    for piece in outer {
        let Piece::Old { from, to } = piece else {
            found.push(piece.clone());
            continue;
        };
        if *from > to.unwrap_or(total) || to.unwrap_or(total) > total {
            return Err(LineError::OutOfRange);
        }
        let mut begins = 0;
        for part in inner {
            let ends = begins + long(part);
            // What this part has of the piece, counted from its own beginning.
            let (cut, end) = ((*from).max(begins) - begins, to.unwrap_or(total).min(ends));
            let is_open = to.is_none() && matches!(part, Piece::Old { to: None, .. });
            if begins + cut < end || is_open {
                found.push(match part {
                    Piece::Old { from, .. } if is_open => Piece::Old { from: from + cut, to: None },
                    Piece::Old { from, .. } => {
                        Piece::Old { from: from + cut, to: Some(from + end - begins) }
                    }
                    Piece::New(_) => part.clone(),
                });
            }
            begins = ends;
        }
    }
    Ok(found)
}
