//! The editor model: a [`TextBuffer`], a selection and the undo history, with every editing
//! command as a pure function of them (no GPUI). Commands follow Monaco's defaults: smart
//! Home, sticky vertical column, word motions, tab stops, indentation kept on Enter,
//! whole-line copy of an empty selection and typing-run undo.
//!
//! One selection exists today; [`Selection`] is a value type so several can follow.
use std::ops::Range;

use super::buffer::{Point, TextBuffer, normalize, utf16_len};
use super::history::{Edit, EditKind, History, Step};
use super::words;

/// A selection: `anchor` stays put while `head` (the caret) moves. Byte offsets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Selection {
    pub anchor: usize,
    pub head: usize,
}

impl Selection {
    pub const fn new(anchor: usize, head: usize) -> Self {
        Self { anchor, head }
    }
    pub const fn caret(at: usize) -> Self {
        Self {
            anchor: at,
            head: at,
        }
    }
    pub fn start(&self) -> usize {
        self.anchor.min(self.head)
    }
    pub fn end(&self) -> usize {
        self.anchor.max(self.head)
    }
    pub fn range(&self) -> Range<usize> {
        self.start()..self.end()
    }
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }
    /// The head lies before the anchor.
    pub fn reversed(&self) -> bool {
        self.head < self.anchor
    }
}

/// What the user may change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Editing {
    #[default]
    Enabled,
    /// No new edits; undo and redo still move through the history (a locked draft).
    HistoryOnly,
    /// Navigation, selection and copy only.
    ReadOnly,
}

/// Indentation: tabs or spaces, and the tab stop width (also the indent width).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Indent {
    pub tabs: bool,
    pub size: usize,
}

impl Default for Indent {
    /// Monaco's defaults: four spaces.
    fn default() -> Self {
        Self {
            tabs: false,
            size: 4,
        }
    }
}

/// The indentation a text already uses (lines indented with tabs against spaces, and the most
/// common step between consecutive space-indented lines), or `fallback`.
pub fn detect_indent(text: &str, fallback: Indent) -> Indent {
    let (mut tabs, mut spaces) = (0usize, 0usize);
    let mut steps = [0usize; 9];
    let mut previous: Option<usize> = None;
    for line in text.lines().take(10_000) {
        let content = line.trim_start_matches([' ', '\t']);
        if content.is_empty() {
            continue;
        }
        let lead = &line[..line.len() - content.len()];
        if lead.starts_with('\t') {
            tabs += 1;
            previous = None;
            continue;
        }
        let width = lead.len();
        if width > 0 && !lead.contains('\t') {
            spaces += 1;
        }
        if let Some(p) = previous {
            let step = width.abs_diff(p);
            if (2..=8).contains(&step) {
                steps[step] += 1;
            }
        }
        previous = (!lead.contains('\t')).then_some(width);
    }
    if tabs > spaces {
        return Indent {
            tabs: true,
            size: fallback.size,
        };
    }
    if spaces == 0 {
        return fallback;
    }
    // The most common step; ties prefer 4, then 2, then the smaller.
    let order = [4, 2, 8, 3, 6, 5, 7];
    let best = order
        .iter()
        .copied()
        .max_by_key(|&s| {
            (
                steps[s],
                std::cmp::Reverse(order.iter().position(|&o| o == s)),
            )
        })
        .filter(|&s| steps[s] > 0);
    Indent {
        tabs: false,
        size: best.unwrap_or(fallback.size),
    }
}

/// Caret motions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    WordLeft,
    WordRight,
    /// Smart Home: the first non-blank column, then column 0.
    LineStart,
    LineEnd,
    DocStart,
    DocEnd,
    /// Up or down this many lines.
    PageUp(usize),
    PageDown(usize),
}

/// How the text changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChangeKind {
    Edit,
    Undo,
    Redo,
}

/// One replacement in the text before the change: `range` (UTF-8) now holds `text`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEdit {
    pub range: Range<usize>,
    pub text: String,
    /// UTF-16 units the replaced text had.
    pub removed_utf16: usize,
}

impl TextEdit {
    pub fn inserted_utf16(&self) -> usize {
        utf16_len(&self.text)
    }
}

/// A text change for the host: its edits apply in order, each to the text the previous one
/// left. `alternative_version` is equal for equal texts reached by undo and redo (Monaco's
/// alternative version id); `version` grows with every change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorChange {
    pub kind: ChangeKind,
    pub edits: Vec<TextEdit>,
    pub version: u64,
    pub alternative_version: u64,
}

