//! The document session of this window (`files-editor/session.ts`, `FileEditor.tsx`,
//! `main/document-bridge.ts`): one registry of up to eight documents shared by GeppIO
//! Code's editor card and the `host:file-editor` widget, each with its own
//! [`geppui::editor::CodeEditor`] (LF model, undo history, selection, scroll).
//!
//! - Every disk operation runs off the UI thread ([`document_fs`]); while one runs, or while
//!   a native dialog is open, the session is busy: every control is disabled and every
//!   editor is read-only, as the reference locks its editors. One operation at a time.
//! - Native dialogs are task dialogs on a thread of their own ([`crate::platform::choose`]),
//!   with the reference's texts, buttons and default button ([`dialogs`]). The file pickers
//!   are GPUI's (the system dialogs keep their own titles; only the open button is named).
//! - A model change becomes the exact draft through the reference presentation's sequence
//!   ([`EndingsLedger`], the window's [`DocumentHistoryBudget`], [`Registry::propose`]); a
//!   refused change is undone in the model; a history that is full makes that tab
//!   history-only (undo and redo stay).
//! - Paths stay in the host's evidence map; the registry, the UI and the trace see names.
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use geppio_core::document::draft::ModelStep;
use geppio_core::document::edits::apply_document_changes;
use geppio_core::document::eol::{document_eol, editor_text, model_endings};
use geppio_core::document::history::{self, edit_cost};
use geppio_core::document::registry::{DocumentId, Location, Registry, SaveStatus, save_summary};
use geppio_core::document::status::{self, DocumentState, FeedbackDocument};
use geppio_core::document::{
    DOCUMENT_LANGUAGES, DocumentError, DocumentHistoryBudget, DocumentLanguage, EndingsLedger,
    TextChange, codec, dialogs, registry,
};
use geppio_core::explorer::NodeId;
use geppui::editor::{
    ChangeKind, CodeEditor, CodeEditorEvent, Editing, EditorChange, EditorColors, EditorStyle,
};
use geppui::{Metrics, Theme, button, css_weight, titled};
use gpui::{
    AnyElement, AppContext, AsyncApp, ClipboardItem, Context, Div, Entity, FocusHandle,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, PathPromptOptions,
    SharedString, StatefulInteractiveElement, Styled, WeakEntity, Window, div,
    prelude::FluentBuilder,
};

use crate::document_fs::{self, Destination, Evidence, Opened};
use crate::workbench::Workbench;

/// `FileEditor.tsx`'s pilot note.
const LIMIT_NOTE: &str = "Piloto para arquivos comuns em pasta privada. Salvar substitui o arquivo: permissões específicas e metadados adicionais do Windows não são preservados.";
/// Monaco's `ariaLabel`.
const EDITOR_LABEL: &str = "Conteúdo do arquivo";
const COPIED: &str = "Rascunho copiado.";

/// The window's documents and their editors.
pub struct DocumentUi {
    pub registry: Registry,
    /// The host side of each file document: its path and disk witness.
    evidence: HashMap<DocumentId, Evidence>,
    editors: HashMap<DocumentId, Entity<CodeEditor>>,
    ledgers: HashMap<DocumentId, EndingsLedger>,
    /// Accepted history shared by the window's tabs (`DocumentHistoryBudget` of the
    /// presentation: 32 MiB after every slot's reserve, 20,000 versions per tab).
    budget: DocumentHistoryBudget,
    /// Tabs that reached a history limit or needed a repair: history only.
    limited: HashSet<DocumentId>,
    tab_focus: HashMap<DocumentId, FocusHandle>,
    /// A disk operation or a native dialog is running.
    pub busy: bool,
    /// The feedback line's notice (`state.notice`).
    pub notice: Option<String>,
    /// Editor versions produced by the host itself (a refusal's undo or repair): their
    /// change events, which GPUI delivers after the update, are not edits.
    ignored: HashSet<(DocumentId, u64)>,
    /// The window close asks about each draft.
    closing: bool,
    /// Every draft was resolved for the window close.
    close_resolved: bool,
    /// Folders a Save As destination may not lie in (the app profiles).
    protected: Vec<PathBuf>,
}

impl DocumentUi {
    pub fn new(protected: Vec<PathBuf>) -> Self {
        Self {
            registry: Registry::new(),
            evidence: HashMap::new(),
            editors: HashMap::new(),
            ledgers: HashMap::new(),
            budget: DocumentHistoryBudget::presentation(),
            limited: HashSet::new(),
            tab_focus: HashMap::new(),
            busy: false,
            notice: None,
            ignored: HashSet::new(),
            closing: false,
            close_resolved: false,
            protected,
        }
    }

    pub fn active_editor(&self) -> Option<&Entity<CodeEditor>> {
        self.registry
            .active_id()
            .and_then(|id| self.editors.get(&id))
    }
}

/// How one save ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SaveEnd {
    Done,
    Canceled,
    Failed,
}

/// What a save needs from the UI thread.
struct SaveJob {
    untitled: bool,
    text: String,
    bytes: Result<Vec<u8>, DocumentError>,
    evidence: Option<Evidence>,
    name: String,
    /// The Save As picker's starting folder (the project's, else none).
    folder: PathBuf,
    protected: Vec<PathBuf>,
    /// The paths other documents hold (lower case): a Save As may not take them.
    reserved: Vec<String>,
    owner: Option<isize>,
}

/// A native message box on a thread of its own; Escape and failures answer its cancel.
async fn ask(cx: &mut AsyncApp, owner: Option<isize>, dialog: dialogs::MessageBox) -> usize {
    let cancel = dialog.cancel;
    let (sender, receiver) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("geppio-document-dialog".into())
        .spawn(move || {
            let answer = crate::platform::choose(
                owner,
                dialog.title,
                &dialog.message,
                &dialog.detail,
                dialog.buttons,
                dialog.default,
                dialog.warning,
            );
            let _ = sender.send(answer.unwrap_or(dialog.cancel));
        });
    if spawned.is_err() {
        return cancel;
    }
    cx.background_executor()
        .spawn(async move { receiver.recv().unwrap_or(cancel) })
        .await
}

