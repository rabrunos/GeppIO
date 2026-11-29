//! The code editor view: [`CodeEditor`] holds an [`EditorState`] and draws it with a
//! line-number gutter, the caret's line, the selection, a blinking caret (steady with reduced
//! motion) and overlay scrollbars. Only visible lines are shaped; a line longer than
//! [`LONG_LINE`] bytes is shaped around the visible columns only, so megabyte documents and
//! minified lines scroll smoothly. Keyboard input follows Monaco's default Windows bindings;
//! text and IME composition arrive through GPUI's platform input handler.
//!
//! The host sizes the editor (it fills its parent), draws any frame or focus ring around it
//! and subscribes to [`CodeEditorEvent`].
use std::{ops::Range, time::Duration};

use gpui::{
    App, BorderStyle, Bounds, ClipboardItem, ContentMask, Context, CursorStyle, DispatchPhase,
    Element, ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle,
    Focusable, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, InteractiveElement, IntoElement, KeyDownEvent, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point,
    Render, ScrollEvent, ShapedLine, SharedString, StatefulInteractiveElement, Style, Styled,
    TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window, div, fill, outline, point,
    prelude::FluentBuilder, px, relative, size,
};

use super::state::{Clip, Editing, EditorChange, EditorState, Indent, Motion, Position, Selection};
use super::style::{EditorColors, EditorStyle};
use super::words;
use crate::scroll::{bars_needed, thumb_geometry};
use crate::{Metrics, appearance, metrics};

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