/// Clipboard text; `whole_line` when it is a line copied from an empty selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub text: String,
    pub whole_line: bool,
}

/// A displayed position: 1-based line and 1-based column in UTF-16 units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug)]
struct Composition {
    /// Where the composed text starts and what it replaced.
    start: usize,
    original: String,
    before: Selection,
    version_before: u64,
    /// The composition text now in the buffer.
    marked: Range<usize>,
}

#[derive(Clone, Debug)]
pub struct EditorState {
    buffer: TextBuffer,
    selection: Selection,
    /// Sticky visible column of vertical motions.
    goal: Option<usize>,
    history: History,
    indent: Indent,
    editing: Editing,
    version: u64,
    alternative: u64,
    composition: Option<Composition>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new("")
    }
}

fn leading_whitespace(line: &str) -> usize {
    line.len() - line.trim_start_matches([' ', '\t']).len()
}

fn prev_indent_stop(column: usize, size: usize) -> usize {
    if column == 0 {
        0
    } else {
        column - 1 - (column - 1) % size.max(1)
    }
}

fn next_indent_stop(column: usize, size: usize) -> usize {
    column + size.max(1) - column % size.max(1)
}

impl EditorState {
    pub fn new(text: &str) -> Self {
        Self {
            buffer: TextBuffer::new(text),
            selection: Selection::default(),
            goal: None,
            history: History::default(),
            indent: Indent::default(),
            editing: Editing::Enabled,
            version: 1,
            alternative: 1,
            composition: None,
        }
    }

    /// Replaces the document: the caret goes to the start, the history is cleared and a new
    /// version begins.
    pub fn set_text(&mut self, text: &str) {
        self.buffer = TextBuffer::new(text);
        self.selection = Selection::default();
        self.goal = None;
        self.history.clear();
        self.composition = None;
        self.version += 1;
        self.alternative = self.version;
    }

    pub fn buffer(&self) -> &TextBuffer {
        &self.buffer
    }
    pub fn text(&self) -> &str {
        self.buffer.text()
    }
    pub fn selection(&self) -> Selection {
        self.selection
    }
    pub fn editing(&self) -> Editing {
        self.editing
    }
    pub fn set_editing(&mut self, editing: Editing) {
        if editing != Editing::Enabled {
            self.finish_composition();
        }
        self.editing = editing;
    }
    pub fn indent(&self) -> Indent {
        self.indent
    }
    pub fn set_indent(&mut self, indent: Indent) {
        self.indent = Indent {
            tabs: indent.tabs,
            size: indent.size.clamp(1, 16),
        };
    }
    pub fn history(&self) -> &History {
        &self.history
    }
    pub fn history_mut(&mut self) -> &mut History {
        &mut self.history
    }
    pub fn version(&self) -> u64 {
        self.version
    }
    pub fn alternative_version(&self) -> u64 {
        self.alternative
    }
    pub fn can_undo(&self) -> bool {
        self.editing != Editing::ReadOnly && self.history.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.editing != Editing::ReadOnly && self.history.can_redo()
    }
    /// The IME composition range, when one is in progress and not empty.
    pub fn marked(&self) -> Option<Range<usize>> {
        self.composition
            .as_ref()
            .map(|c| c.marked.clone())
            .filter(|r| !r.is_empty())
    }
    pub fn composing(&self) -> bool {
        self.composition.is_some()
    }

    /// The caret's displayed position.
    pub fn position(&self) -> Position {
        self.position_of(self.selection.head)
    }
    pub fn position_of(&self, offset: usize) -> Position {
        let p = self.buffer.point(offset);
        let start = self.buffer.line_start(p.line);
        Position {
            line: p.line + 1,
            column: utf16_len(&self.buffer.text()[start..start + p.column]) + 1,
        }
    }

