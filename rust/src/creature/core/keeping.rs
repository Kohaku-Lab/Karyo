//! What is written down, and what has to be on disk before something else begins.

use crate::creature::protocol::{Recorder, Row};
use crate::creature::vocab::{CallNo, Content, RowNo, Run};

pub(super) struct Keeping<C: Content> {
    record: Box<dyn Recorder<C> + Send + Sync>,
    /// The last row that has to be on disk soon.
    needs: RowNo,
    /// The host puts this on disk just now.
    asked: Option<RowNo>,
    done: RowNo,
    /// The disk has refused these rows, and the host has not said yet what follows.
    refused: Option<RowNo>,
    /// Up to here nobody waits for the disk, on or not.
    skipped: RowNo,
    /// Calls whose own row is not on disk yet.
    held: Vec<(RowNo, CallNo, Run<C>)>,
}

impl<C: Content> Keeping<C> {
    pub fn new(record: Box<dyn Recorder<C> + Send + Sync>) -> Self {
        Keeping {
            record,
            needs: 0,
            asked: None,
            done: 0,
            refused: None,
            skipped: 0,
            held: Vec::new(),
        }
    }

    pub fn record(&mut self) -> &mut dyn Recorder<C> {
        &mut *self.record
    }

    /// Write a row that may reach the disk at any time.
    pub fn note(&mut self, row: Row<'_, C>) -> RowNo {
        self.record.row(row)
    }

    /// Write a row that is to reach the disk now.
    pub fn keep(&mut self, row: Row<'_, C>) -> RowNo {
        let no = self.record.row(row);
        self.needs = self.needs.max(no);
        no
    }

    /// This row is to reach the disk now.
    pub fn need(&mut self, row: RowNo) {
        self.needs = self.needs.max(row);
    }

    /// Returns the call if it may begin, which it may once its row is on disk or the
    /// host goes on without.
    pub fn may_begin(&mut self, row: RowNo, call: CallNo, run: Run<C>) -> Option<Run<C>> {
        if row <= self.passed() {
            return Some(run);
        }
        self.held.push((row, call, run));
        None
    }

    /// Whether the call was still held. Now it never begins.
    pub fn drop_held(&mut self, call: CallNo) -> bool {
        let before = self.held.len();
        self.held.retain(|(_, held, _)| *held != call);
        self.held.len() < before
    }

    pub fn is_held(&self, call: CallNo) -> bool {
        self.held.iter().any(|(_, held, _)| *held == call)
    }

    /// Returns the calls that may begin now.
    pub fn committed(&mut self, row: RowNo) -> Vec<(CallNo, Run<C>)> {
        self.done = self.done.max(row);
        if self.asked.is_some_and(|asked| asked <= row) {
            self.asked = None;
        }
        if self.refused.is_some_and(|refused| refused <= row) {
            self.refused = None;
        }
        self.release()
    }

    /// The disk refused these rows. What waits for them waits on, until they are on disk after
    /// all or the host decides.
    pub fn not_committed(&mut self, row: RowNo) {
        if self.asked.is_some_and(|asked| asked <= row) {
            self.refused = self.asked.take();
        }
    }

    pub fn commit_again(&mut self) {
        self.refused = None;
    }

    /// Go on although these rows are not on disk. Returns the calls that may begin now.
    pub fn skip_commit(&mut self) -> Vec<(CallNo, Run<C>)> {
        if let Some(row) = self.refused.take() {
            self.skipped = self.skipped.max(row);
        }
        self.release()
    }

    /// Nobody waits for the rows up to here.
    fn passed(&self) -> RowNo {
        self.done.max(self.skipped)
    }

    fn release(&mut self) -> Vec<(CallNo, Run<C>)> {
        let up_to = self.passed();
        self.held
            .extract_if(.., |(row, ..)| *row <= up_to)
            .map(|(_, call, one)| (call, one))
            .collect()
    }

    /// The row to ask for, if the host is not at it already and has nothing to decide.
    pub fn next_commit(&mut self) -> Option<RowNo> {
        if self.asked.is_some() || self.refused.is_some() || self.needs <= self.passed() {
            return None;
        }
        self.asked = Some(self.needs);
        self.asked
    }
}
