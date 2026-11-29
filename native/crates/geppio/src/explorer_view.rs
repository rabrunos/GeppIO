//! The read-only Explorer (`files-editor/Explorer.tsx`) and its folder flows
//! (`explorer-session.ts`, `WorkspaceControls.tsx`): one navigation session shared by
//! GeppIO Code's Explorer activity and the `host:file-explorer` widget.
//!
//! - Every operation that may read the disk (opening a folder, expanding a folder that has
//!   no listing yet, refreshing) runs off the UI thread through [`explorer_fs::run`]. The
//!   grant travels with the operation, so exactly one is in flight; while it runs the
//!   Explorer is busy and ignores other requests, as the reference session does. A finished
//!   operation is applied only when its ticket is still current.
//! - Collapsing, expanding an already listed folder and closing the folder touch memory only
//!   and apply at once.
//! - Files cannot open yet (no editor), and every write (new file, new folder, rename) is
//!   shown disabled.
use std::path::PathBuf;

use geppio_core::explorer::tree::{self, Key, KeyEffect, Row};
use geppio_core::explorer::{DirectoryStore, ExplorerError, ExplorerSession, NodeId, NodeKind};
use geppui::{Metrics, Theme, button, css_weight, icon, icon_button, titled};
use gpui::{
    AnyElement, ClickEvent, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, PathPromptOptions, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, Window, div, point, prelude::FluentBuilder, px,
};

use crate::explorer_fs::{self, MemoryBridge, Op, Outcome};
use crate::panels::Menu;
use crate::workbench::Workbench;

/// The toast after "Fechar projeto" or "Fechar pasta" (`WorkspaceOwner.close`).
const PROJECT_CLOSED: &str =
    "Projeto fechado. As abas abertas e o Terminal continuam nesta sessão.";
/// The Explorer's Git line when the root is not a repository (`git-failure.ts`).
const NOT_REPOSITORY: &str = "A pasta selecionada não contém .git. Selecione a raiz exata do repositório; pastas internas não são descobertas automaticamente.";
/// `.explorer-row` height.
const ROW: f32 = 24.0;

/// The Explorer's session state for this window.
pub struct ExplorerUi {
    /// The shared navigation state (root, listings, expansion, errors, focus, scroll).
    pub session: ExplorerSession,
    /// The navigation grant; away while an operation holds it.
    store: Option<DirectoryStore>,
    /// An operation (or the folder picker) is running.
    pub busy: bool,
    /// The current operation's ticket: a result with another ticket is dropped.
    ticket: u64,
    /// Whether the open root holds a `.git` entry (`None` without a root or before a look).
    pub has_git: Option<bool>,
    /// The roving tab stop of the tree: it sits on the focused row.
    pub tree_focus: FocusHandle,
    /// The tree viewport, shared by the activity and the widget (one shows at a time).
    pub scroll: ScrollHandle,
    pub git_scroll: ScrollHandle,
    /// Folders a project may not contain (the app profile).
    protected: Vec<PathBuf>,
}

impl ExplorerUi {
    pub fn new(protected: Vec<PathBuf>, cx: &mut Context<Workbench>) -> Self {
        Self {
            session: ExplorerSession::new(),
            store: Some(DirectoryStore::new()),
            busy: false,
            ticket: 0,
            has_git: None,
            tree_focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            git_scroll: ScrollHandle::new(),
            protected,
        }
    }

    /// The open folder's name (never a path).
    pub fn root_name(&self) -> Option<&str> {
        self.session.root().map(|root| root.name.as_str())
    }
}

/// The folders a chosen project must not contain: the profile in use, the owner's default
/// native profile (`%APPDATA%\geppio-native`) and the Electron profile
/// (`%APPDATA%\geppio`), which the native host must never write. An empty list (no profile
/// and no `APPDATA`) makes the Explorer refuse every project.
pub fn protected_folders(profile: Option<&PathBuf>) -> Vec<PathBuf> {
    let app_data = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|base| base.is_absolute());
    let mut out: Vec<PathBuf> = profile.cloned().into_iter().collect();
    let owner = crate::options::default_profile(app_data.as_deref());
    let electron = app_data.map(|base| base.join("geppio"));
    for dir in owner.into_iter().chain(electron) {
        if !out.contains(&dir) {
            out.push(dir);
        }
    }
    out
}

impl Workbench {
    /// `disabled` of the reference: busy, or Edit (`session.locked`).
    pub(crate) fn explorer_disabled(&self) -> bool {
        self.explorer.busy || self.editing()
    }