    /// Sets the selection (clipped to characters); closes the typing run.
    pub fn set_selection(&mut self, anchor: usize, head: usize) -> bool {
        self.finish_composition();
        let next = Selection::new(self.buffer.clip(anchor), self.buffer.clip(head));
        self.goal = None;
        self.history.close();
        let changed = next != self.selection;
        self.selection = next;
        changed
    }
    pub fn select_all(&mut self) -> bool {
        self.set_selection(0, self.buffer.len())
    }
    /// The word (or run of separators or spaces) at `offset`.
    pub fn word_range(&self, offset: usize) -> Range<usize> {
        let p = self.buffer.point(offset);
        let start = self.buffer.line_start(p.line);
        let (a, b) = words::word_at(self.buffer.line(p.line), p.column);
        start + a..start + b
    }
    /// `line` with its line break (the last line to the end).
    pub fn line_range(&self, line: usize) -> Range<usize> {
        let start = self.buffer.line_start(line);
        let end = if line + 1 < self.buffer.line_count() {
            self.buffer.line_start(line + 1)
        } else {
            self.buffer.len()
        };
        start..end
    }

    /// Moves the caret, extending the selection when `extend`. Returns whether it changed.
    pub fn move_caret(&mut self, motion: Motion, extend: bool) -> bool {
        self.finish_composition();
        let sel = self.selection;
        let b = &self.buffer;
        let mut goal = None;
        let target = match motion {
            Motion::Left if !extend && !sel.is_empty() => sel.start(),
            Motion::Right if !extend && !sel.is_empty() => sel.end(),
            Motion::Left => b.prev_char(sel.head),
            Motion::Right => b.next_char(sel.head),
            Motion::Up | Motion::Down | Motion::PageUp(_) | Motion::PageDown(_) => {
                let lines = match motion {
                    Motion::Up => -1,
                    Motion::Down => 1,
                    Motion::PageUp(n) => -(n.max(1) as isize),
                    Motion::PageDown(n) => n.max(1) as isize,
                    _ => 0,
                };
                let (target, column) = self.vertical(lines, extend);
                goal = Some(column);
                target
            }
            Motion::WordLeft => {
                let mut p = b.point(sel.head);
                if p.column == 0 && p.line > 0 {
                    p = Point::new(p.line - 1, b.line_len(p.line - 1));
                }
                b.line_start(p.line) + words::word_left(b.line(p.line), p.column)
            }
            Motion::WordRight => {
                let mut p = b.point(sel.head);
                if p.column == b.line_len(p.line) && p.line + 1 < b.line_count() {
                    p = Point::new(p.line + 1, 0);
                }
                b.line_start(p.line) + words::word_right(b.line(p.line), p.column)
            }
            Motion::LineStart => {
                let p = b.point(sel.head);
                let line = b.line(p.line);
                let first = line.find(|c| c != ' ' && c != '\t').unwrap_or(0);
                b.line_start(p.line) + if p.column == first { 0 } else { first }
            }
            Motion::LineEnd => b.line_end(b.line_of(sel.head)),
            Motion::DocStart => 0,
            Motion::DocEnd => b.len(),
        };
        let next = if extend {
            Selection::new(sel.anchor, target)
        } else {
            Selection::caret(target)
        };
        self.goal = goal;
        self.history.close();
        let changed = next != self.selection;
        self.selection = next;
        changed
    }

    /// The target of a vertical motion and the sticky visible column it keeps.
    fn vertical(&self, lines: isize, extend: bool) -> (usize, usize) {
        let sel = self.selection;
        let b = &self.buffer;
        let from = if !extend && !sel.is_empty() {
            if lines < 0 { sel.start() } else { sel.end() }
        } else {
            sel.head
        };
        let p = b.point(from);
        let tab = self.indent.size;
        let goal = self
            .goal
            .unwrap_or_else(|| words::visible_column(b.line(p.line), p.column, tab));
        let target = p.line as isize + lines;
        if target < 0 {
            return (0, goal);
        }
        let target = target as usize;
        if target >= b.line_count() {
            return (b.len(), goal);
        }
        let column = words::column_for_visible(b.line(target), goal, tab);
        (b.line_start(target) + column, goal)
    }

