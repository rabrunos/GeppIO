//! The code editor view. [`CodeEditor`] is one view of a document shared with its other views
//! ([`CodeEditor::shared_view`]); it owns its selections and scroll and draws a line-number
//! gutter, the caret lines, the selections, syntax colours, blinking carets (steady with
//! reduced motion) and overlay scrollbars. Only visible lines are shaped and highlighted; a
//! line longer than [`LONG_LINE`] bytes is shaped around the visible columns only, so megabyte
//! documents and minified lines scroll smoothly. Keyboard input follows Monaco's default
//! Windows bindings; text and IME composition arrive through GPUI's platform input handler.
//!
//! The host sizes the editor (it fills its parent), draws any frame or focus ring around it
//! and subscribes to [`CodeEditorEvent`].
use std::{
    cell::{Ref, RefCell},
    ops::Range,
    rc::Rc,
    time::Duration,
};

use gpui::{
    App, BorderStyle, Bounds, ClipboardItem, ContentMask, Context, CursorStyle, DispatchPhase,
    Element, ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle,
    Focusable, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, InteractiveElement, IntoElement, KeyDownEvent, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point,
    Render, ScrollEvent, ShapedLine, SharedString, StatefulInteractiveElement, Style, Styled,
    TextAlign, TextRun, UTF16Selection, UnderlineStyle, WeakEntity, Window, div, fill, outline,
    point, prelude::FluentBuilder, px, relative, size,
};

use super::state::{
    Clip, Commands, Cursors, Document, Editing, EditorChange, Indent, Motion, Position, Selection,
    TextEdit,
};
use super::style::{EditorColors, EditorStyle};
use super::syntax::{Language, Token, TokenKind};
use super::words;
use crate::scroll::{bars_needed, thumb_geometry};

#[path = "find_widget.rs"]
mod find_widget;
use crate::{Metrics, appearance, metrics};
use find_widget::{FindState, FindToggle};

/// Caret blink phase, as the GeppUI text field.
const BLINK_MS: f64 = 500.0;
/// Lines longer than this many bytes are shaped only around the visible columns.
pub const LONG_LINE: usize = 4096;
/// Columns shaped beyond each side of the viewport on a long line.
const WINDOW_MARGIN: usize = 32;
/// Clipboard metadata of a whole line copied from an empty selection.
const LINE_CLIP: &str = "geppui-editor:whole-line";
/// Smallest scrollbar thumb, CSS pixels.
const MIN_THUMB: f32 = 20.0;
/// Selection sets kept for cursor undo (Ctrl+U), as Monaco.
const CURSOR_UNDO: usize = 50;

/// What the editor reports to its owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeEditorEvent {
    /// The text changed through this view (typing, deletion, clipboard, IME, undo, redo);
    /// see the change contract in [`super`].
    Changed(EditorChange),
    /// The selections or carets moved (including after a change, in any view).
    SelectionChanged,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Reveal {
    None,
    /// The primary caret.
    Caret,
    /// This offset (a caret just added).
    Offset(usize),
    /// Center this range vertically when it is outside the viewport.
    Center(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Granularity {
    Character,
    Word,
    Line,
}

#[derive(Clone, Debug, PartialEq)]
enum Drag {
    Select {
        granularity: Granularity,
        origin: Range<usize>,
        /// The selection being dragged when others stay (Alt+drag), else all are replaced.
        index: Option<usize>,
    },
    /// A scrollbar thumb, grabbed this far from its start (window pixels).
    Thumb { vertical: bool, grab: Pixels },
}

/// A displayed substitute: a tab as spaces, a control character as its picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Substitute {
    /// Byte in the row's window of the line.
    at: usize,
    /// Byte length in the line and in the display text.
    source: usize,
    shown: usize,
}

/// The display text of a window of a line, and where its substitutes are.
fn display_text(line: &str, window: Range<usize>, tab: usize) -> (String, Vec<Substitute>) {
    let mut out = String::with_capacity(window.len());
    let mut substitutes = Vec::new();
    let mut visible = words::visible_column(line, window.start, tab);
    for (at, c) in line[window].char_indices() {
        let next = words::next_visible(c, visible, tab);
        if c == '\t' {
            let width = next - visible;
            substitutes.push(Substitute {
                at,
                source: 1,
                shown: width,
            });
            out.extend(std::iter::repeat_n(' ', width));
        } else if (c as u32) < 0x20 || c == '\u{7f}' {
            // Control Pictures: U+2400 + code, and U+2421 for DEL.
            let picture = if c == '\u{7f}' {
                '\u{2421}'
            } else {
                char::from_u32(0x2400 + c as u32).unwrap_or('?')
            };
            substitutes.push(Substitute {
                at,
                source: 1,
                shown: picture.len_utf8(),
            });
            out.push(picture);
        } else {
            out.push(c);
        }
        visible = next;
    }
    (out, substitutes)
}

/// The display byte of window byte `at`.
fn to_display(substitutes: &[Substitute], at: usize) -> usize {
    substitutes
        .iter()
        .take_while(|s| s.at < at)
        .fold(at, |d, s| d + s.shown - s.source)
}

/// The window byte of display byte `shown`; inside a substitute, its nearer side.
fn from_display(substitutes: &[Substitute], shown: usize) -> usize {
    let mut extra = 0usize;
    for s in substitutes {
        let start = s.at + extra;
        if shown <= start {
            break;
        }
        if shown < start + s.shown {
            return if (shown - start) * 2 <= s.shown {
                s.at
            } else {
                s.at + s.source
            };
        }
        extra += s.shown - s.source;
    }
    shown - extra
}

/// How a run of a row is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RunStyle {
    color: gpui::Hsla,
    bold: bool,
    italic: bool,
    underline: bool,
}

