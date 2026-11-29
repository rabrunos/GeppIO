//! Undo and redo. Each step is one replacement of the text with the selection before and
//! after it and the alternative version ids around it. Consecutive edits of one typing run
//! join one step (Monaco's undo stops): typing, a space after a word, deleting left or right;
//! anything else, a caret move, an undo or a redo closes the run.
use std::{collections::VecDeque, ops::Range};

use super::state::Selection;

/// How an edit was made, for undo grouping (Monaco's `EditOperationType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditKind {
    /// Paste, cut, indentation, composition and programmatic edits: always a step of their own.
    Other,
    DeletingLeft,
    DeletingRight,
    TypingOther,
    TypingFirstSpace,
    TypingConsecutiveSpace,
}

impl EditKind {
    fn typing(self) -> bool {
        matches!(
            self,
            Self::TypingOther | Self::TypingFirstSpace | Self::TypingConsecutiveSpace
        )
    }
    fn normalized(self) -> Self {
        match self {
            Self::TypingConsecutiveSpace => Self::TypingFirstSpace,
            other => other,
        }
    }
}

/// Whether Monaco puts an undo stop between two consecutive edits of these kinds.
pub fn stop_between(previous: EditKind, next: EditKind) -> bool {
    if previous == EditKind::Other || next == EditKind::Other {
        return true;
    }
    if previous.typing() && !next.typing() {
        return true;
    }
    if previous == EditKind::TypingFirstSpace {
        // `abc |d` joins; `abc  |d` stops.
        return false;
    }
    previous.normalized() != next.normalized()
}

/// One replacement: `range` of the text before it held `old` and now holds `new`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub range: Range<usize>,
    pub old: String,
    pub new: String,
}

impl Edit {
    /// Where the new text lies after the edit.
    pub fn new_range(&self) -> Range<usize> {
        self.range.start..self.range.start + self.new.len()
    }

    /// `next`, applied right after `self`, folded into one edit when the two touch.
    fn merge(&mut self, next: &Edit) -> bool {
        let new_end = self.range.start + self.new.len();
        if next.range.start >= self.range.start && next.range.end <= new_end {
            let (a, b) = (
                next.range.start - self.range.start,
                next.range.end - self.range.start,
            );
            self.new.replace_range(a..b, &next.new);
        } else if next.range.end == self.range.start {
            self.old.insert_str(0, &next.old);
            self.new.insert_str(0, &next.new);
            self.range.start = next.range.start;
        } else if next.range.start == new_end {
            self.old.push_str(&next.old);
            self.new.push_str(&next.new);
            self.range.end += next.old.len();
        } else {
            return false;
        }
        true
    }
}

/// An undoable step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub edit: Edit,
    pub kind: EditKind,
    pub before: Selection,
    pub after: Selection,
    /// Alternative version ids before and after the step.
    pub version_before: u64,
    pub version_after: u64,
}

impl Step {
    fn bytes(&self) -> usize {
        self.edit.old.len() + self.edit.new.len()
    }
}

/// Default number of undo steps kept.
pub const STEP_LIMIT: usize = 10_000;
/// Default bytes of replaced and inserted text kept.
pub const BYTE_LIMIT: usize = 64 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct History {
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    /// The last step still accepts the edits of its run.
    open: bool,
    bytes: usize,
    steps_limit: usize,
    bytes_limit: usize,
}

impl Default for History {
    fn default() -> Self {
        Self {
            undo: VecDeque::new(),
            redo: Vec::new(),
            open: false,
            bytes: 0,
            steps_limit: STEP_LIMIT,
            bytes_limit: BYTE_LIMIT,
        }
    }
}