    /// Applies one edit as the user's: records it and moves the caret after the new text
    /// (or to `after`).
    fn edit(
        &mut self,
        range: Range<usize>,
        insert: &str,
        kind: EditKind,
        after: Option<Selection>,
    ) -> Option<EditorChange> {
        if self.editing != Editing::Enabled {
            return None;
        }
        self.finish_composition();
        let range = self.buffer.span(range.start, range.end);
        let insert = normalize(insert).into_owned();
        let old = self.buffer.slice(range.clone()).to_owned();
        if old == insert {
            if let Some(after) = after {
                self.selection = after;
            }
            return None;
        }
        let before = self.selection;
        let version_before = self.alternative;
        let removed_utf16 = utf16_len(&old);
        let inserted = self.buffer.replace(range.clone(), &insert);
        self.version += 1;
        self.alternative = self.version;
        self.selection = after.unwrap_or(Selection::caret(inserted.end));
        self.goal = None;
        self.history.record(Step {
            edit: Edit {
                range: range.clone(),
                old,
                new: insert.clone(),
            },
            kind,
            before,
            after: self.selection,
            version_before,
            version_after: self.alternative,
        });
        Some(self.change(ChangeKind::Edit, range, insert, removed_utf16))
    }

    fn change(
        &self,
        kind: ChangeKind,
        range: Range<usize>,
        text: String,
        removed_utf16: usize,
    ) -> EditorChange {
        EditorChange {
            kind,
            edits: vec![TextEdit {
                range,
                text,
                removed_utf16,
            }],
            version: self.version,
            alternative_version: self.alternative,
        }
    }

    /// Replaces `range` as one undoable step of its own (programmatic edits, replace).
    pub fn replace(&mut self, range: Range<usize>, text: &str) -> Option<EditorChange> {
        self.edit(range, text, EditKind::Other, None)
    }

    /// Typed text replaces the selection; consecutive typing joins one undo step.
    pub fn type_text(&mut self, text: &str) -> Option<EditorChange> {
        if text.is_empty() && self.selection.is_empty() {
            return None;
        }
        let kind = if text == " " {
            match self.history_open_kind() {
                Some(EditKind::TypingFirstSpace | EditKind::TypingConsecutiveSpace) => {
                    EditKind::TypingConsecutiveSpace
                }
                _ => EditKind::TypingFirstSpace,
            }
        } else {
            EditKind::TypingOther
        };
        self.edit(self.selection.range(), text, kind, None)
    }

    fn history_open_kind(&self) -> Option<EditKind> {
        self.history.open_kind()
    }

    /// Enter: a line break carrying the line's indentation up to the caret.
    pub fn newline(&mut self) -> Option<EditorChange> {
        let range = self.selection.range();
        let p = self.buffer.point(range.start);
        let line = self.buffer.line(p.line);
        let indent = &line[..leading_whitespace(line).min(p.column)];
        let text = format!("\n{indent}");
        self.edit(range, &text, EditKind::TypingOther, None)
    }

    fn indent_text(&self, visible: usize) -> String {
        if self.indent.tabs {
            "\t".to_owned()
        } else {
            " ".repeat(self.indent.size - visible % self.indent.size)
        }
    }

    /// Tab: inserts indentation at the caret (or over a selection inside one line), or
    /// indents every selected line.
    pub fn tab(&mut self) -> Option<EditorChange> {
        let sel = self.selection;
        let b = &self.buffer;
        let (first, last) = (b.point(sel.start()), b.point(sel.end()));
        let whole_line = first.line == last.line
            && first.column == 0
            && last.column == b.line_len(last.line)
            && !sel.is_empty();
        if sel.is_empty() || (first.line == last.line && !whole_line) {
            let visible = words::visible_column(b.line(first.line), first.column, self.indent.size);
            let text = self.indent_text(visible);
            return self.edit(sel.range(), &text, EditKind::Other, None);
        }
        self.shift_lines(false)
    }

    /// Shift+Tab: outdents every line of the selection (the caret's line when empty).
    pub fn outdent(&mut self) -> Option<EditorChange> {
        self.shift_lines(true)
    }