/// The styled segments of a row's window (line bytes): the tokens' colours and the IME
/// composition's underline, as `(window byte start, window byte end, style)`.
fn row_segments(
    window: &Range<usize>,
    tokens: &[Token],
    marked: Option<Range<usize>>,
    color: impl Fn(TokenKind) -> gpui::Hsla,
    text: gpui::Hsla,
) -> Vec<(usize, usize, RunStyle)> {
    let mut cuts = vec![window.start, window.end];
    for t in tokens {
        for at in [t.start as usize, t.end as usize] {
            if at > window.start && at < window.end {
                cuts.push(at);
            }
        }
    }
    if let Some(m) = &marked {
        for at in [m.start, m.end] {
            if at > window.start && at < window.end {
                cuts.push(at);
            }
        }
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut token = 0;
    let mut out: Vec<(usize, usize, RunStyle)> = Vec::with_capacity(cuts.len());
    for w in cuts.windows(2) {
        let (a, z) = (w[0], w[1]);
        while token < tokens.len() && (tokens[token].end as usize) <= a {
            token += 1;
        }
        let kind = tokens
            .get(token)
            .filter(|t| (t.start as usize) <= a)
            .map(|t| t.kind);
        let style = RunStyle {
            color: kind.map_or(text, &color),
            bold: kind == Some(TokenKind::Strong),
            italic: kind == Some(TokenKind::Emphasis),
            underline: marked.as_ref().is_some_and(|m| m.start <= a && z <= m.end),
        };
        match out.last_mut() {
            Some(last) if last.2 == style && last.1 == a => last.1 = z,
            _ => out.push((a, z, style)),
        }
    }
    out.into_iter()
        .map(|(a, z, s)| (a - window.start, z - window.start, s))
        .collect()
}

#[derive(Clone)]
struct Row {
    line: usize,
    /// The shaped byte range of the line.
    window: Range<usize>,
    /// X of the window start from the text origin.
    x0: Pixels,
    substitutes: Vec<Substitute>,
    shaped: ShapedLine,
    number: Option<ShapedLine>,
}

#[derive(Clone)]
struct Bar {
    vertical: bool,
    track: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
    /// Scroll range, CSS pixels.
    max: f32,
}

/// The last layout: what mouse, IME and paint need.
#[derive(Clone)]
struct Frame {
    gutter: Bounds<Pixels>,
    /// The visible text area (scrollbars overlay its edges).
    text: Bounds<Pixels>,
    /// Where column 0 of line 0 lands.
    origin: Point<Pixels>,
    line_height: Pixels,
    advance: Pixels,
    rows: Vec<Row>,
    bars: Vec<Bar>,
    page_rows: usize,
    metrics: Metrics,
}

impl Frame {
    fn row(&self, line: usize) -> Option<&Row> {
        let first = self.rows.first()?.line;
        self.rows.get(line.checked_sub(first)?)
    }
}

/// What the views of one document share.
pub(crate) struct Shared {
    pub(crate) doc: Document,
    views: Vec<WeakEntity<CodeEditor>>,
}

/// One view of a multi-line code editor. Create it with `cx.new(CodeEditor::new)`, and a
/// second view of the same document with `cx.new(|cx| CodeEditor::shared_view(&first, cx))`.
pub struct CodeEditor {
    focus: FocusHandle,
    model: Rc<RefCell<Shared>>,
    cursors: Cursors,
    style: EditorStyle,
    label: Option<SharedString>,
    /// Scroll offset in CSS pixels, never negative.
    scroll: (f32, f32),
    reveal: Reveal,
    frame: Option<Frame>,
    drag: Option<Drag>,
    /// The last pointer position while dragging a selection (for edge autoscroll).
    pointer: Option<Point<Pixels>>,
    blink_from: f64,
    focused: bool,
    /// A whole line this editor copied, for platforms without clipboard metadata.
    line_clip: Option<String>,
    /// The parts of this editor's last multi-cursor copy, with their joined text.
    multi_clip: Option<(String, Vec<String>)>,
    /// Earlier selection sets while the text stayed (Ctrl+U), the last one on top.
    cursor_undo: Vec<Vec<Selection>>,
    /// The version and selections cursor undo last saw.
    recorded: (u64, Vec<Selection>),
    /// Ctrl+D began on a caret: further presses match whole words with their case.
    word_occurrences: bool,
    /// Space above the first line in CSS pixels (the find widget's zone).
    zone: f32,
    find: FindState,
}

impl EventEmitter<CodeEditorEvent> for CodeEditor {}

impl Focusable for CodeEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl CodeEditor {
    /// A view of a new, empty document.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let model = Rc::new(RefCell::new(Shared {
            doc: Document::default(),
            views: vec![cx.weak_entity()],
        }));
        Self::with_model(model, cx)
    }

    /// Another view of `source`'s document: it shares the text, history, versions, editing
    /// mode, indentation and language, and starts with `source`'s style, label, selections
    /// and scroll.
    pub fn shared_view(source: &Entity<CodeEditor>, cx: &mut Context<Self>) -> Self {
        let source = source.read(cx);
        let model = source.model.clone();
        let (style, label, cursors, scroll) = (
            source.style.clone(),
            source.label.clone(),
            source.cursors.clone(),
            source.scroll,
        );
        model.borrow_mut().views.push(cx.weak_entity());
        let mut view = Self::with_model(model, cx);
        view.style = style;
        view.label = label;
        view.cursors = cursors;
        view.scroll = scroll;
        view.recorded.1 = view.cursors.all().to_vec();
        view
    }

    fn with_model(model: Rc<RefCell<Shared>>, cx: &mut Context<Self>) -> Self {
        // A cheap 2Hz repaint while focused keeps the caret blinking.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(BLINK_MS as u64))
                    .await;
                let alive = this.update(cx, |editor, cx| {
                    if editor.focused && !appearance(cx).reduced_motion {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        let version = model.borrow().doc.version();
        Self {
            focus: cx.focus_handle(),
            model,
            cursors: Cursors::default(),
            style: EditorStyle::default(),
            label: None,
            scroll: (0.0, 0.0),
            reveal: Reveal::None,
            frame: None,
            drag: None,
            pointer: None,
            blink_from: 0.0,
            focused: false,
            line_clip: None,
            multi_clip: None,
            cursor_undo: Vec::new(),
            recorded: (version, vec![Selection::caret(0)]),
            word_occurrences: false,
            zone: 0.0,
            find: FindState::default(),
        }
    }

    /// Accessible name (`aria-label`).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn set_label(&mut self, label: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.label = Some(label.into());
        cx.notify();
    }
    pub fn style(&self) -> &EditorStyle {
        &self.style
    }
    /// This view's style (each view has its own).
    pub fn set_style(&mut self, style: EditorStyle, cx: &mut Context<Self>) {
        self.style = style;
        cx.notify();
    }

    /// The shared document (text, history, versions, language).
    pub fn document(&self) -> Ref<'_, Document> {
        Ref::map(self.model.borrow(), |s| &s.doc)
    }
    /// This view's selections.
    pub fn cursors(&self) -> &Cursors {
        &self.cursors
    }
    /// The text (LF line breaks).
    pub fn text(&self) -> Ref<'_, str> {
        Ref::map(self.model.borrow(), |s| s.doc.text())
    }
    /// Whether `other` shows the same document.
    pub fn shares_document_with(&self, other: &CodeEditor) -> bool {
        Rc::ptr_eq(&self.model, &other.model)
    }

    /// Replaces the document programmatically (no [`CodeEditorEvent::Changed`]): the history
    /// clears, every view's caret goes to the start and every view scrolls to the top. The
    /// indentation is detected from the text, falling back to four spaces.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        {
            let mut shared = self.model.borrow_mut();
            shared.doc.set_text(text);
            let indent = super::state::detect_indent(shared.doc.text(), Indent::default());
            shared.doc.set_indent(indent);
        }
        self.reset_view(cx);
        self.for_other_views(cx, |view, cx| view.reset_view(cx));
    }

    fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.cursors = Cursors::default();
        self.find.scope = None;
        self.scroll = (0.0, 0.0);
        self.reveal = Reveal::None;
        self.drag = None;
        self.cursor_undo.clear();
        self.recorded = (
            self.model.borrow().doc.version(),
            self.cursors.all().to_vec(),
        );
        cx.emit(CodeEditorEvent::SelectionChanged);
        cx.notify();
    }

    /// The primary selection.
    pub fn selection(&self) -> Selection {
        self.cursors.primary()
    }
    /// Every selection, the primary one first.
    pub fn selections(&self) -> &[Selection] {
        self.cursors.all()
    }
    /// Selects `anchor..head` (byte offsets) as the only selection and reveals the caret.
    pub fn set_selection(&mut self, anchor: usize, head: usize, cx: &mut Context<Self>) {
        self.run(|c| c.set_selection(anchor, head));
        self.moved(true, cx);
    }
    /// Sets several selections (the primary one first) and reveals the primary caret.
    pub fn set_selections(&mut self, selections: Vec<Selection>, cx: &mut Context<Self>) {
        self.run(|c| c.set_selections(selections));
        self.moved(true, cx);
    }
    /// The primary selection as UTF-16 offsets `(anchor, head)`.
    pub fn selection_utf16(&self) -> (usize, usize) {
        let s = self.cursors.primary();
        let shared = self.model.borrow();
        let b = shared.doc.buffer();
        (b.to_utf16(s.anchor), b.to_utf16(s.head))
    }
    /// Selects UTF-16 offsets `anchor..head` (a stored view state).
    pub fn set_selection_utf16(&mut self, anchor: usize, head: usize, cx: &mut Context<Self>) {
        let (anchor, head) = {
            let shared = self.model.borrow();
            let b = shared.doc.buffer();
            (b.from_utf16(anchor), b.from_utf16(head))
        };
        self.set_selection(anchor, head, cx);
    }
    /// The primary caret's line and UTF-16 column, both 1-based (the status bar's `Ln, Col`).
    pub fn cursor_position(&self) -> Position {
        self.model
            .borrow()
            .doc
            .position_of(self.cursors.primary().head)
    }
    pub fn editing(&self) -> Editing {
        self.model.borrow().doc.editing()
    }
    /// Locks or unlocks editing of the document in every view ([`Editing::HistoryOnly`]
    /// keeps undo and redo).
    pub fn set_editing(&mut self, editing: Editing, cx: &mut Context<Self>) {
        self.model.borrow_mut().doc.set_editing(editing);
        cx.notify();
        self.for_other_views(cx, |_, cx| cx.notify());
    }
    pub fn indent(&self) -> Indent {
        self.model.borrow().doc.indent()
    }
    pub fn set_indent(&mut self, indent: Indent, cx: &mut Context<Self>) {
        self.model.borrow_mut().doc.set_indent(indent);
        cx.notify();
        self.for_other_views(cx, |_, cx| cx.notify());
    }
    pub fn language(&self) -> Language {
        self.model.borrow().doc.language()
    }
    /// The highlighting and comment language of the document in every view (Monaco's
    /// `setModelLanguage`); [`Language::from_id`] maps Monaco's ids.
    pub fn set_language(&mut self, language: Language, cx: &mut Context<Self>) {
        self.model.borrow_mut().doc.set_language(language);
        cx.notify();
        self.for_other_views(cx, |_, cx| cx.notify());
    }
    /// Keeps at most `steps` undo steps and `bytes` of their text.
    pub fn set_history_limits(&mut self, steps: usize, bytes: usize) {
        self.model
            .borrow_mut()
            .doc
            .history_mut()
            .set_limits(steps, bytes);
    }
    /// Forgets the redo steps (a refused change the host undid must not come back).
    pub fn clear_redo(&mut self) {
        self.model.borrow_mut().doc.history_mut().clear_redo();
    }
    pub fn version(&self) -> u64 {
        self.model.borrow().doc.version()
    }
    pub fn alternative_version(&self) -> u64 {
        self.model.borrow().doc.alternative_version()
    }
    pub fn can_undo(&self) -> bool {
        self.model.borrow().doc.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.model.borrow().doc.can_redo()
    }
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.edit(cx, |c| c.undo());
    }
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.edit(cx, |c| c.redo());
    }
    /// Replaces `range` as one undoable step (a host's replace or format).
    pub fn replace(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) {
        self.edit(cx, |c| c.replace(range, text));
    }
    /// The scroll offset `(left, top)` in CSS pixels.
    pub fn scroll_offset(&self) -> (f32, f32) {
        self.scroll
    }
    /// Scrolls to `(left, top)` CSS pixels (clamped at the next layout).
    pub fn set_scroll_offset(&mut self, offset: (f32, f32), cx: &mut Context<Self>) {
        self.scroll = (offset.0.max(0.0), offset.1.max(0.0));
        self.reveal = Reveal::None;
        cx.notify();
    }
    /// Selects `range` and centers it when it is outside the viewport (a search match).
    pub fn reveal_range(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        self.run(|c| c.set_selection(range.start, range.end));
        self.reveal = Reveal::Center(range.start, range.end);
        self.moved(false, cx);
    }
    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    // ---- plumbing ---------------------------------------------------------------------------

    /// Runs `f` over the shared document and this view's selections.
    fn run<R>(&mut self, f: impl FnOnce(&mut Commands) -> R) -> R {
        let model = self.model.clone();
        let mut shared = model.borrow_mut();
        let mut commands = Commands {
            doc: &mut shared.doc,
            cur: &mut self.cursors,
        };
        f(&mut commands)
    }

    /// Calls `f` on every other live view of the document.
    fn for_other_views(
        &mut self,
        cx: &mut Context<Self>,
        mut f: impl FnMut(&mut CodeEditor, &mut Context<CodeEditor>),
    ) {
        let me = cx.entity_id();
        let views = {
            let mut shared = self.model.borrow_mut();
            shared.views.retain(|v| v.upgrade().is_some());
            shared.views.clone()
        };
        for view in views {
            if view.entity_id() != me {
                let _ = view.update(cx, |view, cx| f(view, cx));
            }
        }
    }

    /// Another view changed the text: the selections move through its edits.
    fn follow(&mut self, edits: &[TextEdit], cx: &mut Context<Self>) {
        let before = self.cursors.all().to_vec();
        {
            let shared = self.model.borrow();
            self.cursors.transform(edits, shared.doc.buffer());
        }
        self.find.follow(edits);
        self.cursor_undo.clear();
        self.recorded = (
            self.model.borrow().doc.version(),
            self.cursors.all().to_vec(),
        );
        if self.cursors.all() != before.as_slice() {
            cx.emit(CodeEditorEvent::SelectionChanged);
        }
        cx.notify();
    }

    fn touch(&mut self, cx: &mut Context<Self>) {
        self.blink_from = appearance(cx).clock.now();
        cx.notify();
    }

    /// After a caret or selection move (or a change).
    fn moved(&mut self, reveal: bool, cx: &mut Context<Self>) {
        if reveal {
            self.reveal = Reveal::Caret;
        }
        self.word_occurrences = false;
        self.record_cursors();
        self.touch(cx);
        cx.emit(CodeEditorEvent::SelectionChanged);
    }

    /// Cursor undo keeps the selections before each move while the text stays.
    fn record_cursors(&mut self) {
        let version = self.model.borrow().doc.version();
        if version != self.recorded.0 {
            self.cursor_undo.clear();
        } else if self.cursors.all() != self.recorded.1.as_slice() {
            let previous = std::mem::take(&mut self.recorded.1);
            if self.cursor_undo.last() != Some(&previous) {
                self.cursor_undo.push(previous);
                if self.cursor_undo.len() > CURSOR_UNDO {
                    self.cursor_undo.remove(0);
                }
            }
        }
        self.recorded = (version, self.cursors.all().to_vec());
    }

    /// Runs an editing command: a change is reported once, from this view, and the other
    /// views follow it.
    fn edit(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Commands) -> Option<EditorChange>,
    ) {
        let before = self.cursors.all().to_vec();
        match self.run(f) {
            Some(change) => {
                let edits = change.edits.clone();
                self.find.follow(&edits);
                self.for_other_views(cx, |view, cx| view.follow(&edits, cx));
                cx.emit(CodeEditorEvent::Changed(change));
                self.moved(true, cx);
            }
            None if self.cursors.all() != before.as_slice() => self.moved(true, cx),
            None => {
                self.reveal = Reveal::Caret;
                self.touch(cx);
            }
        }
    }

    /// Runs a selection command; `reveal` scrolls to the primary caret when it moved.
    fn select(
        &mut self,
        cx: &mut Context<Self>,
        reveal: bool,
        f: impl FnOnce(&mut Commands) -> bool,
    ) {
        if self.run(f) {
            self.moved(reveal, cx);
        } else {
            if reveal {
                self.reveal = Reveal::Caret;
            }
            self.touch(cx);
        }
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let clip = Commands::copy_of(&self.model.borrow().doc, &self.cursors);
        self.write_clip(clip, cx);
    }

    fn write_clip(&mut self, clip: Clip, cx: &mut Context<Self>) {
        self.multi_clip = (!clip.parts.is_empty()).then(|| (clip.text.clone(), clip.parts.clone()));
        let item = if clip.whole_line {
            self.line_clip = Some(clip.text.clone());
            ClipboardItem::new_string_with_metadata(clip.text, LINE_CLIP.to_owned())
        } else {
            self.line_clip = None;
            ClipboardItem::new_string(clip.text)
        };
        cx.write_to_clipboard(item);
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        let Some(text) = item.text() else {
            return;
        };
        let whole_line = item.metadata().is_some_and(|m| m == LINE_CLIP)
            || self.line_clip.as_deref() == Some(text.as_str());
        let parts = self
            .multi_clip
            .as_ref()
            .filter(|(joined, _)| *joined == text)
            .map(|(_, parts)| parts.clone())
            .unwrap_or_default();
        let clip = Clip {
            text,
            whole_line,
            parts,
        };
        self.edit(cx, |c| c.paste(&clip));
    }

    fn scroll_lines(&mut self, lines: f32, cx: &mut Context<Self>) {
        self.scroll.1 = (self.scroll.1 + lines * self.style.line_height).max(0.0);
        self.reveal = Reveal::None;
        cx.notify();
    }

    /// Ctrl+U: back to the selections before the last cursor move.
    fn cursor_undo(&mut self, cx: &mut Context<Self>) {
        let version = self.model.borrow().doc.version();
        if version != self.recorded.0 {
            self.cursor_undo.clear();
        }
        let Some(previous) = self.cursor_undo.pop() else {
            return;
        };
        self.run(|c| c.set_selections(previous));
        self.recorded = (version, self.cursors.all().to_vec());
        self.reveal = Reveal::Caret;
        self.touch(cx);
        cx.emit(CodeEditorEvent::SelectionChanged);
    }

    /// Ctrl+D: the word at empty carets, then the next occurrence of the primary text.
    fn add_next_occurrence(&mut self, cx: &mut Context<Self>) {
        let session = self.word_occurrences;
        let single_caret = self.cursors.len() == 1 && self.cursors.primary().is_empty();
        let options = self.find.options;
        let (match_case, whole_word) = if session {
            (true, true)
        } else {
            (options.match_case, options.whole_word)
        };
        let found = self.run(|c| c.add_next_occurrence(match_case, whole_word));
        if let Some(range) = found {
            self.moved(false, cx);
            self.reveal = Reveal::Center(range.start, range.end);
        }
        self.word_occurrences = session || single_caret;
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // Keys of other focused elements inside the editor (its find widget) are theirs.
        if !self.focus.is_focused(window) {
            return;
        }
        // While the IME composes, its keys are its own.
        if self.model.borrow().doc.composing() {
            return;
        }
        let k = &event.keystroke;
        let control = k.modifiers.control || k.modifiers.platform;
        let (shift, alt) = (k.modifiers.shift, k.modifiers.alt);
        let ctrl = control && !alt;
        let editing = self.editing();
        let editable = editing == Editing::Enabled;
        let history = editing != Editing::ReadOnly;
        let page = self.frame.as_ref().map_or(1, |f| f.page_rows);
        let handled = match k.key.as_str() {
            "left" if !alt => {
                let motion = if ctrl { Motion::WordLeft } else { Motion::Left };
                self.select(cx, true, |c| c.move_caret(motion, shift));
                true
            }
            "right" if !alt => {
                let motion = if ctrl {
                    Motion::WordRight
                } else {
                    Motion::Right
                };
                self.select(cx, true, |c| c.move_caret(motion, shift));
                true
            }
            "up" | "down" if control && alt && !shift => {
                let down = k.key == "down";
                if let Some(offset) = self.run(|c| c.add_cursor_vertical(down)) {
                    self.moved(false, cx);
                    self.reveal = Reveal::Offset(offset);
                }
                true
            }
            "up" | "down" if alt && !control && editable => {
                let down = k.key == "down";
                if shift {
                    self.edit(cx, |c| c.copy_lines(down));
                } else {
                    self.edit(cx, |c| c.move_lines(down));
                }
                true
            }
            "up" if ctrl && !shift => {
                self.scroll_lines(-1.0, cx);
                true
            }
            "down" if ctrl && !shift => {
                self.scroll_lines(1.0, cx);
                true
            }
            "up" if !alt => {
                self.select(cx, true, |c| c.move_caret(Motion::Up, shift));
                true
            }
            "down" if !alt => {
                self.select(cx, true, |c| c.move_caret(Motion::Down, shift));
                true
            }
            "home" => {
                let motion = if ctrl {
                    Motion::DocStart
                } else {
                    Motion::LineStart
                };
                self.select(cx, true, |c| c.move_caret(motion, shift));
                true
            }
            "end" => {
                let motion = if ctrl {
                    Motion::DocEnd
                } else {
                    Motion::LineEnd
                };
                self.select(cx, true, |c| c.move_caret(motion, shift));
                true
            }
            "pageup" if !ctrl => {
                self.scroll.1 = (self.scroll.1 - page as f32 * self.style.line_height).max(0.0);
                self.select(cx, true, |c| c.move_caret(Motion::PageUp(page), shift));
                true
            }
            "pagedown" if !ctrl => {
                self.scroll.1 += page as f32 * self.style.line_height;
                self.select(cx, true, |c| c.move_caret(Motion::PageDown(page), shift));
                true
            }
            "a" if ctrl && !shift => {
                self.select(cx, false, |c| c.select_all());
                true
            }
            "a" if shift && alt && !control => {
                if editable {
                    self.edit(cx, |c| c.toggle_block_comment());
                }
                true
            }
            "c" | "insert" if ctrl && !shift => {
                self.copy(cx);
                true
            }
            "x" if ctrl && !shift && editable => {
                let (clip, change) = self.run(|c| c.cut());
                self.write_clip(clip, cx);
                self.edit(cx, |_| change);
                true
            }
            "delete" if shift && !ctrl && !alt && editable => {
                let (clip, change) = self.run(|c| c.cut());
                self.write_clip(clip, cx);
                self.edit(cx, |_| change);
                true
            }
            "v" if ctrl && !shift && editable => {
                self.paste(cx);
                true
            }
            "insert" if shift && !ctrl && editable => {
                self.paste(cx);
                true
            }
            "z" if ctrl && !shift && history => {
                self.undo(cx);
                true
            }
            "y" if ctrl && !shift && history => {
                self.redo(cx);
                true
            }
            "z" if ctrl && shift && history => {
                self.redo(cx);
                true
            }
            "backspace" if editable && !alt => {
                self.edit(cx, |c| c.backspace(ctrl));
                true
            }
            "delete" if editable && !alt && !shift => {
                self.edit(cx, |c| c.delete(ctrl));
                true
            }
            "enter" if editable && ctrl => {
                self.edit(cx, |c| c.insert_line(!shift));
                true
            }
            "enter" if editable && !control && !alt => {
                self.edit(cx, |c| c.newline());
                true
            }
            "tab" if editable && !control && !alt => {
                if shift {
                    self.edit(cx, |c| c.outdent());
                } else {
                    self.edit(cx, |c| c.tab());
                }
                true
            }
            "k" if ctrl && shift && editable => {
                self.edit(cx, |c| c.delete_lines());
                true
            }
            "l" if ctrl && !shift => {
                self.select(cx, true, |c| c.expand_line_selection());
                true
            }
            "l" if ctrl && shift => {
                let options = self.find.options;
                self.select(cx, true, |c| {
                    c.select_all_occurrences(options.match_case, options.whole_word)
                });
                true
            }
            "f" if ctrl && !shift => {
                self.open_find(false, true, window, cx);
                true
            }
            "h" if ctrl && !shift => {
                self.open_find(true, true, window, cx);
                true
            }
            "f3" if !control && !alt => {
                if !self.find.visible {
                    self.open_find(false, false, window, cx);
                }
                self.find_step(!shift, cx);
                true
            }
            "escape" if self.find.visible => {
                self.close_find(window, cx);
                true
            }
            "enter" if alt && !control && self.find.visible => {
                self.select_all_matches(window, cx);
                true
            }
            "c" | "w" | "r" | "l" if alt && !control && self.find.visible => {
                let toggle = match k.key.as_str() {
                    "c" => FindToggle::MatchCase,
                    "w" => FindToggle::WholeWord,
                    "r" => FindToggle::Regex,
                    _ => FindToggle::InSelection,
                };
                self.toggle_find(toggle, cx);
                true
            }
            "]" if ctrl && !shift && editable => {
                self.edit(cx, |c| c.indent_lines());
                true
            }
            "[" if ctrl && !shift && editable => {
                self.edit(cx, |c| c.outdent_lines());
                true
            }
            "/" if ctrl && editable => {
                self.edit(cx, |c| c.toggle_line_comment());
                true
            }
            "d" if ctrl && !shift => {
                self.add_next_occurrence(cx);
                true
            }
            "u" if ctrl && !shift => {
                self.cursor_undo(cx);
                true
            }
            "escape" if self.cursors.is_multiple() => {
                self.select(cx, true, |c| c.keep_primary());
                true
            }
            "escape" if !self.cursors.primary().is_empty() => {
                let head = self.cursors.primary().head;
                self.select(cx, false, |c| c.set_selection(head, head));
                true
            }
            _ => false,
        };
        if handled {
            cx.stop_propagation();
        }
    }

    /// The offset under a window position (clamped to the text).
    fn offset_at(&self, doc: &Document, frame: &Frame, position: Point<Pixels>) -> usize {
        let b = doc.buffer();
        let y = position.y - frame.origin.y;
        if y < px(0.0) {
            return 0;
        }
        let line = (y / frame.line_height).floor() as usize;
        if line >= b.line_count() {
            return b.len();
        }
        let x = position.x - frame.origin.x;
        let text = b.line(line);
        let start = b.line_start(line);
        let tab = doc.indent().size;
        if let Some(row) = frame.row(line) {
            let width = row.shaped.width();
            if x >= row.x0 && (x <= row.x0 + width || row.window.end == text.len()) {
                let shown = row.shaped.closest_index_for_x(x - row.x0);
                let column = row.window.start + from_display(&row.substitutes, shown);
                return b.clip(start + column.min(text.len()));
            }
        }
        let visible = (x / frame.advance).round().max(0.0) as usize;
        start + words::column_for_visible(text, visible, tab)
    }

    /// X of `offset` from the text origin.
    fn x_for(doc: &Document, frame: &Frame, offset: usize) -> Pixels {
        let b = doc.buffer();
        let p = b.point(offset);
        if let Some(row) = frame.row(p.line)
            && p.column >= row.window.start
            && p.column <= row.window.end
        {
            let shown = to_display(&row.substitutes, p.column - row.window.start);
            return row.x0 + row.shaped.x_for_index(shown);
        }
        let tab = doc.indent().size;
        frame.advance * words::visible_column(b.line(p.line), p.column, tab) as f32
    }

    fn mouse_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(frame) = self.frame.clone() else {
            return;
        };
        window.focus(&self.focus, cx);
        let after = self.cursors.all().to_vec();
        self.model.borrow_mut().doc.finish_composition(Some(after));
        for bar in &frame.bars {
            if bar.track.contains(&e.position) {
                let (along, start, length) = if bar.vertical {
                    (e.position.y, bar.thumb.top(), bar.thumb.size.height)
                } else {
                    (e.position.x, bar.thumb.left(), bar.thumb.size.width)
                };
                let grab = if along >= start && along <= start + length {
                    along - start
                } else {
                    // A track click centres the thumb under the pointer, then drags it.
                    length / 2.0
                };
                self.drag = Some(Drag::Thumb {
                    vertical: bar.vertical,
                    grab,
                });
                self.drag_thumb(&frame, bar.vertical, grab, e.position, cx);
                return;
            }
        }
        if !frame.text.contains(&e.position) && !frame.gutter.contains(&e.position) {
            return;
        }
        let (at, line_range, word_range) = {
            let shared = self.model.borrow();
            let doc = &shared.doc;
            let at = self.offset_at(doc, &frame, e.position);
            (
                at,
                doc.line_range(doc.buffer().line_of(at)),
                doc.word_range(at),
            )
        };
        let in_gutter = frame.gutter.contains(&e.position);
        if e.modifiers.alt && !e.modifiers.shift && !in_gutter && e.click_count <= 1 {
            // Alt+Click adds a caret (or removes the one there); a drag extends the new one.
            let added = self.run(|c| c.toggle_caret(at));
            let index = self
                .cursors
                .all()
                .iter()
                .position(|s| s.is_empty() && s.head == at);
            if let Some(index) = index {
                self.drag = Some(Drag::Select {
                    granularity: Granularity::Character,
                    origin: at..at,
                    index: Some(index),
                });
                self.pointer = Some(e.position);
            }
            if added {
                self.moved(false, cx);
            }
            return;
        }
        let (granularity, origin) = if in_gutter {
            (Granularity::Line, line_range)
        } else {
            match e.click_count {
                0 | 1 => (Granularity::Character, at..at),
                2 => (Granularity::Word, word_range),
                _ => (Granularity::Line, line_range),
            }
        };
        if granularity == Granularity::Character && e.modifiers.shift {
            let anchor = self.cursors.primary().anchor;
            self.run(|c| c.set_selection(anchor, at));
            self.drag = Some(Drag::Select {
                granularity,
                origin: anchor..anchor,
                index: None,
            });
        } else {
            self.run(|c| c.set_selection(origin.start, origin.end));
            self.drag = Some(Drag::Select {
                granularity,
                origin,
                index: None,
            });
        }
        self.pointer = Some(e.position);
        self.moved(true, cx);
    }

    fn drag_thumb(
        &mut self,
        frame: &Frame,
        vertical: bool,
        grab: Pixels,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(bar) = frame.bars.iter().find(|b| b.vertical == vertical) else {
            return;
        };
        let (along, track_start, track_len, thumb_len) = if vertical {
            (
                position.y,
                bar.track.top(),
                bar.track.size.height,
                bar.thumb.size.height,
            )
        } else {
            (
                position.x,
                bar.track.left(),
                bar.track.size.width,
                bar.thumb.size.width,
            )
        };
        let room = f32::from(track_len - thumb_len).max(1.0);
        let at = (f32::from(along - grab - track_start) / room).clamp(0.0, 1.0);
        if vertical {
            self.scroll.1 = at * bar.max;
        } else {
            self.scroll.0 = at * bar.max;
        }
        self.reveal = Reveal::None;
        cx.notify();
    }

    fn select_to(&mut self, frame: &Frame, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(Drag::Select {
            granularity,
            origin,
            index,
        }) = self.drag.clone()
        else {
            return;
        };
        let (anchor, head) = {
            let shared = self.model.borrow();
            let doc = &shared.doc;
            let at = self.offset_at(doc, frame, position);
            match granularity {
                Granularity::Character => (origin.start, at),
                Granularity::Word | Granularity::Line => {
                    let unit = if granularity == Granularity::Word {
                        doc.word_range(at)
                    } else {
                        doc.line_range(doc.buffer().line_of(at))
                    };
                    if unit.start < origin.start {
                        (origin.end, unit.start)
                    } else {
                        (origin.start, unit.end.max(origin.end))
                    }
                }
            }
        };
        let changed = match index {
            Some(i) if i < self.cursors.len() => {
                let mut sels = self.cursors.all().to_vec();
                sels[i] = Selection::new(anchor, head);
                self.run(|c| c.set_selections(sels))
            }
            Some(_) => false,
            None => self.run(|c| c.set_selection(anchor, head)),
        };
        if changed {
            self.moved(true, cx);
        }
    }

    fn mouse_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(frame) = self.frame.clone() else {
            return;
        };
        match self.drag.clone() {
            Some(Drag::Thumb { vertical, grab }) => {
                self.drag_thumb(&frame, vertical, grab, e.position, cx)
            }
            Some(Drag::Select { .. }) => {
                self.pointer = Some(e.position);
                self.select_to(&frame, e.position, cx);
            }
            None => {}
        }
    }

    fn mouse_up(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            self.pointer = None;
            cx.notify();
        }
    }

    fn wheel(&mut self, e: &ScrollEvent, frame: &Frame, cx: &mut Context<Self>) {
        let delta = e.delta.pixel_delta(frame.line_height);
        let (mut dx, mut dy) = (frame.metrics.css(delta.x), frame.metrics.css(delta.y));
        if e.modifiers.shift && dx == 0.0 {
            (dx, dy) = (dy, 0.0);
        }
        self.scroll.0 = (self.scroll.0 - dx).max(0.0);
        self.scroll.1 = (self.scroll.1 - dy).max(0.0);
        self.reveal = Reveal::None;
        cx.notify();
    }

    /// The accessible value: the primary caret's line (a whole document would be rebuilt
    /// every frame).
    fn accessible_line(&self) -> SharedString {
        let shared = self.model.borrow();
        let b = shared.doc.buffer();
        let line = b.line(b.line_of(self.cursors.primary().head));
        let mut end = line.len().min(1000);
        while !line.is_char_boundary(end) {
            end -= 1;
        }
        SharedString::from(line[..end].to_owned())
    }
}