impl History {
    /// Keeps at most `steps` steps and `bytes` bytes of edit text; the oldest go first.
    pub fn set_limits(&mut self, steps: usize, bytes: usize) {
        self.steps_limit = steps.max(1);
        self.bytes_limit = bytes;
        self.trim();
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }
    /// Bytes of edit text held by both stacks.
    pub fn bytes(&self) -> usize {
        self.bytes + self.redo.iter().map(Step::bytes).sum::<usize>()
    }
    /// The kind of the last step while its typing run is open.
    pub fn open_kind(&self) -> Option<EditKind> {
        if self.open {
            self.undo.back().map(|s| s.kind)
        } else {
            None
        }
    }
    /// Ends the current typing run.
    pub fn close(&mut self) {
        self.open = false;
    }
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.open = false;
        self.bytes = 0;
    }
    /// Forgets the redo steps.
    pub fn clear_redo(&mut self) {
        self.redo.clear();
    }

    /// Records an applied edit; it joins the open step when its run allows.
    pub fn record(&mut self, step: Step) {
        self.redo.clear();
        if self.open
            && let Some(top) = self.undo.back_mut()
            && !stop_between(top.kind, step.kind)
        {
            let before = top.bytes();
            if top.edit.merge(&step.edit) {
                top.kind = step.kind;
                top.after = step.after;
                top.version_after = step.version_after;
                self.bytes = self.bytes + top.bytes() - before;
                self.open = true;
                self.trim();
                return;
            }
        }
        self.open = step.kind != EditKind::Other;
        self.bytes += step.bytes();
        self.undo.push_back(step);
        self.trim();
    }

    fn trim(&mut self) {
        while self.undo.len() > self.steps_limit
            || (self.bytes > self.bytes_limit && self.undo.len() > 1)
        {
            if let Some(old) = self.undo.pop_front() {
                self.bytes -= old.bytes();
            }
        }
    }

    /// The step to revert; the caller applies `edit.old` over `edit.new_range()`.
    pub fn undo(&mut self) -> Option<Step> {
        self.open = false;
        let step = self.undo.pop_back()?;
        self.bytes -= step.bytes();
        self.redo.push(step.clone());
        Some(step)
    }

    /// The step to reapply; the caller applies `edit.new` over `edit.range`.
    pub fn redo(&mut self) -> Option<Step> {
        self.open = false;
        let step = self.redo.pop()?;
        self.bytes += step.bytes();
        self.undo.push_back(step.clone());
        self.trim();
        Some(step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(range: Range<usize>, old: &str, new: &str, kind: EditKind) -> Step {
        Step {
            edit: Edit {
                range,
                old: old.into(),
                new: new.into(),
            },
            kind,
            before: Selection::caret(0),
            after: Selection::caret(0),
            version_before: 0,
            version_after: 0,
        }
    }

    #[test]
    fn typing_runs_follow_monaco_stops() {
        use EditKind::*;
        assert!(!stop_between(TypingOther, TypingOther));
        assert!(stop_between(TypingOther, TypingFirstSpace));
        assert!(!stop_between(TypingFirstSpace, TypingOther));
        assert!(!stop_between(TypingFirstSpace, TypingConsecutiveSpace));
        assert!(stop_between(TypingConsecutiveSpace, TypingOther));
        assert!(stop_between(TypingOther, DeletingLeft));
        assert!(!stop_between(DeletingLeft, DeletingLeft));
        assert!(stop_between(DeletingLeft, DeletingRight));
        assert!(stop_between(Other, Other));
    }

    #[test]
    fn runs_fold_into_one_edit() {
        let mut h = History::default();
        h.record(step(0..0, "", "a", EditKind::TypingOther));
        h.record(step(1..1, "", "b", EditKind::TypingOther));
        h.record(step(1..2, "b", "", EditKind::DeletingLeft));
        assert_eq!(h.undo_len(), 2);
        // Backspace runs fold leftward, Delete runs rightward.
        let mut h = History::default();
        h.record(step(4..5, "d", "", EditKind::DeletingLeft));
        h.record(step(3..4, "c", "", EditKind::DeletingLeft));
        h.record(step(0..1, "a", "", EditKind::DeletingLeft));
        assert_eq!(h.undo_len(), 2, "not touching: a new step");
        h.undo();
        let s = h.undo().unwrap();
        assert_eq!((s.edit.range, s.edit.old.as_str()), (3..5, "cd"));
        let mut h = History::default();
        h.record(step(1..2, "b", "", EditKind::DeletingRight));
        h.record(step(1..2, "c", "", EditKind::DeletingRight));
        let s = h.undo().unwrap();
        assert_eq!((s.edit.range, s.edit.old.as_str()), (1..3, "bc"));
        assert!(h.can_redo());
        h.record(step(0..0, "", "x", EditKind::Other));
        assert!(!h.can_redo(), "a new edit forgets redo");
        h.set_limits(1, usize::MAX);
        assert_eq!(h.undo_len(), 1);
    }
}