    fn shift_lines(&mut self, unshift: bool) -> Option<EditorChange> {
        let sel = self.selection;
        let b = &self.buffer;
        let first = b.line_of(sel.start());
        let mut last = b.line_of(sel.end());
        if last > first && sel.end() == b.line_start(last) {
            last -= 1;
        }
        let multi = first != last;
        let (size, tabs) = (self.indent.size, self.indent.tabs);
        let mut lines = Vec::with_capacity(last - first + 1);
        let mut deltas = Vec::with_capacity(last - first + 1);
        for line in first..=last {
            let text = b.line(line);
            let lead = leading_whitespace(text);
            let skip = if unshift {
                text.is_empty() || lead == 0
            } else {
                text.is_empty() && multi
            };
            if skip {
                lines.push(text.to_owned());
                deltas.push(0isize);
                continue;
            }
            let column = words::visible_column(text, lead, size);
            let desired = if unshift {
                prev_indent_stop(column, size)
            } else {
                next_indent_stop(column, size)
            };
            let indent = if tabs {
                format!(
                    "{}{}",
                    "\t".repeat(desired / size),
                    " ".repeat(desired % size)
                )
            } else {
                " ".repeat(desired)
            };
            deltas.push(indent.len() as isize - lead as isize);
            lines.push(format!("{indent}{}", &text[lead..]));
        }
        let block = b.line_start(first)..b.line_end(last);
        let new_block = lines.join("\n");
        // Each position keeps its place in its line's content; a line start stays put.
        let total: isize = deltas.iter().sum();
        let map = |offset: usize| -> usize {
            let line = b.line_of(offset);
            if line < first {
                return offset;
            }
            if line > last {
                return (offset as isize + total) as usize;
            }
            let before: isize = deltas[..line - first].iter().sum();
            let start = (b.line_start(line) as isize + before) as usize;
            let column = offset - b.line_start(line);
            if column == 0 {
                return start;
            }
            start + (column as isize + deltas[line - first]).max(0) as usize
        };
        let after = Selection::new(map(sel.anchor), map(sel.head));
        self.edit(block, &new_block, EditKind::Other, Some(after))
    }

    /// Backspace: the selection, else the previous character, or back to the previous indent
    /// stop inside leading whitespace; with `word`, back to the previous word start.
    pub fn backspace(&mut self, word: bool) -> Option<EditorChange> {
        let sel = self.selection;
        if !sel.is_empty() {
            return self.edit(sel.range(), "", EditKind::DeletingLeft, None);
        }
        let at = sel.head;
        if at == 0 {
            return None;
        }
        let b = &self.buffer;
        let p = b.point(at);
        let line = b.line(p.line);
        let start = b.line_start(p.line);
        if word {
            let from = match words::delete_word_left(line, p.column) {
                Some(column) => start + column,
                None => at - 1,
            };
            return self.edit(from..at, "", EditKind::Other, None);
        }
        let from = if p.column > 0 && leading_whitespace(line) >= p.column {
            let size = self.indent.size;
            let visible = words::visible_column(line, p.column, size);
            let column = words::column_for_visible(line, prev_indent_stop(visible, size), size);
            start + column.min(p.column - 1)
        } else {
            b.prev_char(at)
        };
        self.edit(from..at, "", EditKind::DeletingLeft, None)
    }

    /// Delete: the selection, else the next character (joining lines at a line end); with
    /// `word`, forward to the next word end.
    pub fn delete(&mut self, word: bool) -> Option<EditorChange> {
        let sel = self.selection;
        if !sel.is_empty() {
            return self.edit(sel.range(), "", EditKind::DeletingRight, None);
        }
        let at = sel.head;
        let b = &self.buffer;
        if at >= b.len() {
            return None;
        }
        if word {
            let p = b.point(at);
            let line = b.line(p.line);
            let to = match words::delete_word_right(line, p.column) {
                Some(column) => b.line_start(p.line) + column,
                None => {
                    // At a line end: the break and the next line's indentation.
                    let next = b.line(p.line + 1);
                    b.line_start(p.line + 1)
                        + words::next_word(next, 0).map_or(next.len(), |w| w.start)
                }
            };
            return self.edit(at..to, "", EditKind::Other, None);
        }
        let to = b.next_char(at);
        self.edit(at..to, "", EditKind::DeletingRight, None)
    }

    /// The clipboard payload of a copy: the selection, or the caret's line with its break.
    pub fn copy(&self) -> Clip {
        let sel = self.selection;
        if sel.is_empty() {
            let line = self.buffer.line_of(sel.head);
            return Clip {
                text: format!("{}\n", self.buffer.line(line)),
                whole_line: true,
            };
        }
        Clip {
            text: self.buffer.slice(sel.range()).to_owned(),
            whole_line: false,
        }
    }

    /// Cut: the selection, or the caret's whole line.
    pub fn cut(&mut self) -> (Clip, Option<EditorChange>) {
        let clip = self.copy();
        if self.editing != Editing::Enabled {
            return (clip, None);
        }
        let sel = self.selection;
        let range = if sel.is_empty() {
            let b = &self.buffer;
            let line = b.line_of(sel.head);
            if line + 1 < b.line_count() {
                b.line_start(line)..b.line_start(line + 1)
            } else if line > 0 {
                b.line_end(line - 1)..b.len()
            } else {
                0..b.len()
            }
        } else {
            sel.range()
        };
        let change = self.edit(range, "", EditKind::Other, None);
        (clip, change)
    }