/// UTF-8 range of UTF-16 range `units` inside `text`.
fn utf8_in(text: &str, units: Range<usize>) -> Range<usize> {
    let at = |target: usize| {
        let mut count = 0;
        for (i, c) in text.char_indices() {
            if count >= target {
                return i;
            }
            count += c.len_utf16();
        }
        text.len()
    };
    at(units.start)..at(units.end)
}

impl EntityInputHandler for CodeEditor {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let shared = self.model.borrow();
        let b = shared.doc.buffer();
        let r = b.span(b.from_utf16(range.start), b.from_utf16(range.end));
        adjusted.replace(b.to_utf16(r.start)..b.to_utf16(r.end));
        Some(b.slice(r).to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let s = self.cursors.primary();
        let shared = self.model.borrow();
        let b = shared.doc.buffer();
        Some(UTF16Selection {
            range: b.to_utf16(s.start())..b.to_utf16(s.end()),
            reversed: s.reversed(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let shared = self.model.borrow();
        let b = shared.doc.buffer();
        shared
            .doc
            .marked()
            .map(|r| b.to_utf16(r.start)..b.to_utf16(r.end))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let after = self.cursors.all().to_vec();
        self.model.borrow_mut().doc.finish_composition(Some(after));
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing() != Editing::Enabled {
            return;
        }
        let range = {
            let shared = self.model.borrow();
            let b = shared.doc.buffer();
            range.map(|r| b.from_utf16(r.start)..b.from_utf16(r.end))
        };
        self.edit(cx, |c| c.commit(range, text));
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing() != Editing::Enabled {
            return;
        }
        let range = {
            let shared = self.model.borrow();
            let b = shared.doc.buffer();
            range.map(|r| b.from_utf16(r.start)..b.from_utf16(r.end))
        };
        let selected = new_selected.map(|r| utf8_in(new_text, r));
        self.edit(cx, |c| c.compose(range, new_text, selected));
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let frame = self.frame.as_ref()?;
        let shared = self.model.borrow();
        let doc = &shared.doc;
        let b = doc.buffer();
        let (start, end) = (b.from_utf16(range.start), b.from_utf16(range.end));
        let line = b.line_of(start);
        let top = frame.origin.y + frame.line_height * line as f32;
        let x0 = frame.origin.x + Self::x_for(doc, frame, start);
        let x1 = if b.line_of(end) == line {
            frame.origin.x + Self::x_for(doc, frame, end)
        } else {
            x0 + frame.advance
        };
        Some(Bounds::from_corners(
            point(x0, top),
            point(x1.max(x0), top + frame.line_height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let frame = self.frame.as_ref()?;
        let shared = self.model.borrow();
        let at = self.offset_at(&shared.doc, frame, position);
        Some(shared.doc.buffer().to_utf16(at))
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.model.borrow().doc.buffer().len_utf16())
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.editing() == Editing::Enabled
    }
}

impl Render for CodeEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        if focused && !self.focused {
            // Gaining focus restarts the blink with a visible caret.
            self.blink_from = appearance(cx).clock.now();
        }
        self.focused = focused;
        let find = if self.find.visible {
            Some(self.render_find(window, cx))
        } else {
            None
        };
        div()
            .id(ElementId::Name("geppui-code-editor".into()))
            .role(gpui::Role::MultilineTextInput)
            .when_some(self.label.clone(), |el, label| el.aria_label(label))
            .aria_value(self.accessible_line())
            .track_focus(&self.focus)
            .key_context("CodeEditor")
            .size_full()
            .relative()
            .overflow_hidden()
            .on_key_down(cx.listener(Self::on_key))
            .child(EditorElement {
                editor: cx.entity(),
            })
            .children(find)
    }
}

struct EditorElement {
    editor: Entity<CodeEditor>,
}

struct Prepared {
    frame: Frame,
    colors: EditorColors,
    hitbox: Hitbox,
    text_hitbox: Hitbox,
    /// Scrollbar tracks over the text: an arrow, not an I-beam.
    bar_hitboxes: Vec<Hitbox>,
    /// Paint rectangles.
    current_lines: Vec<Bounds<Pixels>>,
    selections: Vec<Bounds<Pixels>>,
    /// Find in Selection's scope, the other matches, the current match and its lines.
    find_scope: Vec<Bounds<Pixels>>,
    find_matches: Vec<Bounds<Pixels>>,
    find_current: Vec<Bounds<Pixels>>,
    range_lines: Vec<Bounds<Pixels>>,
    carets: Vec<Bounds<Pixels>>,
    focused: bool,
    hovered_bar: Option<bool>,
}

impl Element for EditorElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepared;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = relative(1.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepared {
        self.editor.update(cx, |e, _| e.refresh_find());
        let theme = crate::theme(cx);
        let m = metrics(window, cx);
        let reduced = appearance(cx).reduced_motion;
        let now = appearance(cx).clock.now();
        let editor = self.editor.read(cx);
        let model = editor.model.clone();
        let mut shared = model.borrow_mut();
        let widest = shared.doc.widest_line();
        let doc = &mut shared.doc;
        let style = editor.style.clone();
        let colors = style.colors(&theme);
        let font = Font {
            family: style.font_family.clone(),
            features: FontFeatures::default(),
            fallbacks: (!style.font_fallbacks.is_empty())
                .then(|| FontFallbacks::from_fonts(style.font_fallbacks.clone())),
            weight: FontWeight::NORMAL,
            style: FontStyle::Normal,
        };
        let font_size = m.px(style.font_size);
        let line_height = m.px(style.line_height);
        let text_system = window.text_system().clone();
        let font_id = text_system.resolve_font(&font);
        let advance = text_system
            .advance(font_id, font_size, 'm')
            .map(|s| s.width)
            .unwrap_or(font_size * 0.55);
        let digit = text_system
            .advance(font_id, font_size, '0')
            .map(|s| s.width)
            .unwrap_or(advance);
        let tab = doc.indent().size;
        let language = doc.language();
        let lines = doc.buffer().line_count();
        let cursors = editor.cursors.clone();
        let primary = cursors.primary();
        let zone = editor.zone;

        // Gutter and text area.
        let digits = style.min_number_digits.max(lines.to_string().len());
        let number_width = (digit * digits as f32).round();
        let gutter_width = if style.line_numbers {
            m.px(style.gutter_before) + number_width + m.px(style.gutter_after)
        } else {
            m.px(4.0)
        };
        let gutter = Bounds {
            origin: bounds.origin,
            size: size(gutter_width.min(bounds.size.width), bounds.size.height),
        };
        let text = Bounds::from_corners(point(gutter.right(), bounds.top()), bounds.bottom_right());

        // Scroll ranges (CSS pixels) with overlay bars reserving their thickness.
        let lh_css = style.line_height;
        let adv_css = m.css(advance);
        let view = (m.css(text.size.width), m.css(text.size.height));
        let content = (
            (widest as f32 + 1.0) * adv_css,
            lines as f32 * lh_css + zone,
        );
        let (vbar, hbar) = bars_needed(content, view, style.vertical_scrollbar);
        let avail = (
            view.0 - if vbar { style.vertical_scrollbar } else { 0.0 },
            view.1
                - if hbar {
                    style.horizontal_scrollbar
                } else {
                    0.0
                },
        );
        let max = (
            (content.0 - avail.0).max(0.0),
            (content.1 - avail.1).max(0.0),
        );
        let (mut sx, mut sy) = editor.scroll;
        // Edge autoscroll while a selection drag holds the pointer outside the text.
        let mut autoscrolled = false;
        if let (Some(Drag::Select { .. }), Some(pointer)) = (&editor.drag, editor.pointer) {
            let above = m.css(text.top() - pointer.y);
            let below = m.css(pointer.y - text.bottom());
            if above > 0.0 {
                sy -= above.min(lh_css * 3.0);
                autoscrolled = true;
            } else if below > 0.0 {
                sy += below.min(lh_css * 3.0);
                autoscrolled = true;
            }
        }
        let reveal_x = |sx: &mut f32, x: f32| {
            let margin = (adv_css * 4.0).min(avail.0 / 3.0);
            if x < *sx {
                *sx = (x - margin).max(0.0);
            } else if x + style.cursor_width > *sx + avail.0 {
                *sx = x + style.cursor_width + margin - avail.0;
            }
        };
        let reveal_target = match editor.reveal {
            Reveal::Caret => Some(primary.head),
            Reveal::Offset(at) => Some(at),
            _ => None,
        };
        {
            let b = doc.buffer();
            if let Some(at) = reveal_target {
                let p = b.point(at);
                let top = p.line as f32 * lh_css + zone;
                if top < sy {
                    sy = top;
                } else if top + lh_css > sy + avail.1 {
                    sy = top + lh_css - avail.1;
                }
                let x = words::visible_column(b.line(p.line), p.column, tab) as f32 * adv_css;
                reveal_x(&mut sx, x);
            }
            if let Reveal::Center(start, end) = editor.reveal {
                let (first, last) = (b.line_of(start), b.line_of(end));
                let (top, bottom) = (
                    first as f32 * lh_css + zone,
                    (last + 1) as f32 * lh_css + zone,
                );
                if top < sy || bottom > sy + avail.1 {
                    sy = top - ((avail.1 - (bottom - top)) / 2.0).max(0.0);
                }
                let p = b.point(start);
                reveal_x(
                    &mut sx,
                    words::visible_column(b.line(p.line), p.column, tab) as f32 * adv_css,
                );
            }
        }
        sx = sx.clamp(0.0, max.0);
        sy = sy.clamp(0.0, max.1);

        // Visible rows.
        let first = ((sy - zone).max(0.0) / lh_css).floor() as usize;
        let last = ((((sy - zone) + view.1) / lh_css).ceil().max(0.0) as usize).min(lines);
        let marked = doc.marked();
        let caret_lines: Vec<usize> = {
            let b = doc.buffer();
            let mut v: Vec<usize> = cursors.all().iter().map(|s| b.line_of(s.head)).collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        let mut rows = Vec::with_capacity(last.saturating_sub(first));
        let mut tokens = Vec::new();
        for line in first..last {
            let (b, syntax) = (&doc.buffer, &mut doc.syntax);
            let text_line = b.line(line);
            let start = b.line_start(line);
            let window_range = if text_line.len() > LONG_LINE {
                let c0 = ((sx / adv_css).floor() as usize).saturating_sub(WINDOW_MARGIN);
                let c1 = ((sx + view.0) / adv_css).ceil() as usize + WINDOW_MARGIN;
                words::column_for_visible(text_line, c0, tab)
                    ..words::column_for_visible(text_line, c1, tab)
            } else {
                0..text_line.len()
            };
            syntax.line_tokens_in(b, line, window_range.clone(), &mut tokens);
            let x0 = advance * words::visible_column(text_line, window_range.start, tab) as f32;
            let (shown, substitutes) = display_text(text_line, window_range.clone(), tab);
            let line_marked = marked.as_ref().and_then(|r| {
                let (a, z) = (r.start.max(start), r.end.min(start + text_line.len()));
                (a < z).then(|| a - start..z - start)
            });
            let segments = row_segments(
                &window_range,
                &tokens,
                line_marked,
                |kind| colors.syntax.color(language, kind, colors.text),
                colors.text,
            );
            let underline = UnderlineStyle {
                thickness: m.px(1.0).max(px(1.0)),
                color: Some(colors.text),
                wavy: false,
            };
            let runs: Vec<TextRun> = segments
                .iter()
                .filter_map(|&(a, z, s)| {
                    let len = to_display(&substitutes, z) - to_display(&substitutes, a);
                    (len > 0).then(|| TextRun {
                        len,
                        font: Font {
                            weight: if s.bold {
                                FontWeight::BOLD
                            } else {
                                FontWeight::NORMAL
                            },
                            style: if s.italic {
                                FontStyle::Italic
                            } else {
                                FontStyle::Normal
                            },
                            ..font.clone()
                        },
                        color: s.color,
                        background_color: None,
                        underline: s.underline.then_some(underline),
                        strikethrough: None,
                    })
                })
                .collect();
            let runs = if shown.is_empty() { Vec::new() } else { runs };
            let shaped = text_system.shape_line(shown.into(), font_size, &runs, None);
            let number = style.line_numbers.then(|| {
                let label = (line + 1).to_string();
                let color = if caret_lines.binary_search(&line).is_ok() {
                    colors.active_line_number
                } else {
                    colors.line_number
                };
                let run = TextRun {
                    len: label.len(),
                    font: font.clone(),
                    color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                text_system.shape_line(label.into(), font_size, &[run], None)
            });
            rows.push(Row {
                line,
                window: window_range,
                x0,
                substitutes,
                shaped,
                number,
            });
        }
        let doc: &Document = doc;
        let b = doc.buffer();
        let mut frame = Frame {
            gutter,
            text,
            origin: point(text.left() - m.px(sx), text.top() - m.px(sy - zone)),
            line_height,
            advance,
            rows,
            bars: Vec::new(),
            page_rows: ((avail.1 / lh_css).floor() as usize)
                .saturating_sub(2)
                .max(1),
            metrics: m,
        };
        // The caret's precise x on a shaped line can differ from the column estimate.
        if let Some(at) = reveal_target {
            let x = m.css(CodeEditor::x_for(doc, &frame, at));
            let before = sx;
            reveal_x(&mut sx, x);
            sx = sx.clamp(0.0, max.0);
            frame.origin.x -= m.px(sx - before);
        }

        // Scrollbars over the text area's edges.
        let bar_for = |vertical: bool| {
            let (thickness, track) = if vertical {
                (
                    m.px(style.vertical_scrollbar),
                    Bounds::from_corners(
                        point(bounds.right() - m.px(style.vertical_scrollbar), text.top()),
                        point(
                            bounds.right(),
                            text.bottom()
                                - if hbar {
                                    m.px(style.horizontal_scrollbar)
                                } else {
                                    px(0.0)
                                },
                        ),
                    ),
                )
            } else {
                (
                    m.px(style.horizontal_scrollbar),
                    Bounds::from_corners(
                        point(
                            text.left(),
                            bounds.bottom() - m.px(style.horizontal_scrollbar),
                        ),
                        point(
                            bounds.right()
                                - if vbar {
                                    m.px(style.vertical_scrollbar)
                                } else {
                                    px(0.0)
                                },
                            bounds.bottom(),
                        ),
                    ),
                )
            };
            let (len, viewport, content, offset, maximum) = if vertical {
                (track.size.height, avail.1, content.1, sy, max.1)
            } else {
                (track.size.width, avail.0, content.0, sx, max.0)
            };
            let (start, length) = thumb_geometry(
                m.css(len),
                viewport,
                content,
                offset,
                MIN_THUMB.min(m.css(len)),
            )?;
            let thumb = if vertical {
                Bounds {
                    origin: point(track.left(), track.top() + m.px(start)),
                    size: size(thickness, m.px(length)),
                }
            } else {
                Bounds {
                    origin: point(track.left() + m.px(start), track.top()),
                    size: size(m.px(length), thickness),
                }
            };
            Some(Bar {
                vertical,
                track,
                thumb,
                max: maximum,
            })
        };
        frame.bars = [vbar.then(|| bar_for(true)), hbar.then(|| bar_for(false))]
            .into_iter()
            .flatten()
            .flatten()
            .collect();

        // Selections, caret lines and carets on the visible rows.
        let focused = editor.focused;
        let visible = if last > first {
            b.line_start(first)..b.line_end(last - 1)
        } else {
            0..0
        };
        // The rectangles of `range` on the visible rows (a line break as one advance).
        let rects = |range: Range<usize>, out: &mut Vec<Bounds<Pixels>>| {
            if range.end < visible.start || range.start > visible.end {
                return;
            }
            let (l0, l1) = (
                b.line_of(range.start).max(first),
                b.line_of(range.end).min(last.saturating_sub(1)),
            );
            for line in l0..=l1 {
                let (ls, le) = (b.line_start(line), b.line_end(line));
                if range.end < ls || range.start > le {
                    continue;
                }
                let (a, z) = (range.start.max(ls), range.end.min(le));
                let newline = range.start <= le && range.end > le;
                if a == z && !newline {
                    continue;
                }
                let x0 = CodeEditor::x_for(doc, &frame, a);
                let x1 =
                    CodeEditor::x_for(doc, &frame, z) + if newline { advance } else { px(0.0) };
                let top = frame.origin.y + line_height * line as f32;
                out.push(Bounds::from_corners(
                    point(frame.origin.x + x0, top),
                    point(frame.origin.x + x1, top + line_height),
                ));
            }
        };
        let mut selections = Vec::new();
        let mut carets = Vec::new();
        for sel in cursors.all() {
            if !sel.is_empty() {
                rects(sel.range(), &mut selections);
            }
            let head_line = b.line_of(sel.head);
            if (first..last).contains(&head_line) {
                carets.push(Bounds {
                    origin: point(
                        frame.origin.x + CodeEditor::x_for(doc, &frame, sel.head),
                        frame.origin.y + line_height * head_line as f32,
                    ),
                    size: size(m.px(style.cursor_width).max(px(1.0)), line_height),
                });
            }
        }
        // Find: the scope, every listed match on the visible rows (the current one
        // stronger) and the whole lines of the current match.
        let mut find_scope = Vec::new();
        let mut find_matches = Vec::new();
        let mut find_current = Vec::new();
        let mut range_lines = Vec::new();
        if editor.find.visible {
            for range in editor.find.scope.iter().flatten() {
                rects(range.clone(), &mut find_scope);
            }
            let matches = &editor.find.matches;
            let current = editor.find.current(primary);
            let from = matches.partition_point(|r| r.end < visible.start);
            for (i, range) in matches.iter().enumerate().skip(from) {
                if range.start > visible.end {
                    break;
                }
                if Some(i) == current {
                    rects(range.clone(), &mut find_current);
                } else {
                    rects(range.clone(), &mut find_matches);
                }
            }
            if let Some(i) = current {
                let range = &matches[i];
                for line in b.line_of(range.start).max(first)
                    ..=b.line_of(range.end).min(last.saturating_sub(1))
                {
                    range_lines.push(Bounds {
                        origin: point(text.left(), frame.origin.y + line_height * line as f32),
                        size: size(text.size.width, line_height),
                    });
                }
            }
        }
        let all_empty = cursors.all().iter().all(Selection::is_empty);
        let current_lines = if all_empty {
            caret_lines
                .iter()
                .filter(|l| (first..last).contains(l))
                .map(|&l| Bounds {
                    origin: point(text.left(), frame.origin.y + line_height * l as f32),
                    size: size(text.size.width, line_height),
                })
                .collect()
        } else {
            Vec::new()
        };
        let blink_on =
            reduced || (((now - editor.blink_from).max(0.0) / BLINK_MS) as u64).is_multiple_of(2);
        if !(focused && blink_on) {
            carets.clear();
        }
        let dragging_bar = match &editor.drag {
            Some(Drag::Thumb { vertical, .. }) => Some(*vertical),
            _ => None,
        };
        let pointer = editor.pointer;
        drop(shared);
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let text_hitbox = window.insert_hitbox(text, HitboxBehavior::Normal);
        let bar_hitboxes = frame
            .bars
            .iter()
            .map(|bar| window.insert_hitbox(bar.track, HitboxBehavior::Normal))
            .collect();
        let mouse = window.mouse_position();
        let hovered_bar = dragging_bar.or_else(|| {
            frame
                .bars
                .iter()
                .find(|bar| bar.track.contains(&mouse))
                .map(|bar| bar.vertical)
        });
        if autoscrolled {
            window.request_animation_frame();
        }
        self.editor.update(cx, |e, cx| {
            e.scroll = (sx, sy);
            e.reveal = Reveal::None;
            e.frame = Some(frame.clone());
            if autoscrolled && let Some(pointer) = pointer {
                e.select_to(&frame, pointer, cx);
            }
        });
        Prepared {
            frame,
            colors,
            hitbox,
            text_hitbox,
            bar_hitboxes,
            current_lines,
            selections,
            find_scope,
            find_matches,
            find_current,
            range_lines,
            carets,
            focused,
            hovered_bar,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        p: &mut Prepared,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.editor.read(cx).focus.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.editor.clone()),
            cx,
        );
        let colors = p.colors;
        let frame = &p.frame;
        let m = frame.metrics;
        window.paint_quad(fill(bounds, colors.background));
        let text = frame.text;
        window.with_content_mask(Some(ContentMask { bounds: text }), |window| {
            for &line in &p.current_lines {
                window.paint_quad(fill(line, colors.current_line));
                if let Some(border) = colors.current_line_border {
                    let mut frame_quad = outline(line, border, BorderStyle::Solid);
                    frame_quad.border_widths = m.px(2.0).into();
                    window.paint_quad(frame_quad);
                }
            }
            for &line in &p.range_lines {
                window.paint_quad(fill(line, colors.range_highlight));
            }
            for &r in &p.find_scope {
                window.paint_quad(fill(r, colors.find_scope));
            }
            let selection = if p.focused {
                colors.selection
            } else {
                colors.inactive_selection
            };
            for r in &p.selections {
                window.paint_quad(fill(*r, selection));
            }
            for &r in &p.find_matches {
                window.paint_quad(fill(r, colors.find_match_highlight));
            }
            for &r in &p.find_current {
                window.paint_quad(fill(r, colors.find_match));
            }
            for row in &frame.rows {
                let origin = point(
                    frame.origin.x + row.x0,
                    frame.origin.y + frame.line_height * row.line as f32,
                );
                let _ =
                    row.shaped
                        .paint(origin, frame.line_height, TextAlign::Left, None, window, cx);
            }
            for caret in &p.carets {
                window.paint_quad(fill(*caret, colors.cursor));
            }
        });
        let gutter = frame.gutter;
        let after = self.editor.read(cx).style.gutter_after;
        window.with_content_mask(Some(ContentMask { bounds: gutter }), |window| {
            window.paint_quad(fill(gutter, colors.gutter_background));
            let right = gutter.right() - m.px(after);
            for row in &frame.rows {
                if let Some(number) = &row.number {
                    let origin = point(
                        right - number.width(),
                        frame.origin.y + frame.line_height * row.line as f32,
                    );
                    let _ =
                        number.paint(origin, frame.line_height, TextAlign::Left, None, window, cx);
                }
            }
        });
        for bar in &frame.bars {
            let color = if p.hovered_bar == Some(bar.vertical) {
                colors.scrollbar_thumb_hover
            } else {
                colors.scrollbar_thumb
            };
            window.paint_quad(fill(bar.thumb, color));
        }
        window.set_cursor_style(CursorStyle::IBeam, &p.text_hitbox);
        for bar in &p.bar_hitboxes {
            window.set_cursor_style(CursorStyle::Arrow, bar);
        }

        let editor = self.editor.clone();
        let hitbox = p.hitbox.clone();
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && e.button == MouseButton::Left
                && hitbox.is_hovered(window)
            {
                editor.update(cx, |ed, cx| ed.mouse_down(e, window, cx));
                cx.stop_propagation();
            }
        });
        let editor = self.editor.clone();
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble && editor.read(cx).drag.is_some() {
                editor.update(cx, |ed, cx| ed.mouse_move(e, cx));
            }
        });
        let editor = self.editor.clone();
        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble && e.button == MouseButton::Left {
                editor.update(cx, |ed, cx| ed.mouse_up(cx));
            }
        });
        let editor = self.editor.clone();
        let hitbox = p.hitbox.clone();
        let frame = p.frame.clone();
        window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && hitbox.should_handle_scroll(window) {
                editor.update(cx, |ed, cx| ed.wheel(e, &frame, cx));
                cx.stop_propagation();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_substitutes_map_both_ways() {
        let (shown, subs) = display_text("a\tb\u{0}c", 0..5, 4);
        assert_eq!(shown, "a   b\u{2400}c");
        assert_eq!(to_display(&subs, 0), 0);
        assert_eq!(to_display(&subs, 2), 4, "after the tab");
        assert_eq!(to_display(&subs, 4), 8, "after the control picture");
        assert_eq!(from_display(&subs, 4), 2);
        assert_eq!(from_display(&subs, 2), 1, "inside a tab: its nearer side");
        assert_eq!(from_display(&subs, 3), 2);
        assert_eq!(from_display(&subs, 8), 4);
        assert_eq!(from_display(&subs, 9), 5);
        // A window keeps the line's tab stops.
        let (shown, _) = display_text("ab\tc", 1..4, 4);
        assert_eq!(shown, "b  c");
        assert_eq!(utf8_in("a😀b", 1..3), 1..5);
    }

    #[test]
    fn row_segments_split_at_tokens_and_composition() {
        let t = |start: u32, end: u32, kind| Token { start, end, kind };
        let tokens = [t(0, 3, TokenKind::Keyword), t(4, 7, TokenKind::String)];
        let text = gpui::black();
        let color = |kind: TokenKind| match kind {
            TokenKind::Keyword => gpui::red(),
            _ => gpui::blue(),
        };
        let segments = row_segments(&(0..9), &tokens, Some(5..6), color, text);
        let spans: Vec<(usize, usize, bool)> =
            segments.iter().map(|s| (s.0, s.1, s.2.underline)).collect();
        assert_eq!(
            spans,
            vec![
                (0, 3, false),
                (3, 4, false),
                (4, 5, false),
                (5, 6, true),
                (6, 7, false),
                (7, 9, false)
            ]
        );
        assert_eq!(segments[0].2.color, gpui::red());
        assert_eq!(segments[1].2.color, text);
        // A window of a long line keeps only its part, relative to the window.
        let segments = row_segments(&(2..6), &tokens, None, color, text);
        let spans: Vec<(usize, usize)> = segments.iter().map(|s| (s.0, s.1)).collect();
        assert_eq!(spans, vec![(0, 1), (1, 2), (2, 4)]);
    }
}
