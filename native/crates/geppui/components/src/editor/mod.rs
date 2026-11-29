//! A reusable code editor for GPUI hosts. It knows nothing about files, encodings or
//! documents: the host gives it text and receives its changes.
//!
//! - [`buffer`]: the LF-only text with line starts indexed in UTF-8 and UTF-16 units.
//! - [`words`]: character classes, word motions and visible columns (Monaco's rules).
//! - [`history`]: undo and redo with typing-run grouping.
//! - [`state`]: the pure editing model: selection, motions and every editing command.
//! - [`style`]: font, metrics and colours (from the GeppUI theme by default).
//! - [`view`]: the GPUI view [`CodeEditor`] and its [`CodeEditorEvent`]s.
//!
//! Offsets are UTF-8 bytes of the LF text. The text never holds CR: inserted text is
//! normalized, so a host that keeps other line endings maps them itself. Displayed columns
//! count UTF-16 units from 1, as Monaco reports them.
pub mod buffer;
pub mod history;
pub mod state;
pub mod style;
pub mod view;
pub mod words;

pub use buffer::{Point, TextBuffer};
pub use history::EditKind;
pub use state::{
    ChangeKind, Clip, Editing, EditorChange, EditorState, Indent, Motion, Position, Selection,
    TextEdit, detect_indent,
};
pub use style::{EditorColors, EditorStyle};
pub use view::{CodeEditor, CodeEditorEvent};

#[cfg(test)]
mod tests {
    use super::*;

    /// Offsets, UTF-16 offsets and displayed Ln/Col on CRLF input with astral characters.
    #[test]
    fn offsets_and_positions_on_normalized_text() {
        let mut s = EditorState::new("a😀b\r\n\r\nx\rlast😀");
        assert_eq!(s.text(), "a😀b\n\nx\nlast😀");
        let b = s.buffer();
        assert_eq!(b.line_count(), 4);
        let at = |s: &EditorState, offset: usize| {
            let p = s.position_of(offset);
            (p.line, p.column)
        };
        assert_eq!(at(&s, 5), (1, 4), "after the emoji: 1 + 3 units");
        assert_eq!(at(&s, 6), (1, 5));
        assert_eq!(at(&s, 7), (2, 1));
        assert_eq!(at(&s, 8), (3, 1));
        assert_eq!(at(&s, s.text().len()), (4, 7));
        // Offsets inside a character round down; UTF-16 round trips on boundaries.
        assert_eq!(at(&s, 3), (1, 2));
        for offset in [0, 1, 5, 6, 7, 8, 9, 10, 14, 18] {
            assert_eq!(b.from_utf16(b.to_utf16(offset)), offset, "{offset}");
        }
        assert_eq!(b.to_utf16(s.text().len()), 14);
        // After an edit the index still agrees with a fresh one.
        s.set_selection(7, 7);
        s.type_text("😀\r\n");
        assert_eq!(s.text(), "a😀b\n😀\n\nx\nlast😀");
        assert_eq!(s.position(), Position { line: 3, column: 1 });
        assert_eq!(s.buffer(), &TextBuffer::new(s.text()));
    }

    /// A 1 MiB document: edits, a long typing run and its undo stay exact (and quick).
    #[test]
    fn a_megabyte_document_edits_and_undoes() {
        let line = "    let value = compute(alpha, beta); // comment\n";
        let text = line.repeat(1024 * 1024 / line.len());
        let mut s = EditorState::new(&text);
        let started = std::time::Instant::now();
        let middle = text.len() / 2 / line.len() * line.len() + 20;
        s.set_selection(middle, middle);
        for _ in 0..500 {
            s.type_text("x");
        }
        // Enter adds the break and four spaces of indentation; Backspace takes the spaces.
        s.newline();
        s.backspace(false);
        s.move_caret(Motion::DocEnd, false);
        s.type_text("end");
        assert_eq!(s.text().len(), text.len() + 504);
        assert_eq!(
            s.history().undo_len(),
            3,
            "typing and Enter, the backspace, then 'end'"
        );
        while s.undo().is_some() {}
        assert_eq!(s.text(), text);
        assert_eq!(s.buffer(), &TextBuffer::new(&text));
        assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
    }
}