    /// Paste: over the selection, or, for a whole line copied from an empty selection,
    /// above the caret's line with the caret kept.
    pub fn paste(&mut self, clip: &Clip) -> Option<EditorChange> {
        let sel = self.selection;
        if clip.whole_line && sel.is_empty() {
            let start = self.buffer.line_start(self.buffer.line_of(sel.head));
            let text = normalize(&clip.text).into_owned();
            let after = Selection::caret(sel.head + text.len());
            return self.edit(start..start, &text, EditKind::Other, Some(after));
        }
        self.edit(sel.range(), &clip.text, EditKind::Other, None)
    }

    /// Undo one step (available while [`Editing::HistoryOnly`]).
    pub fn undo(&mut self) -> Option<EditorChange> {
        if self.editing == Editing::ReadOnly {
            return None;
        }
        self.finish_composition();
        let step = self.history.undo()?;
        let range = step.edit.new_range();
        let removed = utf16_len(&step.edit.new);
        self.buffer.replace(range.clone(), &step.edit.old);
        self.version += 1;
        self.alternative = step.version_before;
        self.selection = step.before;
        self.goal = None;
        Some(self.change(ChangeKind::Undo, range, step.edit.old, removed))
    }

    /// Redo one step (available while [`Editing::HistoryOnly`]).
    pub fn redo(&mut self) -> Option<EditorChange> {
        if self.editing == Editing::ReadOnly {
            return None;
        }
        self.finish_composition();
        let step = self.history.redo()?;
        let range = step.edit.range.clone();
        let removed = utf16_len(&step.edit.old);
        self.buffer.replace(range.clone(), &step.edit.new);
        self.version += 1;
        self.alternative = step.version_after;
        self.selection = step.after;
        self.goal = None;
        Some(self.change(ChangeKind::Redo, range, step.edit.new, removed))
    }

    /// IME composition: `text` replaces `range` (else the composition, else the selection)
    /// and stays marked; `selected` is a range inside `text`. The composition becomes one
    /// undo step when committed.
    pub fn compose(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
    ) -> Option<EditorChange> {
        if self.editing != Editing::Enabled {
            return None;
        }
        let marked = self.composition.as_ref().map(|c| c.marked.clone());
        let range = range.or(marked.clone()).unwrap_or(self.selection.range());
        let range = self.buffer.span(range.start, range.end);
        // A range outside the current composition starts a new one.
        if let Some(m) = &marked
            && (range.start < m.start || range.end > m.end)
        {
            self.finish_composition();
        }
        if self.composition.is_none() {
            self.history.close();
            self.composition = Some(Composition {
                start: range.start,
                original: self.buffer.slice(range.clone()).to_owned(),
                before: self.selection,
                version_before: self.alternative,
                marked: range.clone(),
            });
        }
        let text = normalize(text).into_owned();
        let removed = utf16_len(self.buffer.slice(range.clone()));
        let inserted = self.buffer.replace(range.clone(), &text);
        self.version += 1;
        self.alternative = self.version;
        if let Some(c) = self.composition.as_mut() {
            c.marked = inserted.clone();
        }
        self.selection = match selected {
            Some(r) => {
                let a = self.buffer.clip(inserted.start + r.start.min(text.len()));
                let b = self.buffer.clip(inserted.start + r.end.min(text.len()));
                Selection::new(a, b)
            }
            None => Selection::caret(inserted.end),
        };
        self.goal = None;
        Some(self.change(ChangeKind::Edit, range, text, removed))
    }