    /// The name the header and the context bar show: the open folder, else the layout name.
    pub(crate) fn shown_project_name(&self) -> SharedString {
        self.explorer
            .root_name()
            .map_or_else(|| self.project_name(), |name| name.to_owned().into())
    }

    /// "Abrir pasta" in the Explorer (`session.select`).
    pub(crate) fn open_project_folder(&mut self, cx: &mut Context<Self>) {
        self.select_project_folder(false, cx);
    }

    /// The folder picker, then the inspection off the UI thread. From the project popover
    /// ("Abrir projeto", "Trocar projeto"), a new root closes the popover and shows the
    /// Explorer in GeppIO Code (`WorkspaceControls.open` → `done`). Cancel keeps the folder.
    pub(crate) fn select_project_folder(&mut self, from_popover: bool, cx: &mut Context<Self>) {
        if self.explorer_disabled() {
            return;
        }
        self.explorer.busy = true;
        // The OS dialog keeps its own title; the reference titles it "Abrir pasta".
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Abrir pasta".into()),
        });
        cx.spawn(async move |this, cx| {
            let pick = match picked.await {
                Ok(Ok(Some(paths))) if paths.len() == 1 => paths.into_iter().next(),
                _ => None,
            };
            let _ = this.update(cx, |this, cx| match pick {
                // The picker is modal for the window only: Edit may have started meanwhile.
                Some(_) if this.editing() => {
                    this.explorer.busy = false;
                    cx.notify();
                }
                Some(path) => {
                    // A path the Explorer cannot express as text is refused like its names.
                    let path = path
                        .to_str()
                        .map(str::to_owned)
                        .ok_or(ExplorerError::Unsupported);
                    this.explorer_start(Op::Select(path), from_popover, cx);
                }
                None => {
                    this.explorer.busy = false;
                    if let Some(store) = this.explorer.store.as_mut() {
                        // A canceled picker only clears the message.
                        this.explorer.session.select(&mut MemoryBridge(store));
                    }
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Hands the grant and a copy of the session to a background operation.
    fn explorer_start(&mut self, op: Op, done: bool, cx: &mut Context<Self>) {
        let Some(store) = self.explorer.store.take() else {
            // Only a running operation holds the grant; never stay busy without one.
            self.explorer.busy = false;
            cx.notify();
            return;
        };
        self.explorer.busy = true;
        self.explorer.ticket += 1;
        let ticket = self.explorer.ticket;
        let keep_view = !matches!(op, Op::Select(_));
        let before = self.explorer.session.root().map(|root| root.id);
        let session = self.explorer.session.clone();
        let protected = self.explorer.protected.clone();
        let task = cx
            .background_executor()
            .spawn(async move { explorer_fs::run(op, session, store, &protected) });
        cx.spawn(async move |this, cx| {
            let outcome = task.await;
            let _ = this.update(cx, |this, cx| {
                this.explorer_finish(ticket, outcome, keep_view, done, before, cx)
            });
        })
        .detach();
        cx.notify();
    }

    /// Applies a finished operation if it is still current. Expanding and refreshing keep
    /// the focus and scroll the user moved meanwhile.
    fn explorer_finish(
        &mut self,
        ticket: u64,
        outcome: Outcome,
        keep_view: bool,
        done: bool,
        before: Option<NodeId>,
        cx: &mut Context<Self>,
    ) {
        if ticket != self.explorer.ticket {
            // A superseded operation: its grant comes back revoked with an empty session, so
            // the Explorer is never left busy without a grant nor shows a root it lost.
            if self.explorer.store.is_none() {
                let mut store = outcome.store;
                store.revoke();
                self.explorer.store = Some(store);
                self.explorer.session = ExplorerSession::new();
                self.explorer.has_git = None;
                self.explorer.busy = false;
            }
            cx.notify();
            return;
        }
        let mut session = outcome.session;
        if keep_view {
            session.set_focus(self.explorer.session.focus());
            session.set_scroll(self.explorer.session.scroll());
        }
        let root = session.root().map(|root| root.id);
        let changed = root.is_some() && root != before;
        self.explorer.session = session;
        self.explorer.store = Some(outcome.store);
        self.explorer.busy = false;
        if root.is_none() {
            self.explorer.has_git = None;
        } else if let Some(git) = outcome.git {
            self.explorer.has_git = Some(git);
        }
        if changed {
            self.explorer.scroll.set_offset(point(px(0.0), px(0.0)));
            if done {
                if self.menu == Some(Menu::Workspace) {
                    self.set_menu(None, None, None, cx);
                }
                self.browse_project(cx);
            }
        }
        cx.notify();
    }

    /// A folder row's toggle (`session.toggle`): collapsing and expanding a listed folder
    /// apply at once; a folder without a listing is listed in the background.
    pub(crate) fn explorer_toggle(&mut self, id: NodeId, kind: NodeKind, cx: &mut Context<Self>) {
        if self.explorer_disabled() || kind != NodeKind::Directory {
            return;
        }
        let session = &mut self.explorer.session;
        if session.is_expanded(id) || !session.needs_listing(id) {
            if let Some(store) = self.explorer.store.as_mut() {
                session.toggle(id, kind, &mut MemoryBridge(store));
            }
            cx.notify();
            return;
        }
        self.explorer_start(Op::Toggle(id, kind), false, cx);
    }

    /// "Atualizar árvore" and "Tentar novamente" (`session.refresh`).
    pub(crate) fn explorer_refresh(&mut self, cx: &mut Context<Self>) {
        if self.explorer_disabled() || self.explorer.session.root().is_none() {
            return;
        }
        self.explorer_start(Op::Refresh, false, cx);
    }

    /// "Fechar pasta" and "Fechar projeto" (`session.release`): the grant drops at once.
    pub(crate) fn release_project(&mut self, cx: &mut Context<Self>) {
        if self.explorer_disabled() || self.explorer.session.root().is_none() {
            return;
        }
        let Some(store) = self.explorer.store.as_mut() else {
            return;
        };
        self.explorer.session.release(&mut MemoryBridge(store));
        if self.explorer.session.root().is_none() {
            self.explorer.has_git = None;
            self.explorer.scroll.set_offset(point(px(0.0), px(0.0)));
            self.edit.toast(PROJECT_CLOSED, geppui::now(cx));
        }
        cx.notify();
    }

    /// A click on a row: focus it, then toggle a folder (a file has no editor to open yet).
    fn explorer_click(
        &mut self,
        id: NodeId,
        kind: NodeKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.explorer.session.set_focus(Some(id));
        window.focus(&self.explorer.tree_focus, cx);
        if kind == NodeKind::Directory {
            self.explorer_toggle(id, kind, cx);
        }
        cx.notify();
    }

    /// The tree keyboard on the focused row (`tree::key`).
    fn explorer_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = match e.keystroke.key.as_str() {
            "up" => Key::Up,
            "down" => Key::Down,
            "home" => Key::Home,
            "end" => Key::End,
            "left" => Key::Left,
            "right" => Key::Right,
            "enter" => Key::Enter,
            "space" => Key::Space,
            // F2 asks for a rename, which is not available yet.
            "f2" => {
                cx.stop_propagation();
                return;
            }
            _ => return,
        };
        cx.stop_propagation();
        let session = &self.explorer.session;
        let rows = tree::rows(session);
        let Some(index) = tree::focused_index(&rows, session.focus()) else {
            return;
        };
        let effect = tree::key(session, &rows, index, key);
        let kind = |id: NodeId| {
            rows.iter()
                .find(|row| row.node.id == id)
                .map(|row| row.node.kind)
        };
        let target = match effect {
            KeyEffect::Toggle(id) => kind(id).map(|k| (id, k)),
            _ => None,
        };
        let reveal = match effect {
            KeyEffect::Focus(id) => rows.iter().position(|row| row.node.id == id),
            _ => None,
        };
        drop(rows);
        match effect {
            KeyEffect::Focus(id) => {
                self.explorer.session.set_focus(Some(id));
                if let Some(index) = reveal {
                    self.explorer_reveal(index);
                }
            }
            KeyEffect::Toggle(_) => {
                if let Some((id, kind)) = target {
                    self.explorer_toggle(id, kind, cx);
                }
            }
            // Files open in the editor, which arrives later.
            KeyEffect::Open(_) | KeyEffect::None => {}
        }
        cx.notify();
    }

    /// Keeps the row at `index` inside the tree viewport (the browser scrolls a focused
    /// row into view).
    fn explorer_reveal(&mut self, index: usize) {
        let m = self.metrics;
        let handle = &self.explorer.scroll;
        let viewport = m.css(handle.bounds().size.height);
        if viewport <= 0.0 {
            return;
        }
        let offset = -m.css(handle.offset().y);
        let top = index as f32 * ROW;
        let next = if top < offset {
            top
        } else if top + ROW > offset + viewport {
            top + ROW - viewport
        } else {
            return;
        };
        handle.set_offset(point(px(0.0), -m.px(next.max(0.0))));
    }

    /// The window is closing. With a folder open and no documents it closes at once.
    /// D1a-2 seam: open documents with drafts will ask here before the window goes.
    pub(crate) fn close_requested(&mut self) -> bool {
        true
    }

    // ---- rendering -------------------------------------------------------------------------

    /// The Explorer (`Explorer.tsx`) in a box `width × height` CSS px. `interactive` is false
    /// for a second copy painted in the same frame (it takes neither focus nor input);
    /// `locked` is Edit, where the widget's content is inert.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn explorer_panel(
        &self,
        width: f32,
        height: f32,
        interactive: bool,
        locked: bool,
        m: Metrics,
        t: Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let session = &self.explorer.session;
        let disabled = self.explorer.busy || locked;
        let live = interactive && !locked;
        let rows = tree::rows(session);
        let focused = tree::focused(&rows, session.focus());
        let root = session.root().cloned();
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(m.px(2.0))
            .min_h(m.px(32.0))
            .px(m.px(6.0))
            .py(m.px(2.0))
            .border_b(m.border(1.0))
            .border_color(t.border)
            .child({
                let name = root.as_ref().map_or_else(
                    || SharedString::from("Nenhuma pasta aberta"),
                    |root| root.name.clone().into(),
                );
                let title = root
                    .as_ref()
                    .map(|root| SharedString::from(root.name.clone()));
                titled(
                    div()
                        .id("explorer-root-name")
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_weight(css_weight(700.0))
                        .child(name),
                    "explorer-root-name",
                    title,
                )
            })
            .child(
                icon_button("explorer-pick", "folder-open")
                    .label("Abrir pasta")
                    .size(26.0, 20.0)
                    .color(t.text)
                    .disabled(disabled || !live)
                    .on_click(cx.listener(|this, _, _, cx| this.open_project_folder(cx))),
            )
            .when(root.is_some(), |el| {
                el.child(
                    icon_button("explorer-refresh", "arrow-path")
                        .label("Atualizar árvore")
                        .size(26.0, 20.0)
                        .color(t.text)
                        .disabled(disabled || !live)
                        .on_click(cx.listener(|this, _, _, cx| this.explorer_refresh(cx))),
                )
                .child(
                    icon_button("explorer-release", "x-mark")
                        .label("Fechar pasta")
                        .size(26.0, 20.0)
                        .color(t.text)
                        .disabled(disabled || !live)
                        .on_click(cx.listener(|this, _, _, cx| this.release_project(cx))),
                )
            });
        let mut panel = div()
            .id("explorer")
            .role(gpui::Role::Region)
            .aria_label("Explorador de arquivos")
            .w(m.px(width))
            .h(m.px(height))
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(t.surface)
            .text_size(m.px(12.0))
            .line_height(m.px(16.0))
            .text_color(t.text)
            .child(header);
        if let Some(root) = root.as_ref() {
            let selected = rows.iter().find(|row| Some(row.node.id) == focused);
            let selected_name = selected.map(|row| SharedString::from(row.node.name.clone()));
            let selected_title = selected.map(|row| {
                SharedString::from(if row.path.is_empty() {
                    root.name.clone()
                } else {
                    row.path.clone()
                })
            });
            // `.explorer-write-actions`: shown, disabled until writes arrive.
            let write = |id: &'static str, glyph: &'static str, label: &'static str| {
                div().w(m.px(25.0)).flex().justify_center().child(
                    icon_button(id, glyph)
                        .label(label)
                        .size(24.0, 20.0)
                        .color(t.text)
                        .disabled(true),
                )
            };
            panel = panel.child(
                div()
                    .id("explorer-write-actions")
                    .role(gpui::Role::Group)
                    .aria_label("Ações do item selecionado")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(m.px(2.0))
                    .px(m.px(6.0))
                    .border_b(m.border(1.0))
                    .border_color(t.border)
                    .child(titled(
                        div()
                            .id("explorer-selected")
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(t.text_muted)
                            .children(selected_name),
                        "explorer-selected",
                        selected_title,
                    ))
                    .child(write("explorer-new-file", "document-plus", "Novo arquivo"))
                    .child(write("explorer-new-folder", "folder-plus", "Nova pasta"))
                    .child(
                        button("explorer-rename")
                            .plain()
                            .label("Renomear")
                            .accessible_name("Renomear arquivo")
                            .text(12.0, 400.0)
                            .disabled(true),
                    ),
            );
            // The Git line only for a root without `.git`; with one, the Git status of a
            // later step is not shown yet.
            if self.explorer.has_git == Some(false) {
                let max = (height * 0.2).min(64.0);
                panel = panel.child(
                    div()
                        .id("explorer-git-status")
                        .role(gpui::Role::Status)
                        .flex_none()
                        .max_h(m.px(max))
                        .border_b(m.border(1.0))
                        .border_color(t.border)
                        .text_size(m.px(11.0))
                        .line_height(m.px(15.0))
                        .text_color(t.text_muted)
                        .child(
                            geppui::scroll_area("explorer-git-scroll", &self.explorer.git_scroll)
                                .thin()
                                .arrows(true)
                                .locked(!interactive)
                                .child(
                                    div()
                                        .px(m.px(8.0))
                                        .py(m.px(3.0))
                                        .flex()
                                        .flex_wrap()
                                        .items_end()
                                        // Full width so the message wraps inside the panel
                                        // (GPUI has no inline flow for the trailing button).
                                        .child(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .child(format!("Git: {NOT_REPOSITORY}")),
                                        )
                                        .child(
                                            div().ml(m.px(6.0)).child(
                                                button("explorer-git-refresh")
                                                    .plain()
                                                    .label("Atualizar")
                                                    .accessible_name("Atualizar Git no Explorador")
                                                    .text(11.0, 400.0)
                                                    .foreground(t.text_muted)
                                                    .disabled(true),
                                            ),
                                        ),
                                ),
                        ),
                );
            }
        } else {
            panel = panel.child(
                div()
                    .flex_none()
                    .px(m.px(10.0))
                    .py(m.px(6.0))
                    .text_color(t.text_muted)
                    .child(div().child("Escolha uma pasta local para navegar pelos arquivos."))
                    .child(
                        div().flex().mt(m.px(6.0)).child(
                            button("explorer-open")
                                .label("Abrir pasta")
                                .text(12.0, 400.0)
                                .foreground(t.text_muted)
                                .disabled(disabled || !live)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open_project_folder(cx)),
                                ),
                        ),
                    ),
            );
        }
        let tree = root.as_ref().map(|_| {
            let mut items: Vec<AnyElement> = Vec::new();
            for row in &rows {
                let focus = Some(row.node.id) == focused;
                items.push(self.explorer_row(row, focus, width, live, disabled, m, t, cx));
                let id = row.node.id;
                if row.node.kind == NodeKind::Directory && session.is_expanded(id) {
                    if let Some(error) = session.error_of(id) {
                        items.push(self.explorer_inline_error(
                            id,
                            error,
                            disabled || !live,
                            m,
                            t,
                            cx,
                        ));
                    } else if session.children(id).is_some_and(<[_]>::is_empty) {
                        items.push(
                            div()
                                .px(m.px(10.0))
                                .py(m.px(6.0))
                                .text_color(t.text_muted)
                                .child("Pasta vazia")
                                .into_any_element(),
                        );
                    }
                }
            }
            div()
                .id("explorer-tree")
                .role(gpui::Role::Tree)
                .aria_label("Arquivos da pasta")
                .flex()
                .flex_col()
                .children(items)
        });
        panel = panel.child(
            div().flex_1().min_h_0().child(
                geppui::scroll_area(
                    if interactive {
                        "explorer-scroll"
                    } else {
                        "explorer-scroll-copy"
                    },
                    &self.explorer.scroll,
                )
                .thin()
                .locked(!interactive)
                .children(tree),
            ),
        );
        let feedback: Option<SharedString> = if self.explorer.busy {
            Some("Carregando…".into())
        } else {
            session.error().map(|e| SharedString::from(e.to_owned()))
        };
        panel
            .when_some(feedback, |el, text| {
                el.child(
                    div()
                        .id("explorer-feedback")
                        .role(gpui::Role::Status)
                        .flex_none()
                        .max_h(m.px((height * 0.2).min(64.0)))
                        .overflow_hidden()
                        .px(m.px(8.0))
                        .py(m.px(2.0))
                        .text_size(m.px(11.0))
                        .line_height(m.px(15.0))
                        .child(text),
                )
            })
            .into_any_element()
    }

    /// One `.explorer-row` (`treeitem`).
    #[allow(clippy::too_many_arguments)]
    fn explorer_row(
        &self,
        row: &Row<'_>,
        focused: bool,
        width: f32,
        live: bool,
        disabled: bool,
        m: Metrics,
        t: Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let session = &self.explorer.session;
        let node = row.node;
        let (id, kind) = (node.id, node.kind);
        let folder = kind == NodeKind::Directory;
        let expanded = folder && session.is_expanded(id);
        let selected = session.active() == Some(id);
        let blocked = kind == NodeKind::Blocked;
        let indent = tree::indent(row.level, f64::from(width)) as f32;
        let accent = t.accent;
        let key = SharedString::from(format!("explorer-node-{}", id.0));
        let title = if blocked {
            format!("{} — item não suportado", node.name)
        } else {
            node.name.clone()
        };
        let chevron = if folder {
            icon("chevron-right", m)
                .size(12.0)
                .color(t.text)
                .rotate_half_turns(if expanded { 0.5 } else { 0.0 })
                .into_any_element()
        } else {
            div().size(m.px(12.0)).into_any_element()
        };
        let element = div()
            .id(key.clone())
            .role(gpui::Role::TreeItem)
            .aria_label(SharedString::from(node.name.clone()))
            .aria_level(row.level)
            .aria_position_in_set(row.position)
            .aria_size_of_set(row.count)
            .when(folder, |el| el.aria_expanded(expanded))
            .aria_selected(selected)
            .flex()
            .flex_none()
            .items_center()
            .gap(m.px(4.0))
            .w_full()
            .min_w_0()
            .h(m.px(ROW))
            // A transparent 1px edge carries the inset focus outline; the padding gives it back.
            .border(m.border(1.0))
            .border_color(gpui::transparent_black())
            .pl(m.px((indent - 1.0).max(0.0)))
            .pr(m.px(5.0))
            .cursor_pointer()
            .when(selected, |el| {
                el.bg(t.surface.blend(t.accent.opacity(0.18)))
            })
            .hover(move |s| s.bg(t.border))
            .when(blocked || disabled, |el| el.opacity(0.6))
            .when(live && focused, |el| {
                el.track_focus(&self.explorer.tree_focus)
                    .focus_visible(move |s| s.border_color(accent))
                    .on_key_down(
                        cx.listener(|this, e: &KeyDownEvent, _, cx| this.explorer_key(e, cx)),
                    )
            })
            .when(live, |el| {
                el.on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                    // Enter and Space act in the key handler.
                    if !e.is_keyboard() {
                        this.explorer_click(id, kind, window, cx);
                    }
                }))
            })
            .child(chevron)
            .child(
                icon(if folder { "folder" } else { "document" }, m)
                    .size(15.0)
                    .color(t.text),
            )
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(SharedString::from(node.name.clone())),
            );
        titled(element, key, Some(title.into())).into_any_element()
    }

    /// `.explorer-inline-error`: a folder's refused listing and "Tentar novamente".
    fn explorer_inline_error(
        &self,
        id: NodeId,
        error: ExplorerError,
        disabled: bool,
        m: Metrics,
        t: Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(SharedString::from(format!("explorer-error-{}", id.0)))
            .role(gpui::Role::Alert)
            .flex()
            .flex_wrap()
            .items_end()
            .gap(m.px(4.0))
            .px(m.px(10.0))
            .py(m.px(6.0))
            .text_color(t.text_muted)
            .child(div().child(error.message()))
            .child(
                button(SharedString::from(format!("explorer-retry-{}", id.0)))
                    .plain()
                    .label("Tentar novamente")
                    .text(12.0, 400.0)
                    .foreground(t.text_muted)
                    .disabled(disabled)
                    .on_click(cx.listener(|this, _, _, cx| this.explorer_refresh(cx))),
            )
            .into_any_element()
    }

    /// The trace's view of the Explorer: names, levels and kinds only, never a path.
    pub(crate) fn trace_explorer(&self) -> serde_json::Value {
        let session = &self.explorer.session;
        let rows = tree::rows(session);
        let focus = tree::focused(&rows, session.focus())
            .and_then(|id| rows.iter().find(|row| row.node.id == id))
            .map(|row| row.node.name.clone());
        serde_json::json!({
            "rows": rows
                .iter()
                .map(|row| serde_json::json!([
                    row.node.name,
                    row.level,
                    row.node.kind.as_str(),
                    session.is_expanded(row.node.id),
                ]))
                .collect::<Vec<_>>(),
            "focus": focus,
            "error": session.error(),
            "busy": self.explorer.busy,
            "git": self.explorer.has_git,
        })
    }
}