/// A picked path as the plain drive spelling the document side uses.
fn picked_path(path: &std::path::Path) -> Option<String> {
    let text = path.to_str()?;
    let text = text.strip_prefix(r"\\?\").unwrap_or(text);
    let bytes = text.as_bytes();
    let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\";
    drive.then(|| text.to_owned())
}

/// Saves the document `id` (`saveDocument`): an untitled document, or `choose`, asks for a
/// destination (Save As); a file document is saved over its file.
async fn save_document(
    this: WeakEntity<Workbench>,
    id: DocumentId,
    choose: bool,
    cx: &mut AsyncApp,
) -> SaveEnd {
    let Ok(Some(job)) = this.update(cx, |this, _| this.document_save_job(id)) else {
        return SaveEnd::Failed;
    };
    let bytes = match job.bytes {
        Ok(bytes) => bytes,
        Err(code) => {
            let _ = this.update(cx, |this, cx| this.document_failed(id, code, cx));
            return SaveEnd::Failed;
        }
    };
    if !job.untitled && !choose {
        let Some(evidence) = job.evidence else {
            return SaveEnd::Failed;
        };
        let result = cx
            .background_executor()
            .spawn(async move { document_fs::save(&evidence, &bytes) })
            .await;
        return match result {
            Ok(evidence) => {
                let _ = this.update(cx, |this, cx| {
                    this.document_saved(id, evidence, job.text, false, cx)
                });
                SaveEnd::Done
            }
            Err(code) => {
                let _ = this.update(cx, |this, cx| this.document_failed(id, code, cx));
                SaveEnd::Failed
            }
        };
    }
    // Save As: the system picker, then the destination's checks off the UI thread.
    let picked = cx.update(|cx| cx.prompt_for_new_path(&job.folder, Some(&job.name)));
    let path = match picked.await {
        Ok(Ok(Some(path))) => path,
        _ => return SaveEnd::Canceled,
    };
    let Some(path) = picked_path(&path) else {
        let _ = this.update(cx, |this, cx| {
            this.document_failed(id, DocumentError::Unsupported, cx)
        });
        return SaveEnd::Failed;
    };
    if job.reserved.contains(&path.to_lowercase()) {
        let _ = this.update(cx, |this, cx| {
            this.document_failed(id, DocumentError::Conflict, cx)
        });
        return SaveEnd::Failed;
    }
    let protected = job.protected;
    let checked = path.clone();
    let destination = cx
        .background_executor()
        .spawn(async move { document_fs::destination(&checked, &protected) })
        .await;
    let destination: Destination = match destination {
        Ok(destination) => destination,
        Err(code) => {
            let _ = this.update(cx, |this, cx| this.document_failed(id, code, cx));
            return SaveEnd::Failed;
        }
    };
    // Save As onto the document's own file: the disk must still be what the document read
    // (`documents.ts` refuses with `conflict` otherwise, a deleted file included), else an
    // external change is lost. The spelling's case may differ; everything else must match.
    let own = job
        .evidence
        .as_ref()
        .filter(|own| own.path.to_lowercase() == path.to_lowercase());
    let changed = |own: &Evidence| {
        destination.existing.as_ref().is_none_or(|existing| {
            existing.chain != own.chain
                || existing.stamp != own.stamp
                || existing.size != own.size
                || existing.bytes != own.bytes
        })
    };
    if own.is_some_and(changed) {
        let _ = this.update(cx, |this, cx| {
            this.document_failed(id, DocumentError::Conflict, cx)
        });
        return SaveEnd::Failed;
    }
    let result = match destination.existing.clone() {
        Some(existing) => {
            if ask(cx, job.owner, dialogs::overwrite(&path)).await != 1 {
                return SaveEnd::Canceled;
            }
            cx.background_executor()
                .spawn(async move { document_fs::save(&existing, &bytes) })
                .await
        }
        None => {
            cx.background_executor()
                .spawn(async move { document_fs::create(&destination, &bytes) })
                .await
        }
    };
    match result {
        Ok(evidence) => {
            let _ = this.update(cx, |this, cx| {
                this.document_saved(id, evidence, job.text, true, cx)
            });
            SaveEnd::Done
        }
        Err(code) => {
            let _ = this.update(cx, |this, cx| this.document_failed(id, code, cx));
            SaveEnd::Failed
        }
    }
}

impl Workbench {
    /// `disabled` of the toolbar: an operation or dialog, Edit (`session.locked`) or the
    /// window close (the drafts' decisions, then the project's memory until the window goes).
    pub(crate) fn documents_disabled(&self) -> bool {
        self.documents.busy || self.editing() || self.window_closing() || self.explorer_writing()
    }

    /// An Explorer write is running (`busy` is one flag in the reference): no document may
    /// save, open or change while a rename may move one of them.
    fn explorer_writing(&self) -> bool {
        self.explorer.form.as_ref().is_some_and(|f| f.submitting)
    }

    /// The window close has begun: the drafts are being decided, or they were decided and
    /// the window closes once the project is remembered. Nothing may change a draft then.
    fn window_closing(&self) -> bool {
        self.documents.closing || self.explorer.closing != crate::explorer_view::Closing::Open
    }

    /// The open documents' paths, lowercased (`workspace.hasFileBinding`): the Explorer
    /// refuses to write over or rename them.
    pub(crate) fn document_bound_paths(&self) -> Vec<String> {
        self.documents
            .evidence
            .values()
            .map(|e| e.path.to_lowercase())
            .collect()
    }

    /// The Explorer renamed an open document's file (the reference's rename binding): when
    /// the file read again at the new name is the same file with the same bytes, the document
    /// takes the new name, label, location and evidence and keeps its draft; otherwise the
    /// binding is unconfirmed and saving stays refused until a reload.
    pub(crate) fn document_renamed(
        &mut self,
        from: &str,
        result: Result<Evidence, DocumentError>,
        cx: &mut Context<Self>,
    ) {
        let from = from.to_lowercase();
        let Some((id, old)) = self
            .documents
            .evidence
            .iter()
            .find(|(_, e)| e.path.to_lowercase() == from)
            .map(|(id, e)| (*id, e.clone()))
        else {
            return;
        };
        match result {
            Ok(evidence)
                if document_fs::same_file(evidence.stamp.identity, old.stamp.identity)
                    && evidence.bytes == old.bytes =>
            {
                let (name, label) = document_fs::name_and_label(&evidence.path);
                let location = self.project_folder().and_then(|(root, folder)| {
                    document_fs::names_below(&folder, &evidence.path)
                        .map(|names| Location { root, names })
                });
                self.documents.evidence.insert(id, evidence);
                self.documents.registry.relocate(id, name, label, location);
            }
            _ => {
                // The old path no longer names the file: a save must not recreate it there.
                self.documents.registry.set_error(
                    id,
                    DocumentError::Unconfirmed,
                    geppio_core::explorer::write::RENAME_UNCONFIRMED,
                );
                self.documents.notice =
                    Some(geppio_core::explorer::write::RENAME_UNCONFIRMED.to_owned());
            }
        }
        cx.notify();
    }

    /// The open project's id and folder, for the documents' locations.
    fn project_folder(&self) -> Option<(u64, String)> {
        let root = self.explorer.session.root()?.id;
        let folder = self.explorer.root_folder()?;
        Some((root.0, folder))
    }

    /// Every editor's mode: read-only while busy or in Edit, history-only when limited.
    pub(crate) fn document_sync_editing(&mut self, cx: &mut Context<Self>) {
        let locked = self.documents_disabled();
        let theme = geppui::theme(cx).name;
        let colors = EditorColors::monaco(theme);
        let editors: Vec<(DocumentId, Entity<CodeEditor>)> = self
            .documents
            .editors
            .iter()
            .map(|(id, e)| (*id, e.clone()))
            .collect();
        for (id, editor) in editors {
            let wanted = if locked {
                Editing::ReadOnly
            } else if self.documents.limited.contains(&id) {
                Editing::HistoryOnly
            } else {
                Editing::Enabled
            };
            let (mode, style) = {
                let e = editor.read(cx);
                (e.editing(), e.style().colors)
            };
            if mode != wanted || style != Some(colors) {
                editor.update(cx, |e, cx| {
                    if e.editing() != wanted {
                        e.set_editing(wanted, cx);
                    }
                    if e.style().colors != Some(colors) {
                        let style = EditorStyle {
                            colors: Some(colors),
                            ..e.style().clone()
                        };
                        e.set_style(style, cx);
                    }
                });
            }
        }
    }

    /// A new editor for document `id` holding `text` (exact; the editor keeps its LF model).
    fn document_editor(&mut self, id: DocumentId, text: &str, cx: &mut Context<Self>) {
        let colors = EditorColors::monaco(geppui::theme(cx).name);
        let editor = cx.new(|cx| {
            let mut editor = CodeEditor::new(cx).label(EDITOR_LABEL);
            editor.set_style(
                EditorStyle {
                    colors: Some(colors),
                    ..EditorStyle::default()
                },
                cx,
            );
            editor.set_text(text, cx);
            editor
        });
        cx.subscribe(&editor, move |this, _, event: &CodeEditorEvent, cx| {
            this.document_editor_event(id, event, cx)
        })
        .detach();
        let version = editor.read(cx).alternative_version();
        self.documents
            .ledgers
            .insert(id, EndingsLedger::new(version, text));
        self.documents.editors.insert(id, editor);
        self.documents.tab_focus.insert(id, cx.focus_handle());
    }

    fn document_editor_event(
        &mut self,
        id: DocumentId,
        event: &CodeEditorEvent,
        cx: &mut Context<Self>,
    ) {
        if let CodeEditorEvent::Changed(change) = event
            && !self.documents.ignored.remove(&(id, change.version))
        {
            self.document_change(id, change, cx);
        }
        cx.notify();
    }

    /// `onDidChangeContent`: the exact draft for the model's new version, charged to the
    /// history budget unless it returns to a known version; a refusal is undone in the model.
    fn document_change(&mut self, id: DocumentId, change: &EditorChange, cx: &mut Context<Self>) {
        let Some(editor) = self.documents.editors.get(&id).cloned() else {
            return;
        };
        let Some(document) = self.documents.registry.get(id) else {
            return;
        };
        let (exact, disk) = (document.draft.clone(), document.disk.clone());
        let step = match change.kind {
            ChangeKind::Edit => ModelStep::Edit,
            ChangeKind::Undo => ModelStep::Undo,
            ChangeKind::Redo => ModelStep::Redo,
        };
        let version = change.alternative_version;
        let changes: Vec<TextChange> = change
            .edits
            .iter()
            .map(|e| TextChange::new(e.range.start, e.range.len(), e.text.clone()))
            .collect();
        let ledger = self.documents.ledgers.entry(id).or_default();
        let candidate = {
            let model = editor.read(cx).text();
            // The edits apply one after another; the last one gives the model's version.
            let newline = geppio_core::document::eol::first_newline(&disk).unwrap_or("\n");
            let (last, earlier) = changes
                .split_last()
                .map_or((None, &[][..]), |(l, e)| (Some(l), e));
            let mut text = Ok(exact.clone());
            for change in earlier {
                text = text.and_then(|t| {
                    apply_document_changes(&t, std::slice::from_ref(change), newline)
                });
            }
            match (text, last) {
                (Ok(text), Some(last)) => ledger.candidate(
                    &text,
                    &disk,
                    std::slice::from_ref(last),
                    step,
                    version,
                    model,
                ),
                (Ok(text), None) => {
                    Ok(geppio_core::document::draft::Candidate { text, known: false })
                }
                (Err(e), _) => Err(e),
            }
        };
        let key = id.0.to_string();
        let accepted = match candidate {
            Ok(candidate) => {
                let cost = edit_cost(
                    model_endings(&candidate.text).len(),
                    change
                        .edits
                        .iter()
                        .map(|e| (e.removed_utf16, e.inserted_utf16())),
                );
                let capacity = candidate.known
                    || (!self.documents.limited.contains(&id)
                        && self.documents.budget.fits(&key, cost));
                if !capacity {
                    self.documents.limited.insert(id);
                    self.documents.notice = Some(history::HISTORY_LIMIT_NOTICE.to_owned());
                }
                if capacity && self.documents.registry.propose(id, &candidate.text) {
                    if !candidate.known {
                        self.documents.budget.retain(&key, cost);
                    }
                    let draft = self
                        .documents
                        .registry
                        .get(id)
                        .map(|d| d.draft.clone())
                        .unwrap_or_default();
                    if let Some(ledger) = self.documents.ledgers.get_mut(&id) {
                        ledger.record(version, &draft);
                    }
                    true
                } else {
                    false
                }
            }
            Err(_) => false,
        };
        if !accepted {
            self.document_refuse(id, change.kind, &exact, &editor, cx);
        }
        self.document_sync_editing(cx);
    }

    /// Undoes a refused model change; when the model still differs from the draft, replaces
    /// it with the draft once and keeps the tab history-only (the reference's repair).
    fn document_refuse(
        &mut self,
        id: DocumentId,
        kind: ChangeKind,
        exact: &str,
        editor: &Entity<CodeEditor>,
        cx: &mut Context<Self>,
    ) {
        let before = editor.read(cx).version();
        editor.update(cx, |e, cx| {
            if kind == ChangeKind::Undo {
                e.redo(cx);
            } else {
                e.undo(cx);
            }
            e.clear_redo();
        });
        self.document_ignore_since(id, editor, before, cx);
        let model = editor_text(exact).into_owned();
        if editor.read(cx).text() != model {
            let before = editor.read(cx).version();
            editor.update(cx, |e, cx| {
                let len = e.text().len();
                e.replace(0..len, &model, cx);
                e.clear_redo();
            });
            self.document_ignore_since(id, editor, before, cx);
            self.documents.limited.insert(id);
            self.documents.notice = Some(history::EDIT_REPAIRED_NOTICE.to_owned());
        }
        let version = editor.read(cx).alternative_version();
        if let Some(ledger) = self.documents.ledgers.get_mut(&id) {
            ledger.record(version, exact);
        }
    }

    /// Marks the editor versions after `before` as the host's own changes.
    fn document_ignore_since(
        &mut self,
        id: DocumentId,
        editor: &Entity<CodeEditor>,
        before: u64,
        cx: &mut Context<Self>,
    ) {
        let after = editor.read(cx).version();
        for version in before + 1..=after {
            self.documents.ignored.insert((id, version));
        }
    }

    // ---- operations ------------------------------------------------------------------------

    fn document_begin(&mut self, cx: &mut Context<Self>) {
        self.documents.busy = true;
        self.documents.notice = None;
        self.document_sync_editing(cx);
        cx.notify();
    }

    fn document_end(&mut self, cx: &mut Context<Self>) {
        self.documents.busy = false;
        self.document_sync_editing(cx);
        cx.notify();
    }

    /// "Novo documento": an untitled document (at most eight documents).
    pub(crate) fn document_new(&mut self, cx: &mut Context<Self>) {
        if self.documents_disabled() {
            return;
        }
        self.documents.notice = None;
        match self.documents.registry.create() {
            Ok(id) => self.document_editor(id, "", cx),
            Err(code) => self.documents.notice = Some(code.message().to_owned()),
        }
        self.document_sync_editing(cx);
        cx.notify();
    }

    /// "Abrir arquivo" (the system picker) or, from the project popover, "Abrir arquivo
    /// avulso" (`standalone`: once the file is authorized the project closes).
    pub(crate) fn document_open(&mut self, standalone: bool, cx: &mut Context<Self>) {
        if self.documents_disabled() || (standalone && self.explorer_disabled()) {
            return;
        }
        self.document_begin(cx);
        let prompt = if standalone {
            dialogs::STANDALONE_BUTTON
        } else {
            dialogs::OPEN_BUTTON
        };
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn(async move |this, cx| {
            let path = match picked.await {
                Ok(Ok(Some(paths))) if paths.len() == 1 => paths.into_iter().next(),
                _ => None,
            };
            let Some(path) = path else {
                let _ = this.update(cx, |this, cx| this.document_end(cx));
                return;
            };
            let result = match picked_path(&path) {
                Some(path) => {
                    cx.background_executor()
                        .spawn(async move { document_fs::open(&path) })
                        .await
                }
                None => Err(DocumentError::Unsupported),
            };
            let _ = this.update(cx, |this, cx| {
                let opened = this.document_adopt(result.map(|o| (o, None)), cx);
                this.document_end(cx);
                if opened && standalone {
                    if this.explorer.session.root().is_some() {
                        this.release_project(cx);
                    }
                    if this.menu == Some(crate::panels::Menu::Workspace) {
                        this.set_menu(None, None, None, cx);
                    }
                    this.browse_project(cx);
                }
            });
        })
        .detach();
    }

    /// A file the Explorer opened through its grant (`ExplorerSession.open`).
    pub(crate) fn document_open_node(&mut self, id: NodeId, cx: &mut Context<Self>) {
        if self.documents_disabled() || self.explorer_disabled() {
            return;
        }
        self.document_begin(cx);
        self.explorer_open_file(id, cx);
    }

    /// The Explorer's open ended (on the UI thread, with its result).
    pub(crate) fn document_explorer_opened(
        &mut self,
        node: NodeId,
        result: Result<(Opened, Vec<String>), (Option<DocumentError>, String)>,
        cx: &mut Context<Self>,
    ) {
        let root = self.explorer.session.root().map(|r| r.id.0);
        // A refusal shows in the editor's feedback; the Explorer keeps no error of its own
        // (the reference passes the active tab's error, which an open refusal never sets).
        let outcome = match result {
            Ok((opened, names)) => {
                let location = root.map(|root| Location { root, names });
                if self.document_adopt(Ok((opened, location)), cx) {
                    Ok(())
                } else {
                    Err(None)
                }
            }
            Err((_, message)) => {
                self.documents.notice = Some(message);
                Err(None)
            }
        };
        self.explorer
            .session
            .open(node, geppio_core::explorer::NodeKind::File, |_, _| outcome);
        self.document_end(cx);
    }

    /// Takes an opened file into the registry (`select`): a file already open activates its
    /// tab; otherwise it must fit the limits. Returns whether a document is now active for it.
    fn document_adopt(
        &mut self,
        result: Result<(Opened, Option<Location>), DocumentError>,
        cx: &mut Context<Self>,
    ) -> bool {
        let (opened, location) = match result {
            Ok(value) => value,
            Err(code) => {
                self.documents.notice = Some(code.message().to_owned());
                return false;
            }
        };
        let path = opened.evidence.path.to_lowercase();
        let existing = self
            .documents
            .evidence
            .iter()
            .find(|(_, e)| e.path.to_lowercase() == path)
            .map(|(id, _)| *id);
        if let Some(id) = existing {
            self.documents.registry.activate(id);
            return true;
        }
        if let Err(code) = self.documents.registry.admit(opened.evidence.bytes.len()) {
            self.documents.notice = Some(code.message().to_owned());
            return false;
        }
        let Opened {
            evidence,
            decoded,
            name,
            label,
        } = opened;
        let id =
            self.documents
                .registry
                .open(name, label, location, decoded.text.clone(), decoded.bom);
        self.documents.evidence.insert(id, evidence);
        self.document_editor(id, &decoded.text, cx);
        true
    }

    fn document_save_job(&self, id: DocumentId) -> Option<SaveJob> {
        let document = self.documents.registry.get(id)?;
        let folder = self
            .explorer
            .root_folder()
            .map(PathBuf::from)
            .unwrap_or_default();
        Some(SaveJob {
            untitled: document.untitled,
            text: document.draft.clone(),
            bytes: codec::encode(&document.draft, document.bom),
            evidence: self.documents.evidence.get(&id).cloned(),
            name: document.name.clone(),
            folder,
            protected: self.documents.protected.clone(),
            reserved: self
                .documents
                .evidence
                .iter()
                .filter(|(other, _)| **other != id)
                .map(|(_, e)| e.path.to_lowercase())
                .collect(),
            owner: crate::platform::active_window(),
        })
    }

    /// A confirmed save (`renamed` for a Save As: the new name, label and location).
    fn document_saved(
        &mut self,
        id: DocumentId,
        evidence: Evidence,
        text: String,
        renamed: bool,
        cx: &mut Context<Self>,
    ) {
        let destination = renamed.then(|| {
            let (name, label) = document_fs::name_and_label(&evidence.path);
            let location = self.project_folder().and_then(|(root, folder)| {
                document_fs::names_below(&folder, &evidence.path)
                    .map(|names| Location { root, names })
            });
            (name, label, location)
        });
        self.documents.evidence.insert(id, evidence);
        self.documents.registry.saved(id, text, destination);
        cx.notify();
    }

    /// A refused or failed operation on `id`: its error, and the notice (named when it is not
    /// the active document).
    fn document_failed(&mut self, id: DocumentId, code: DocumentError, cx: &mut Context<Self>) {
        let message = code.message();
        self.documents.registry.set_error(id, code, message);
        let label = self
            .documents
            .registry
            .get(id)
            .map(|d| d.label.clone())
            .unwrap_or_default();
        self.documents.notice = Some(if self.documents.registry.active_id() == Some(id) {
            message.to_owned()
        } else {
            format!("{label} — {message}")
        });
        cx.notify();
    }

    /// "Salvar arquivo" and Ctrl+S: the active document (an untitled one asks for a
    /// destination).
    pub(crate) fn document_save(&mut self, choose: bool, cx: &mut Context<Self>) {
        let Some(id) = self.documents.registry.active_id() else {
            return;
        };
        if self.documents_disabled() {
            return;
        }
        self.document_begin(cx);
        cx.spawn(async move |this, cx| {
            let _ = save_document(this.clone(), id, choose, cx).await;
            let _ = this.update(cx, |this, cx| this.document_end(cx));
        })
        .detach();
    }

    /// "Salvar todos": every document in opening order; a clean file is skipped, an untitled
    /// document asks for its destination; the first cancel or failure stops. The feedback
    /// lists every document's outcome.
    pub(crate) fn document_save_all(&mut self, cx: &mut Context<Self>) {
        if self.documents_disabled() || self.documents.registry.is_empty() {
            return;
        }
        self.document_begin(cx);
        let ids: Vec<DocumentId> = self
            .documents
            .registry
            .documents()
            .iter()
            .map(|d| d.id)
            .collect();
        cx.spawn(async move |this, cx| {
            let mut statuses: Vec<(DocumentId, SaveStatus)> =
                ids.iter().map(|id| (*id, SaveStatus::Pending)).collect();
            for (id, status) in statuses.iter_mut() {
                let clean = this
                    .update(cx, |this, _| {
                        this.documents
                            .registry
                            .get(*id)
                            .is_some_and(|d| !d.untitled && !d.dirty())
                    })
                    .unwrap_or(false);
                if clean {
                    *status = SaveStatus::Clean;
                    continue;
                }
                *status = match save_document(this.clone(), *id, false, cx).await {
                    SaveEnd::Done => SaveStatus::Saved,
                    SaveEnd::Canceled => SaveStatus::Canceled,
                    SaveEnd::Failed => SaveStatus::Failed,
                };
                if *status != SaveStatus::Saved {
                    break;
                }
            }
            let _ = this.update(cx, |this, cx| {
                let entries: Vec<(String, SaveStatus)> = statuses
                    .iter()
                    .map(|(id, status)| {
                        let name = this
                            .documents
                            .registry
                            .get(*id)
                            .map_or_else(|| "Documento".to_owned(), |d| d.name.clone());
                        (name, *status)
                    })
                    .collect();
                let failure = this
                    .documents
                    .notice
                    .clone()
                    .filter(|_| statuses.iter().any(|(_, s)| *s == SaveStatus::Failed));
                let mut summary = save_summary(&entries);
                if let Some(failure) = failure {
                    summary = format!("{summary}. {failure}");
                }
                this.documents.notice = Some(summary);
                this.document_end(cx);
            });
        })
        .detach();
    }

    /// "Recarregar do disco": rereads the active file; a dirty draft is discarded only after
    /// the native confirmation (Cancel by default). The editor's history restarts when the
    /// text changes; its selection and scroll are kept where they still fit.
    pub(crate) fn document_reload(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.documents.registry.active_id() else {
            return;
        };
        let Some(evidence) = self.documents.evidence.get(&id).cloned() else {
            return;
        };
        if self.documents_disabled() {
            return;
        }
        let dirty = self.documents.registry.get(id).is_some_and(|d| d.dirty());
        let owner = crate::platform::active_window();
        self.document_begin(cx);
        cx.spawn(async move |this, cx| {
            if dirty && ask(cx, owner, dialogs::reload()).await != 1 {
                let _ = this.update(cx, |this, cx| this.document_end(cx));
                return;
            }
            let result = cx
                .background_executor()
                .spawn(async move { document_fs::reload(&evidence) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok((evidence, decoded)) => this.document_reloaded(id, evidence, decoded, cx),
                    Err(code) => this.document_failed(id, code, cx),
                }
                this.document_end(cx);
            });
        })
        .detach();
    }

    fn document_reloaded(
        &mut self,
        id: DocumentId,
        evidence: Evidence,
        decoded: codec::Decoded,
        cx: &mut Context<Self>,
    ) {
        let changed = self
            .documents
            .registry
            .get(id)
            .is_some_and(|d| editor_text(&d.draft) != editor_text(&decoded.text));
        self.documents.evidence.insert(id, evidence);
        self.documents
            .registry
            .reloaded(id, decoded.text.clone(), decoded.bom);
        if let Some(editor) = self.documents.editors.get(&id).cloned() {
            if changed {
                let view = editor.read(cx);
                let (selection, scroll) = (view.selection_utf16(), view.scroll_offset());
                editor.update(cx, |e, cx| {
                    e.set_text(&decoded.text, cx);
                    e.set_selection_utf16(selection.0, selection.1, cx);
                    e.set_scroll_offset(scroll, cx);
                });
                self.documents.budget.release(&id.0.to_string());
                self.documents.limited.remove(&id);
            }
            let version = editor.read(cx).alternative_version();
            let ledger = self.documents.ledgers.entry(id).or_default();
            if changed {
                ledger.clear();
            }
            ledger.record(version, &decoded.text);
        }
        self.documents.notice = Some(registry::RELOADED.to_owned());
    }

    /// Removes a document without asking (it is clean or its draft was resolved).
    fn document_remove(&mut self, id: DocumentId, cx: &mut Context<Self>) {
        self.documents.registry.close(id);
        self.documents.evidence.remove(&id);
        self.documents.editors.remove(&id);
        self.documents.ledgers.remove(&id);
        self.documents.tab_focus.remove(&id);
        self.documents.limited.remove(&id);
        self.documents
            .ignored
            .retain(|(document, _)| *document != id);
        self.documents.budget.release(&id.0.to_string());
        cx.notify();
    }

    /// "Fechar arquivo", a tab's close button, Delete on a tab: a dirty draft asks Salvar,
    /// Descartar or Cancelar (Cancel by default); saving an untitled document asks for a
    /// destination; a failed or canceled save keeps the tab.
    pub(crate) fn document_close(&mut self, id: DocumentId, cx: &mut Context<Self>) {
        if self.documents_disabled() {
            return;
        }
        let Some(document) = self.documents.registry.get(id) else {
            return;
        };
        if !document.dirty() {
            self.documents.notice = None;
            self.document_remove(id, cx);
            return;
        }
        let name = document.label.clone();
        let path = self.documents.evidence.get(&id).map(|e| e.path.clone());
        let owner = crate::platform::active_window();
        self.document_begin(cx);
        cx.spawn(async move |this, cx| {
            let answer = ask(cx, owner, dialogs::unsaved(&name, path.as_deref())).await;
            let close = match answer {
                dialogs::SAVE => save_document(this.clone(), id, false, cx).await == SaveEnd::Done,
                dialogs::DISCARD => true,
                _ => false,
            };
            let _ = this.update(cx, |this, cx| {
                if close {
                    this.document_remove(id, cx);
                }
                this.document_end(cx);
            });
        })
        .detach();
    }

    /// A tab click or keyboard selection.
    pub(crate) fn document_activate(&mut self, id: DocumentId, cx: &mut Context<Self>) {
        if self.documents_disabled() {
            return;
        }
        self.documents.registry.activate(id);
        cx.notify();
    }

    /// The status bar's language (`setLanguage`): the session-only label, never the bytes.
    pub(crate) fn document_set_language(&mut self, label: &str, cx: &mut Context<Self>) {
        let (Some(id), Some(language)) = (
            self.documents.registry.active_id(),
            DocumentLanguage::parse(label),
        ) else {
            return;
        };
        if self.documents_disabled() {
            return;
        }
        self.documents.registry.set_language(id, language);
        cx.notify();
    }

    /// Ctrl+S anywhere in the window while a document is active (`useCoreSessions` `save`).
    pub(crate) fn document_shortcut(
        &mut self,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &event.keystroke;
        let ctrl = (k.modifiers.control || k.modifiers.platform) && !k.modifiers.alt;
        if !(ctrl && !k.modifiers.shift && k.key == "s")
            || self.documents.registry.active_id().is_none()
        {
            return false;
        }
        self.document_save(false, cx);
        true
    }

    /// The window is closing (caption, Alt+F4, Ctrl+W): every dirty draft asks Salvar,
    /// Descartar or Cancelar in opening order; a cancel or a failed save keeps the window
    /// and every draft. Then the project is remembered and the window closes. Returns
    /// whether it may close now.
    pub(crate) fn close_requested(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // A running document operation or the drafts' decisions block the close
        // (`document-bridge.ts`: busy refuses it).
        if self.documents.busy || self.documents.closing {
            return false;
        }
        if self.documents.close_resolved || !self.documents.registry.any_dirty() {
            let may_close = self.explorer_close_requested(window, cx);
            // Waiting or remembering: the drafts stay locked until the window goes.
            self.document_sync_editing(cx);
            return may_close;
        }
        self.explorer_remember_window(window);
        self.documents.closing = true;
        self.document_begin(cx);
        let owner = crate::platform::active_window();
        let ids: Vec<DocumentId> = self
            .documents
            .registry
            .documents()
            .iter()
            .map(|d| d.id)
            .collect();
        cx.spawn(async move |this, cx| {
            let mut resolved = true;
            for id in ids {
                let Ok(Some((name, path))) = this.update(cx, |this, _| {
                    let document = this.documents.registry.get(id).filter(|d| d.dirty())?;
                    let path = this.documents.evidence.get(&id).map(|e| e.path.clone());
                    Some((document.label.clone(), path))
                }) else {
                    continue;
                };
                match ask(cx, owner, dialogs::unsaved(&name, path.as_deref())).await {
                    dialogs::SAVE => {
                        if save_document(this.clone(), id, false, cx).await != SaveEnd::Done {
                            resolved = false;
                            break;
                        }
                    }
                    dialogs::DISCARD => {}
                    _ => {
                        resolved = false;
                        break;
                    }
                }
            }
            let _ = this.update(cx, |this, cx| {
                if resolved {
                    this.documents.close_resolved = true;
                    // The project's memory goes on; `explorer.closing` keeps every draft
                    // locked until the window goes.
                    let may_close = this.explorer_close_resume(cx);
                    this.documents.closing = false;
                    this.document_end(cx);
                    if may_close {
                        this.explorer_close_now(cx);
                    }
                } else {
                    this.documents.closing = false;
                    this.document_end(cx);
                }
            });
        })
        .detach();
        false
    }

    // ---- rendering -------------------------------------------------------------------------

    /// `FileEditor`'s content (toolbar, group tools, tabs, editor or empty state, feedback and
    /// the pilot note) for a container `width` CSS px wide; `locked` is Edit, where the widget
    /// is inert. The caller draws the card or the widget frame around it.
    pub(crate) fn document_card(
        &mut self,
        width: f32,
        locked: bool,
        m: Metrics,
        t: Theme,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        self.document_sync_editing(cx);
        let compact = width <= 700.0;
        let disabled = self.documents_disabled() || locked;
        let registry = &self.documents.registry;
        let count = registry.len();
        let active = registry.active().cloned();
        let root = self.explorer.session.root().map(|r| r.id.0);
        let scope = active
            .as_ref()
            .and_then(|d| registry.scope(d.id, root))
            .map(|s| s.label());
        let dirty = active.as_ref().is_some_and(|d| d.dirty());
        let can_reload = active.as_ref().is_some_and(|d| !d.untitled);
        let tool = |id: &'static str,
                    label: &'static str,
                    icon_name: &'static str,
                    title: &'static str,
                    off: bool| {
            let b = button(id).disabled(off);
            let b = if compact {
                b.icon(icon_name, 18.0)
                    .padding_x(4.0)
                    .accessible_name(label)
            } else {
                b.label(label)
            };
            b.tooltip(title)
        };
        let view = cx.entity().downgrade();
        let act = move |f: fn(&mut Workbench, &mut Context<Workbench>)| {
            let view = view.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut gpui::App| {
                let _ = view.update(cx, f);
            }
        };
        let title_text = active.as_ref().map_or(
            SharedString::from(geppio_core::apps::code::NO_OPEN_FILE),
            |d| SharedString::from(format!("{}{}", d.name, if dirty { " •" } else { "" })),
        );
        // `<strong>` name (and " •" while dirty) with `<small> · scope</small>`.
        let title = div()
            .flex()
            .items_baseline()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .font_weight(css_weight(700.0))
            .child(
                div()
                    .flex_none()
                    .max_w_full()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(title_text),
            )
            .when_some(scope, |el, scope| {
                el.child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_size(m.px(13.0 * 0.83))
                        .child(format!(" · {scope}")),
                )
            });
        let title = titled(
            div()
                .id("code-editor-title")
                .flex_grow(1.0)
                .flex_shrink(1.0)
                // The reference's `flex: 1 1 100px`, less ~12px: GPUI measures the button labels
                // slightly wider than Chromium, which would wrap the full toolbar at 1280px.
                .when(!compact, |el| el.flex_basis(m.px(88.0)))
                .when(compact, |el| el.flex_basis(m.px(0.0)))
                .min_w_0()
                .child(title),
            "code-editor-title",
            active
                .as_ref()
                .zip(scope)
                .map(|(d, scope)| SharedString::from(format!("{} · {scope}", d.name))),
        );
        let has_document = active.is_some();
        let toolbar = div()
            .flex()
            .flex_none()
            .items_center()
            .border_b(m.border(1.0))
            .border_color(t.border)
            .map(|el| {
                if compact {
                    el.gap(m.px(4.0)).px(m.px(6.0)).py(m.px(4.0))
                } else {
                    el.flex_wrap().gap(m.px(6.0)).p(m.px(10.0))
                }
            })
            .child(title)
            .child(
                tool(
                    "code-editor-new",
                    "Novo documento",
                    "document-plus",
                    if count >= 8 {
                        "Feche uma aba para criar outro documento."
                    } else {
                        "Novo documento"
                    },
                    disabled || count >= 8,
                )
                .on_click(act(|this, cx| this.document_new(cx))),
            )
            .child(
                tool(
                    "code-editor-open",
                    "Abrir arquivo",
                    "folder-open",
                    "Abrir arquivo",
                    disabled,
                )
                .on_click(act(|this, cx| this.document_open(false, cx))),
            )
            .child(
                tool(
                    "code-editor-save",
                    "Salvar arquivo",
                    "document-arrow-down",
                    "Salvar arquivo",
                    disabled || !has_document,
                )
                .on_click(act(|this, cx| this.document_save(false, cx))),
            )
            .child(
                tool(
                    "code-editor-save-as",
                    "Salvar como",
                    "pencil-square",
                    if has_document {
                        "Salvar como"
                    } else {
                        "Abra ou crie um documento."
                    },
                    disabled || !has_document,
                )
                .on_click(act(|this, cx| this.document_save(true, cx))),
            )
            .child(
                tool(
                    "code-editor-save-all",
                    "Salvar todos",
                    "document-duplicate",
                    if count > 0 {
                        "Salvar documentos em ordem de abertura"
                    } else {
                        "Abra ou crie um documento."
                    },
                    disabled || count == 0,
                )
                .on_click(act(|this, cx| this.document_save_all(cx))),
            )
            .when(has_document, |el| {
                el.child(
                    tool(
                        "code-editor-reload",
                        "Recarregar do disco",
                        "arrow-path",
                        if can_reload {
                            "Recarregar do disco"
                        } else {
                            "O documento ainda não tem destino."
                        },
                        disabled || !can_reload,
                    )
                    .on_click(act(|this, cx| this.document_reload(cx))),
                )
                .child(
                    tool(
                        "code-editor-close",
                        "Fechar arquivo",
                        "x-mark",
                        "Fechar arquivo",
                        disabled,
                    )
                    .on_click(act(|this, cx| {
                        if let Some(id) = this.documents.registry.active_id() {
                            this.document_close(id, cx);
                        }
                    })),
                )
            });
        let group_tool = |id: &'static str, label: &'static str| {
            button(id)
                .plain()
                .label(label)
                .text(12.0, 400.0)
                .disabled(true)
        };
        // Tab organization, draft recovery and the split arrive with D1b-2.
        let group_tools = div()
            .id("code-editor-groups")
            .role(gpui::Role::Group)
            .aria_label("Grupos do editor")
            .flex()
            .flex_none()
            .items_center()
            .gap(m.px(6.0))
            .px(m.px(6.0))
            .py(m.px(2.0))
            .overflow_hidden()
            .child(group_tool("code-editor-tabs", "Organizar abas").expanded(false))
            .child(
                group_tool("code-editor-recovery", "Recuperação ativa · texto simples")
                    .expanded(false),
            )
            .child(group_tool("code-editor-split", "Dividir editor"));
        let tabs = (count > 0).then(|| self.document_tabs(disabled, m, t, cx));
        let body = match self.documents.active_editor().cloned() {
            Some(editor) => {
                // The reference declares `.monaco-host:focus-within { outline: 2px accent;
                // outline-offset: -2px }`, but Monaco's own layers paint over that inset
                // outline, so Electron never shows it (captures S65–S69); none is drawn here.
                div()
                    .id("code-editor-document")
                    .role(gpui::Role::TabPanel)
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(editor)
                    .into_any_element()
            }
            None => empty_state(m).into_any_element(),
        };
        let feedback = self.document_feedback();
        let show_copy = active.as_ref().is_some_and(|d| d.error.is_some());
        let feedback_row = div()
            .id("code-editor-feedback")
            .role(gpui::Role::Status)
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(m.px(8.0))
            .py(m.px(8.0))
            .px(m.px(10.0))
            .border_t(m.border(1.0))
            .border_color(t.border)
            .text_size(m.px(12.0))
            .line_height(m.px(16.0))
            .child(div().min_w_0().child(feedback))
            .when(show_copy, |el| {
                el.child(
                    button("code-editor-copy-draft")
                        .label("Copiar rascunho")
                        .text(12.0, 400.0)
                        .disabled(locked)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(d) = this.documents.registry.active() {
                                cx.write_to_clipboard(ClipboardItem::new_string(d.draft.clone()));
                                this.documents.notice = Some(COPIED.to_owned());
                                cx.notify();
                            }
                        })),
                )
            });
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .text_size(m.px(13.0))
            .line_height(m.px((13.0f32 * 1.33).round()))
            .text_color(t.text)
            .child(toolbar)
            .child(group_tools)
            .children(tabs)
            .child(body)
            .child(feedback_row)
            .child(
                div()
                    .flex_none()
                    .pt(m.px(4.0))
                    .px(m.px(10.0))
                    .pb(m.px(8.0))
                    .text_size(m.px(11.0))
                    .line_height(m.px(11.0 * 1.4))
                    .text_color(t.text_muted)
                    .child(LIMIT_NOTE),
            )
            // Edit: the widget's content is inert.
            .when(locked, |el| {
                el.child(
                    div()
                        .id("code-editor-inert")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .occlude(),
                )
            })
    }

    /// The feedback line: an operation, a notice, the error, else the document's state.
    fn document_feedback(&self) -> String {
        let registry = &self.documents.registry;
        let active = registry.active();
        status::feedback_label(
            self.documents.busy,
            self.documents.notice.as_deref(),
            active.and_then(|d| d.error.as_deref()),
            false,
            active.map(|d| FeedbackDocument {
                untitled: d.untitled,
                bom: d.bom,
                dirty: d.dirty(),
            }),
        )
    }

    /// The tab strip (`role="tablist"` "Arquivos abertos"): name, dirty mark, close button;
    /// the active tab is underlined with the accent. Arrow keys, Home and End select; Delete
    /// closes; a middle click closes.
    fn document_tabs(
        &self,
        disabled: bool,
        m: Metrics,
        t: Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let registry = &self.documents.registry;
        let active = registry.active_id();
        let ids: Vec<DocumentId> = registry.documents().iter().map(|d| d.id).collect();
        let tabs = registry.documents().iter().enumerate().map(|(index, d)| {
            let id = d.id;
            let selected = active == Some(id);
            let focus = self.documents.tab_focus.get(&id).cloned();
            let ids = ids.clone();
            let name = SharedString::from(d.name.clone());
            let tab = div()
                .id(SharedString::from(format!("document-tab-{}", id.0)))
                .role(gpui::Role::Tab)
                .aria_label(name.clone())
                .aria_selected(selected)
                .when_some(focus.filter(|_| !disabled), |el, focus| {
                    el.track_focus(&focus.tab_stop(selected))
                })
                .flex()
                .items_center()
                .gap(m.px(6.0))
                .min_w_0()
                .max_w(m.px(190.0))
                .py(m.px(5.0))
                .px(m.px(8.0))
                .text_size(m.px(12.0))
                .line_height(m.px(16.0))
                .when(disabled, |el| el.text_color(t.text_muted))
                .when(!disabled, |el| {
                    el.cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| this.document_activate(id, cx)))
                        .on_key_down(cx.listener(move |this, e: &KeyDownEvent, window, cx| {
                            let len = ids.len();
                            let next = match e.keystroke.key.as_str() {
                                "left" => Some((index + len - 1) % len),
                                "right" => Some((index + 1) % len),
                                "home" => Some(0),
                                "end" => Some(len - 1),
                                "delete" => {
                                    cx.stop_propagation();
                                    this.document_close(id, cx);
                                    return;
                                }
                                _ => None,
                            };
                            if let Some(next) = next {
                                cx.stop_propagation();
                                let target = ids[next];
                                this.document_activate(target, cx);
                                if let Some(handle) = this.documents.tab_focus.get(&target) {
                                    window.focus(handle, cx);
                                }
                            }
                        }))
                        .on_mouse_down(
                            MouseButton::Middle,
                            cx.listener(move |this, _, _, cx| this.document_close(id, cx)),
                        )
                })
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(name.clone()),
                )
                .when(d.dirty(), |el| {
                    el.child(div().flex_none().text_size(m.px(9.0)).child("●"))
                });
            let tab = titled(
                tab,
                format!("document-tab-{}", id.0),
                Some(d.title().into()),
            );
            let close = geppui::icon_button(
                SharedString::from(format!("document-tab-close-{}", id.0)),
                "x-mark",
            )
            .label(format!("Fechar aba {}", d.name))
            .size(22.0, 14.0)
            .color(t.text)
            .disabled(disabled)
            .on_click(cx.listener(move |this, _, _, cx| this.document_close(id, cx)));
            div()
                .flex()
                .flex_none()
                .items_center()
                .max_w(m.px(220.0))
                .border_r(m.border(1.0))
                .border_b(m.px(2.0))
                .border_color(t.border)
                .when(selected, |el| el.bg(t.border))
                .child(tab)
                .child(close)
                // The underline (`border-bottom-color: accent`) over the right border's corner.
                .when(selected, |el| {
                    el.relative().child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom(m.px(-2.0))
                            .h(m.px(2.0))
                            .bg(t.accent),
                    )
                })
                .when(!selected, |el| {
                    el.relative().child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom(m.px(-2.0))
                            .h(m.px(2.0))
                            .bg(t.surface),
                    )
                })
        });
        div()
            .id("code-editor-tabs-strip")
            .role(gpui::Role::TabList)
            .aria_label("Arquivos abertos")
            .flex()
            .flex_none()
            .min_h(m.px(30.0))
            .max_w_full()
            .overflow_x_scroll()
            .border_b(m.border(1.0))
            .border_color(t.border)
            .children(tabs)
            .into_any_element()
    }

    /// The status bar's document items when one is active (`StatusBar.tsx` `status-right`):
    /// "Ln, Col", the encoding, the actual line endings and the language select.
    pub(crate) fn document_status_items(
        &self,
        m: Metrics,
        t: Theme,
        locked: bool,
        cx: &mut Context<Self>,
    ) -> Option<Vec<AnyElement>> {
        let document = self.documents.registry.active()?;
        let position = self
            .documents
            .active_editor()
            .map(|e| e.read(cx).cursor_position())
            .map_or((1, 1), |p| (p.line, p.column));
        let cursor = status::cursor_label(status::CursorPosition {
            line: position.0,
            column: position.1,
        });
        let options: Vec<(SharedString, SharedString)> = DOCUMENT_LANGUAGES
            .iter()
            .map(|l| (l.label().into(), l.label().into()))
            .collect();
        let language: SharedString = document.language().label().into();
        let view = cx.entity().downgrade();
        let item = |id: &'static str, text: String, title: &'static str| {
            titled(
                div().id(id).child(text),
                id,
                Some(SharedString::from(title)),
            )
            .into_any_element()
        };
        Some(vec![
            item("status-cursor", cursor, status::CURSOR_TITLE),
            item(
                "status-encoding",
                status::encoding_label(document.bom).to_owned(),
                status::ENCODING_TITLE,
            ),
            item(
                "status-eol",
                document_eol(&document.draft).label().to_owned(),
                status::EOL_TITLE,
            ),
            titled(
                div().id("status-language-box").mt(m.px(-4.0)).child(
                    geppui::select("status-language", options, language)
                        .label(status::LANGUAGE_LABEL)
                        .metrics(23.0, 11.0, 15.0)
                        .boxed(0.0, t.region, t.region, 3.0)
                        .on_change(move |value, _, cx| {
                            let value = value.to_string();
                            let _ = view.update(cx, |this, cx| {
                                if !locked {
                                    this.document_set_language(&value, cx)
                                }
                            });
                        }),
                ),
                "status-language-box",
                Some(status::LANGUAGE_TITLE.into()),
            )
            .into_any_element(),
        ])
    }

    /// The status bar's document state (`status-document`): its label, its key and its
    /// tooltip (the error, else `nome · estado`).
    pub(crate) fn document_status(&self) -> (DocumentState, String) {
        let active = self.documents.registry.active();
        let state = DocumentState::of(
            self.documents.busy,
            active.and_then(|d| d.code.filter(|_| d.error.is_some())),
            active.is_some(),
            active.is_some_and(|d| d.dirty()),
        );
        let title = active.and_then(|d| d.error.clone()).unwrap_or_else(|| {
            format!(
                "{} · {}",
                active.map_or(status::NO_FILE, |d| d.name.as_str()),
                state.label()
            )
        });
        (state, title)
    }

    /// The trace's view of the documents (names only, never paths).
    pub(crate) fn trace_documents(&self, cx: &gpui::App) -> serde_json::Value {
        let registry = &self.documents.registry;
        let root = self.explorer.session.root().map(|r| r.id.0);
        let active = registry.active();
        let (state, _) = self.document_status();
        let cursor = self
            .documents
            .active_editor()
            .map(|e| e.read(cx).cursor_position());
        serde_json::json!({
            "tabs": registry.documents().iter().map(|d| serde_json::json!([
                d.name,
                d.dirty(),
                registry.scope(d.id, root).map(|s| s.key()),
            ])).collect::<Vec<_>>(),
            "active": active.map(|d| d.name.as_str()),
            "busy": self.documents.busy,
            "feedback": self.document_feedback(),
            "status": {
                "state": state.label(),
                "cursor": cursor.map(|p| status::cursor_label(status::CursorPosition { line: p.line, column: p.column })),
                "encoding": active.map(|d| status::encoding_label(d.bom)),
                "eol": active.map(|d| document_eol(&d.draft).label()),
                "language": active.map(|d| d.language().label()),
            },
        })
    }
}

/// `.file-editor-empty` without a document.
fn empty_state(m: Metrics) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .child(
            div()
                .max_w(m.px(520.0))
                .p(m.px(24.0))
                .child(
                    div()
                        .id("code-editor-heading")
                        .role(gpui::Role::Heading)
                        .aria_level(2)
                        .text_size(m.px(20.0))
                        .line_height(m.px((20.0f32 * 1.33).round()))
                        .mb(m.px(12.0))
                        .child("Seu primeiro documento"),
                )
                .child(div().mb(m.px(10.0)).child(
                    "Abra um arquivo de texto ou código UTF-8 de até 1 MiB. O mesmo documento fica disponível no widget Editor de arquivo.",
                )),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picked_paths_are_plain_drive_paths() {
        assert_eq!(
            picked_path(std::path::Path::new(r"\\?\C:\a\b.txt")),
            Some(r"C:\a\b.txt".to_owned())
        );
        assert_eq!(picked_path(std::path::Path::new(r"\\server\share\a")), None);
    }
}