    /// Commits text input: replaces `range` (else the composition, else the selection) with
    /// `text`. Without a composition this is typing.
    pub fn commit(&mut self, range: Option<Range<usize>>, text: &str) -> Option<EditorChange> {
        if self.editing != Editing::Enabled {
            return None;
        }
        let Some(composition) = self.composition.clone() else {
            return match range {
                Some(r) if r != self.selection.range() => {
                    let r = self.buffer.span(r.start, r.end);
                    self.edit(r, text, EditKind::TypingOther, None)
                }
                _ => self.type_text(text),
            };
        };
        let range = range.unwrap_or(composition.marked.clone());
        let range = self.buffer.span(range.start, range.end);
        if range.start < composition.start || range.end > composition.marked.end {
            self.finish_composition();
            return self.commit(Some(range), text);
        }
        let text = normalize(text).into_owned();
        let removed = utf16_len(self.buffer.slice(range.clone()));
        let inserted = self.buffer.replace(range.clone(), &text);
        self.version += 1;
        self.alternative = self.version;
        self.selection = Selection::caret(inserted.end);
        self.goal = None;
        self.composition = None;
        let composed = self
            .buffer
            .slice(composition.start..inserted.end)
            .to_owned();
        if composed != composition.original {
            self.history.record(Step {
                edit: Edit {
                    range: composition.start..composition.start + composition.original.len(),
                    old: composition.original,
                    new: composed,
                },
                kind: EditKind::Other,
                before: composition.before,
                after: self.selection,
                version_before: composition.version_before,
                version_after: self.alternative,
            });
        }
        Some(self.change(ChangeKind::Edit, range, text, removed))
    }