/// What the editor reports to its owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeEditorEvent {
    /// The text changed through the user (typing, deletion, clipboard, IME, undo, redo).
    Changed(EditorChange),
    /// The selection or caret moved (including after a change).
    SelectionChanged,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Reveal {
    None,
    Caret,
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

/// A multi-line code editor. Create it with `cx.new(CodeEditor::new)`.
pub struct CodeEditor {
    focus: FocusHandle,
    state: EditorState,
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
    /// Widest line in columns, for the version it was measured at.
    width: Option<(u64, usize)>,
    /// A whole line this editor copied, for platforms without clipboard metadata.
    line_clip: Option<String>,
}

impl EventEmitter<CodeEditorEvent> for CodeEditor {}

impl Focusable for CodeEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl CodeEditor {
    pub fn new(cx: &mut Context<Self>) -> Self {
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
        Self {
            focus: cx.focus_handle(),
            state: EditorState::default(),
            style: EditorStyle::default(),
            label: None,
            scroll: (0.0, 0.0),
            reveal: Reveal::None,
            frame: None,
            drag: None,
            pointer: None,
            blink_from: 0.0,
            focused: false,
            width: None,
            line_clip: None,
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
    pub fn set_style(&mut self, style: EditorStyle, cx: &mut Context<Self>) {
        self.style = style;
        cx.notify();
    }

    /// The model (text, selection, history, versions).
    pub fn state(&self) -> &EditorState {
        &self.state
    }
    pub fn text(&self) -> &str {
        self.state.text()
    }
    /// Replaces the document programmatically (no [`CodeEditorEvent::Changed`]): the history
    /// clears, the caret goes to the start and the view scrolls to the top. The indentation
    /// is detected from the text, falling back to four spaces.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.state.set_text(text);
        self.state.set_indent(super::state::detect_indent(
            self.state.text(),
            Indent::default(),
        ));
        self.scroll = (0.0, 0.0);
        self.reveal = Reveal::None;
        self.drag = None;
        self.width = None;
        cx.emit(CodeEditorEvent::SelectionChanged);
        cx.notify();
    }
    pub fn selection(&self) -> Selection {
        self.state.selection()
    }
    /// Selects `anchor..head` (byte offsets) and reveals the caret.
    pub fn set_selection(&mut self, anchor: usize, head: usize, cx: &mut Context<Self>) {
        self.state.set_selection(anchor, head);
        self.moved(true, cx);
    }
    /// The selection as UTF-16 offsets `(anchor, head)`.
    pub fn selection_utf16(&self) -> (usize, usize) {
        let s = self.state.selection();
        let b = self.state.buffer();
        (b.to_utf16(s.anchor), b.to_utf16(s.head))
    }
    /// Selects UTF-16 offsets `anchor..head` (a stored view state).
    pub fn set_selection_utf16(&mut self, anchor: usize, head: usize, cx: &mut Context<Self>) {
        let b = self.state.buffer();
        let (anchor, head) = (b.from_utf16(anchor), b.from_utf16(head));
        self.set_selection(anchor, head, cx);
    }
    /// The caret's line and UTF-16 column, both 1-based (the status bar's `Ln, Col`).
    pub fn cursor_position(&self) -> Position {
        self.state.position()
    }
    pub fn editing(&self) -> Editing {
        self.state.editing()
    }
    /// Locks or unlocks editing ([`Editing::HistoryOnly`] keeps undo and redo).
    pub fn set_editing(&mut self, editing: Editing, cx: &mut Context<Self>) {
        self.state.set_editing(editing);
        cx.notify();
    }
    pub fn indent(&self) -> Indent {
        self.state.indent()
    }
    pub fn set_indent(&mut self, indent: Indent, cx: &mut Context<Self>) {
        self.state.set_indent(indent);
        self.width = None;
        cx.notify();
    }
    /// Keeps at most `steps` undo steps and `bytes` of their text.
    pub fn set_history_limits(&mut self, steps: usize, bytes: usize) {
        self.state.history_mut().set_limits(steps, bytes);
    }
    /// Forgets the redo steps (a refused change the host undid must not come back).
    pub fn clear_redo(&mut self) {
        self.state.history_mut().clear_redo();
    }
    pub fn version(&self) -> u64 {
        self.state.version()
    }
    pub fn alternative_version(&self) -> u64 {
        self.state.alternative_version()
    }
    pub fn can_undo(&self) -> bool {
        self.state.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.state.can_redo()
    }
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        let change = self.state.undo();
        self.changed(change, cx);
    }
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        let change = self.state.redo();
        self.changed(change, cx);
    }
    /// Replaces `range` as one undoable step (a host's replace or format).
    pub fn replace(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) {
        let change = self.state.replace(range, text);
        self.changed(change, cx);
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
        self.state.set_selection(range.start, range.end);
        self.reveal = Reveal::Center(range.start, range.end);
        self.moved(false, cx);
    }
    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    fn touch(&mut self, cx: &mut Context<Self>) {
        self.blink_from = appearance(cx).clock.now();
        cx.notify();
    }

    /// After a caret or selection move.
    fn moved(&mut self, reveal: bool, cx: &mut Context<Self>) {
        if reveal {
            self.reveal = Reveal::Caret;
        }
        self.touch(cx);
        cx.emit(CodeEditorEvent::SelectionChanged);
    }

    /// After a command that may have changed the text.
    fn changed(&mut self, change: Option<EditorChange>, cx: &mut Context<Self>) {
        if let Some(change) = change {
            cx.emit(CodeEditorEvent::Changed(change));
            self.moved(true, cx);
        } else {
            self.touch(cx);
        }
    }

    fn motion(&mut self, motion: Motion, extend: bool, cx: &mut Context<Self>) {
        if self.state.move_caret(motion, extend) {
            self.moved(true, cx);
        } else {
            self.reveal = Reveal::Caret;
            self.touch(cx);
        }
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let clip = self.state.copy();
        self.write_clip(clip, cx);
    }

    fn write_clip(&mut self, clip: Clip, cx: &mut Context<Self>) {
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
        let change = self.state.paste(&Clip { text, whole_line });
        self.changed(change, cx);
    }

    fn scroll_lines(&mut self, lines: f32, cx: &mut Context<Self>) {
        self.scroll.1 = (self.scroll.1 + lines * self.style.line_height).max(0.0);
        self.reveal = Reveal::None;
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        // While the IME composes, its keys are its own.
        if self.state.composing() {
            return;
        }
        let k = &event.keystroke;
        let ctrl = (k.modifiers.control || k.modifiers.platform) && !k.modifiers.alt;
        let shift = k.modifiers.shift;
        let alt = k.modifiers.alt;
        let editable = self.state.editing() == Editing::Enabled;
        let history = self.state.editing() != Editing::ReadOnly;
        let page = self.frame.as_ref().map_or(1, |f| f.page_rows);
        let handled = match k.key.as_str() {
            "left" if !alt => {
                self.motion(
                    if ctrl { Motion::WordLeft } else { Motion::Left },
                    shift,
                    cx,
                );
                true
            }
            "right" if !alt => {
                self.motion(
                    if ctrl {
                        Motion::WordRight
                    } else {
                        Motion::Right
                    },
                    shift,
                    cx,
                );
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
                self.motion(Motion::Up, shift, cx);
                true
            }
            "down" if !alt => {
                self.motion(Motion::Down, shift, cx);
                true
            }
            "home" => {
                self.motion(
                    if ctrl {
                        Motion::DocStart
                    } else {
                        Motion::LineStart
                    },
                    shift,
                    cx,
                );
                true
            }
            "end" => {
                self.motion(
                    if ctrl {
                        Motion::DocEnd
                    } else {
                        Motion::LineEnd
                    },
                    shift,
                    cx,
                );
                true
            }
            "pageup" if !ctrl => {
                self.scroll.1 = (self.scroll.1 - page as f32 * self.style.line_height).max(0.0);
                self.motion(Motion::PageUp(page), shift, cx);
                true
            }
            "pagedown" if !ctrl => {
                self.scroll.1 += page as f32 * self.style.line_height;
                self.motion(Motion::PageDown(page), shift, cx);
                true
            }
            "a" if ctrl => {
                if self.state.select_all() {
                    self.moved(false, cx);
                }
                true
            }
            "c" if ctrl && !shift => {
                self.copy(cx);
                true
            }
            "insert" if ctrl && !shift => {
                self.copy(cx);
                true
            }
            "x" if ctrl && !shift && editable => {
                let (clip, change) = self.state.cut();
                self.write_clip(clip, cx);
                self.changed(change, cx);
                true
            }
            "delete" if shift && !ctrl && editable => {
                let (clip, change) = self.state.cut();
                self.write_clip(clip, cx);
                self.changed(change, cx);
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
                let change = self.state.backspace(ctrl);
                self.changed(change, cx);
                true
            }
            "delete" if editable && !alt && !shift => {
                let change = self.state.delete(ctrl);
                self.changed(change, cx);
                true
            }
            "enter" if editable && !ctrl && !alt => {
                let change = self.state.newline();
                self.changed(change, cx);
                true
            }
            "tab" if editable && !ctrl && !alt => {
                let change = if shift {
                    self.state.outdent()
                } else {
                    self.state.tab()
                };
                self.changed(change, cx);
                true
            }
            "escape" if !self.state.selection().is_empty() => {
                let head = self.state.selection().head;
                self.state.set_selection(head, head);
                self.moved(false, cx);
                true
            }
            _ => false,
        };
        if handled {
            cx.stop_propagation();
        }
    }

    /// The offset under a window position (clamped to the text).
    fn offset_at(&self, frame: &Frame, position: Point<Pixels>) -> usize {
        let b = self.state.buffer();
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
        let tab = self.state.indent().size;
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
    fn x_for(&self, frame: &Frame, offset: usize) -> Pixels {
        let b = self.state.buffer();
        let p = b.point(offset);
        if let Some(row) = frame.row(p.line)
            && p.column >= row.window.start
            && p.column <= row.window.end
        {
            let shown = to_display(&row.substitutes, p.column - row.window.start);
            return row.x0 + row.shaped.x_for_index(shown);
        }
        let tab = self.state.indent().size;
        frame.advance * words::visible_column(b.line(p.line), p.column, tab) as f32
    }

    fn mouse_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(frame) = self.frame.clone() else {
            return;
        };
        window.focus(&self.focus, cx);
        self.state.finish_composition();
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
        let at = self.offset_at(&frame, e.position);
        let b = self.state.buffer();
        let (granularity, origin) = if frame.gutter.contains(&e.position) {
            (Granularity::Line, self.state.line_range(b.line_of(at)))
        } else {
            match e.click_count {
                0 | 1 => (Granularity::Character, at..at),
                2 => (Granularity::Word, self.state.word_range(at)),
                _ => (Granularity::Line, self.state.line_range(b.line_of(at))),
            }
        };
        if granularity == Granularity::Character && e.modifiers.shift {
            let anchor = self.state.selection().anchor;
            self.state.set_selection(anchor, at);
            self.drag = Some(Drag::Select {
                granularity,
                origin: anchor..anchor,
            });
        } else {
            self.state.set_selection(origin.start, origin.end);
            self.drag = Some(Drag::Select {
                granularity,
                origin,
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
        }) = self.drag.clone()
        else {
            return;
        };
        let at = self.offset_at(frame, position);
        let b = self.state.buffer();
        let (anchor, head) = match granularity {
            Granularity::Character => (origin.start, at),
            Granularity::Word | Granularity::Line => {
                let unit = if granularity == Granularity::Word {
                    self.state.word_range(at)
                } else {
                    self.state.line_range(b.line_of(at))
                };
                if unit.start < origin.start {
                    (origin.end, unit.start)
                } else {
                    (origin.start, unit.end.max(origin.end))
                }
            }
        };
        if self.state.set_selection(anchor, head) {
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

    /// The widest line in visible columns (measured once per version).
    fn widest(&mut self) -> usize {
        let version = self.state.version();
        if let Some((v, w)) = self.width
            && v == version
        {
            return w;
        }
        let tab = self.state.indent().size;
        let widest = self
            .state
            .text()
            .split('\n')
            .map(|line| {
                if line.is_ascii() && !line.contains('\t') {
                    line.len()
                } else {
                    words::line_width(line, tab)
                }
            })
            .max()
            .unwrap_or(0);
        self.width = Some((version, widest));
        widest
    }

    /// The accessible value: the caret's line (a whole document would be rebuilt every frame).
    fn accessible_line(&self) -> SharedString {
        let b = self.state.buffer();
        let line = b.line(b.line_of(self.state.selection().head));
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
        let b = self.state.buffer();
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
        let s = self.state.selection();
        let b = self.state.buffer();
        Some(UTF16Selection {
            range: b.to_utf16(s.start())..b.to_utf16(s.end()),
            reversed: s.reversed(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let b = self.state.buffer();
        self.state
            .marked()
            .map(|r| b.to_utf16(r.start)..b.to_utf16(r.end))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.state.finish_composition();
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.editing() != Editing::Enabled {
            return;
        }
        let b = self.state.buffer();
        let range = range.map(|r| b.from_utf16(r.start)..b.from_utf16(r.end));
        let change = self.state.commit(range, text);
        self.changed(change, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.editing() != Editing::Enabled {
            return;
        }
        let b = self.state.buffer();
        let range = range.map(|r| b.from_utf16(r.start)..b.from_utf16(r.end));
        let selected = new_selected.map(|r| utf8_in(new_text, r));
        let change = self.state.compose(range, new_text, selected);
        self.changed(change, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let frame = self.frame.as_ref()?;
        let b = self.state.buffer();
        let (start, end) = (b.from_utf16(range.start), b.from_utf16(range.end));
        let line = b.line_of(start);
        let top = frame.origin.y + frame.line_height * line as f32;
        let x0 = frame.origin.x + self.x_for(frame, start);
        let x1 = if b.line_of(end) == line {
            frame.origin.x + self.x_for(frame, end)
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
        let at = self.offset_at(frame, position);
        Some(self.state.buffer().to_utf16(at))
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.state.buffer().len_utf16())
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.state.editing() == Editing::Enabled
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
        div()
            .id(ElementId::Name("geppui-code-editor".into()))
            .role(gpui::Role::MultilineTextInput)
            .when_some(self.label.clone(), |el, label| el.aria_label(label))
            .aria_value(self.accessible_line())
            .track_focus(&self.focus)
            .key_context("CodeEditor")
            .size_full()
            .overflow_hidden()
            .on_key_down(cx.listener(Self::on_key))
            .child(EditorElement {
                editor: cx.entity(),
            })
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
    current_line: Option<Bounds<Pixels>>,
    selections: Vec<Bounds<Pixels>>,
    caret: Option<Bounds<Pixels>>,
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
        let theme = crate::theme(cx);
        let m = metrics(window, cx);
        let reduced = appearance(cx).reduced_motion;
        let now = appearance(cx).clock.now();
        let widest = self.editor.update(cx, |e, _| e.widest());
        let editor = self.editor.read(cx);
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
        let state = &editor.state;
        let b = state.buffer();
        let tab = state.indent().size;
        let lines = b.line_count();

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
        let content = ((widest as f32 + 1.0) * adv_css, lines as f32 * lh_css);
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
        let head = state.selection().head;
        let caret_point = b.point(head);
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
        match editor.reveal {
            Reveal::Caret => {
                let top = caret_point.line as f32 * lh_css;
                if top < sy {
                    sy = top;
                } else if top + lh_css > sy + avail.1 {
                    sy = top + lh_css - avail.1;
                }
                let x = words::visible_column(b.line(caret_point.line), caret_point.column, tab)
                    as f32
                    * adv_css;
                reveal_x(&mut sx, x);
            }
            Reveal::Center(start, end) => {
                let (first, last) = (b.line_of(start), b.line_of(end));
                let (top, bottom) = (first as f32 * lh_css, (last + 1) as f32 * lh_css);
                if top < sy || bottom > sy + avail.1 {
                    sy = top - ((avail.1 - (bottom - top)) / 2.0).max(0.0);
                }
                let p = b.point(start);
                reveal_x(
                    &mut sx,
                    words::visible_column(b.line(p.line), p.column, tab) as f32 * adv_css,
                );
            }
            Reveal::None => {}
        }
        sx = sx.clamp(0.0, max.0);
        sy = sy.clamp(0.0, max.1);

        // Visible rows.
        let first = (sy / lh_css).floor() as usize;
        let last = (((sy + view.1) / lh_css).ceil() as usize).min(lines);
        let marked = state.marked();
        let mut rows = Vec::with_capacity(last.saturating_sub(first));
        for line in first..last {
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
            let x0 = advance * words::visible_column(text_line, window_range.start, tab) as f32;
            let (shown, substitutes) = display_text(text_line, window_range.clone(), tab);
            let base = TextRun {
                len: shown.len(),
                font: font.clone(),
                color: colors.text,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let mut runs = vec![base.clone()];
            if let Some(r) = &marked {
                let (a, z) = (
                    r.start.max(start + window_range.start),
                    r.end.min(start + window_range.end),
                );
                if a < z {
                    let (da, dz) = (
                        to_display(&substitutes, a - start - window_range.start),
                        to_display(&substitutes, z - start - window_range.start),
                    );
                    let underline = Some(UnderlineStyle {
                        thickness: m.px(1.0).max(px(1.0)),
                        color: Some(colors.text),
                        wavy: false,
                    });
                    runs = [(0, da, None), (da, dz, underline), (dz, shown.len(), None)]
                        .into_iter()
                        .filter(|(a, z, _)| z > a)
                        .map(|(a, z, underline)| TextRun {
                            len: z - a,
                            underline,
                            ..base.clone()
                        })
                        .collect();
                }
            }
            let runs = if shown.is_empty() { Vec::new() } else { runs };
            let shaped = text_system.shape_line(shown.into(), font_size, &runs, None);
            let number = style.line_numbers.then(|| {
                let label = (line + 1).to_string();
                let color = if line == caret_point.line {
                    colors.active_line_number
                } else {
                    colors.line_number
                };
                let run = TextRun {
                    len: label.len(),
                    color,
                    ..base.clone()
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
        let mut frame = Frame {
            gutter,
            text,
            origin: point(text.left() - m.px(sx), text.top() - m.px(sy)),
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
        if editor.reveal != Reveal::None {
            let x = m.css(editor.x_for(&frame, head));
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

        // Selection, caret's line and caret.
        let selection = state.selection();
        let focused = editor.focused;
        let mut selections = Vec::new();
        if !selection.is_empty() {
            let range = selection.range();
            for row in &frame.rows {
                let (ls, le) = (b.line_start(row.line), b.line_end(row.line));
                if range.end < ls || range.start > le {
                    continue;
                }
                let (a, z) = (range.start.max(ls), range.end.min(le));
                let newline = range.start <= le && range.end > le;
                if a == z && !newline {
                    continue;
                }
                let x0 = editor.x_for(&frame, a);
                let x1 = editor.x_for(&frame, z) + if newline { advance } else { px(0.0) };
                let top = frame.origin.y + line_height * row.line as f32;
                selections.push(Bounds::from_corners(
                    point(frame.origin.x + x0, top),
                    point(frame.origin.x + x1, top + line_height),
                ));
            }
        }
        let caret_top = frame.origin.y + line_height * caret_point.line as f32;
        let current_line = selection.is_empty().then(|| Bounds {
            origin: point(text.left(), caret_top),
            size: size(text.size.width, line_height),
        });
        let blink_on =
            reduced || (((now - editor.blink_from).max(0.0) / BLINK_MS) as u64).is_multiple_of(2);
        let caret = (focused && blink_on).then(|| Bounds {
            origin: point(frame.origin.x + editor.x_for(&frame, head), caret_top),
            size: size(m.px(style.cursor_width).max(px(1.0)), line_height),
        });
        let dragging_bar = match &editor.drag {
            Some(Drag::Thumb { vertical, .. }) => Some(*vertical),
            _ => None,
        };
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let text_hitbox = window.insert_hitbox(text, HitboxBehavior::Normal);
        let bar_hitboxes = frame
            .bars
            .iter()
            .map(|bar| window.insert_hitbox(bar.track, HitboxBehavior::Normal))
            .collect();
        let pointer = window.mouse_position();
        let hovered_bar = dragging_bar.or_else(|| {
            frame
                .bars
                .iter()
                .find(|bar| bar.track.contains(&pointer))
                .map(|bar| bar.vertical)
        });
        if autoscrolled {
            window.request_animation_frame();
        }
        let pointer = editor.pointer;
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
            current_line,
            selections,
            caret,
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
            if let Some(line) = p.current_line {
                window.paint_quad(fill(line, colors.current_line));
                if let Some(border) = colors.current_line_border {
                    let mut frame_quad = outline(line, border, BorderStyle::Solid);
                    frame_quad.border_widths = m.px(2.0).into();
                    window.paint_quad(frame_quad);
                }
            }
            let selection = if p.focused {
                colors.selection
            } else {
                colors.inactive_selection
            };
            for r in &p.selections {
                window.paint_quad(fill(*r, selection));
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
            if let Some(caret) = p.caret {
                window.paint_quad(fill(caret, colors.cursor));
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
}