    /// Ends a composition keeping its text (the platform unmarked it, or another command
    /// runs); records it as one undo step.
    pub fn finish_composition(&mut self) {
        let Some(composition) = self.composition.take() else {
            return;
        };
        let composed = self
            .buffer
            .slice(composition.start..composition.marked.end)
            .to_owned();
        if composed != composition.original {
            self.history.record(Step {
                edit: Edit {
                    range: composition.start..composition.start + composition.original.len(),
                    old: composition.original,
                    new: composed,
                },
                kind: EditKind::Other,
                before: composition.before,
                after: self.selection,
                version_before: composition.version_before,
                version_after: self.alternative,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(text: &str, anchor: usize, head: usize) -> EditorState {
        let mut s = EditorState::new(text);
        s.set_selection(anchor, head);
        s
    }

    #[test]
    fn caret_motions() {
        let mut s = state("  let x = 1;\nfoo\n\nlonger line", 6, 6);
        s.move_caret(Motion::LineStart, false);
        assert_eq!(s.selection().head, 2, "first non-blank");
        s.move_caret(Motion::LineStart, false);
        assert_eq!(s.selection().head, 0, "then column 0");
        s.move_caret(Motion::LineStart, false);
        assert_eq!(s.selection().head, 2);
        s.set_selection(10, 10);
        s.move_caret(Motion::Down, false);
        assert_eq!(s.selection().head, 16, "short line: its end");
        s.move_caret(Motion::Down, false);
        assert_eq!(s.selection().head, 17);
        s.move_caret(Motion::Down, false);
        assert_eq!(s.selection().head, 28, "the sticky column comes back");
        s.move_caret(Motion::Down, false);
        assert_eq!(s.selection().head, s.text().len(), "last line: its end");
        s.move_caret(Motion::DocStart, false);
        s.move_caret(Motion::Up, false);
        assert_eq!(s.selection().head, 0);
        s.move_caret(Motion::WordRight, true);
        assert_eq!(s.selection(), Selection::new(0, 5));
        s.move_caret(Motion::Left, false);
        assert_eq!(s.selection(), Selection::caret(0), "collapse to the start");
        s.move_caret(Motion::DocEnd, true);
        s.move_caret(Motion::Right, false);
        assert_eq!(s.selection().head, s.text().len());
        s.set_selection(13, 13);
        s.move_caret(Motion::WordLeft, false);
        assert_eq!(
            s.selection().head,
            10,
            "from a line start into the previous line"
        );
        s.move_caret(Motion::PageDown(2), false);
        assert_eq!(s.buffer().line_of(s.selection().head), 2);
    }

    #[test]
    fn typing_newline_indent_and_undo_runs() {
        let mut s = state("    x", 5, 5);
        for c in ["a", "b", " ", "c"] {
            s.type_text(c);
        }
        assert_eq!(s.text(), "    xab c");
        s.newline();
        assert_eq!(s.text(), "    xab c\n    ");
        let first = s.alternative_version();
        s.type_text("y");
        s.undo();
        assert_eq!(s.text(), "    xab", "one step: ' c', the break and 'y'");
        assert_ne!(s.alternative_version(), first);
        s.undo();
        assert_eq!(s.text(), "    x");
        assert_eq!(s.alternative_version(), 1, "back to the loaded version id");
        let change = s.redo().unwrap();
        assert_eq!(change.kind, ChangeKind::Redo);
        assert_eq!(change.edits[0].range, 5..5);
        assert_eq!(s.text(), "    xab");
        s.set_selection(2, 2);
        s.type_text("z");
        assert!(!s.can_redo());
        s.move_caret(Motion::Right, false);
        s.type_text("w");
        s.undo();
        assert_eq!(s.text(), "  z  xab", "a caret move closes the run");
    }

    #[test]
    fn tab_outdent_and_tab_stop_backspace() {
        let mut s = state("ab", 1, 1);
        s.tab();
        assert_eq!(s.text(), "a   b", "spaces to the next stop");
        s.backspace(false);
        assert_eq!(s.text(), "a  b", "outside indentation: one character");
        let mut s = state("x\n  y\n\nz", 0, 7);
        s.tab();
        assert_eq!(
            s.text(),
            "    x\n    y\n\nz",
            "empty lines skipped; the last line excluded"
        );
        assert_eq!(s.selection(), Selection::new(0, 13));
        s.outdent();
        assert_eq!(s.text(), "x\ny\n\nz");
        let mut s = state("      q", 6, 6);
        s.backspace(false);
        assert_eq!(s.text(), "    q", "back to the previous indent stop");
        s.set_indent(Indent {
            tabs: true,
            size: 4,
        });
        s.set_selection(0, s.text().len());
        s.tab();
        assert_eq!(s.text(), "\t\tq");
        let mut s = state("abc", 0, 3);
        s.tab();
        assert_eq!(s.text(), "    abc", "a whole line indents");
        let mut s = state("abc", 1, 2);
        s.tab();
        assert_eq!(s.text(), "a   c", "a partial line is replaced");
    }

    #[test]
    fn deletions_clipboard_and_read_only() {
        let mut s = state("foo bar\n  baz", 7, 7);
        s.backspace(true);
        assert_eq!(s.text(), "foo \n  baz");
        s.delete(true);
        assert_eq!(s.text(), "foo baz", "break and indentation");
        s.move_caret(Motion::DocStart, false);
        s.delete(false);
        assert_eq!(s.text(), "oo baz");
        let mut s = state("one\ntwo", 5, 5);
        let clip = s.copy();
        assert_eq!(
            clip,
            Clip {
                text: "two\n".into(),
                whole_line: true
            }
        );
        s.set_selection(1, 1);
        s.paste(&clip);
        assert_eq!(s.text(), "two\none\ntwo");
        assert_eq!(s.selection().head, 5, "the caret stays with its text");
        s.set_selection(9, 9);
        let (cut, _) = s.cut();
        assert_eq!(cut.text, "two\n");
        assert_eq!(s.text(), "two\none");
        s.set_editing(Editing::ReadOnly);
        assert!(s.type_text("x").is_none() && s.undo().is_none());
        s.set_editing(Editing::HistoryOnly);
        assert!(s.type_text("x").is_none());
        assert!(s.undo().is_some(), "history stays available");
    }

    #[test]
    fn composition_is_one_step() {
        let mut s = state("ab", 1, 1);
        s.compose(None, "n", None);
        s.compose(None, "ni", Some(2..2));
        assert_eq!(s.marked(), Some(1..3));
        let change = s.commit(None, "你").unwrap();
        assert_eq!(change.edits[0].range, 1..3);
        assert_eq!(s.text(), "a你b");
        assert_eq!(s.selection(), Selection::caret(4));
        s.undo();
        assert_eq!(s.text(), "ab");
        assert_eq!(s.alternative_version(), 1);
        s.redo();
        assert_eq!(s.text(), "a你b");
        let mut s = state("xy", 0, 2);
        s.compose(None, "k", None);
        s.finish_composition();
        assert_eq!(s.text(), "k");
        s.undo();
        assert_eq!(s.text(), "xy");
    }

    #[test]
    fn positions_and_detection() {
        let s = state("a\nb😀c", 7, 7);
        assert_eq!(s.position(), Position { line: 2, column: 4 });
        let spaces = "a\n  b\n    c\n  d\n";
        assert_eq!(
            detect_indent(spaces, Indent::default()),
            Indent {
                tabs: false,
                size: 2
            }
        );
        assert!(detect_indent("a\n\tb\n\tc\n", Indent::default()).tabs);
        assert_eq!(detect_indent("plain", Indent::default()), Indent::default());
    }
}
