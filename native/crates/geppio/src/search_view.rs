//! "Busca no projeto" (reference `search/SearchPanel.tsx`, `search/session.ts`,
//! `search/search.css`, `shared-views/SearchView.ts`): one memory-only session per window,
//! shown by GeppIO Code's Search activity and by the floating window ([`crate::floating`]).
//!
//! - **Session**: the query, the case option and the filters are shared by both
//!   presentations (each has its own fields, kept in step); a search, its pages and its
//!   feedback survive switching activities and closing the window.
//! - **Jobs** ([`search_fs::run_search`]): Enter or "Buscar" starts one scan off the UI
//!   thread with a copy of the Explorer's grant; a new search revokes the previous job,
//!   Cancel keeps the matches found, and a changed or lost root (or an Explorer write)
//!   revokes the results. The window reads pages of at most 100 matches from the job (every
//!   80 ms while it runs), never the disk.
//! - **Opening a match** goes through the document transaction ([`search_fs::open_match`],
//!   then [`Workbench::document_adopt_found`]): the root, the file's chain, content and
//!   witness are checked again; an open tab keeps its model, draft and undo; the match is
//!   selected only while the tab's saved snapshot and displayed text both equal the scanned
//!   file, otherwise the reference's notice says the tab was kept. The editor takes the
//!   focus.
//! - "Substituir ocorrências" (filtered replacement) is drawn and unavailable until the next
//!   batch.
use std::sync::Arc;
use std::time::Duration;

use geppio_core::document::DocumentError;
use geppio_core::document::registry::Location;
use geppio_core::explorer::NodeId;
use geppio_core::search::scan::{Job, Page, SearchData, SearchMatch, Slot, SystemClock};
use geppio_core::search::text::utf16_to_byte;
use geppio_core::search::{
    self, Filters, SEARCH_LIMITS, Status, excluded_directories, inside_git, texts, valid_query,
};
use geppui::{Metrics, TextField, Theme, button, checkbox, disclosure};
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, FocusHandle, Hsla, InteractiveElement,
    IntoElement, ParentElement, Rgba, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, Task, Window, div, prelude::FluentBuilder,
};

use crate::floating::Kind;
use crate::search_fs::{self, OpenFailure, Target, Witness};
use crate::workbench::Workbench;

/// Where the search panel is shown; each keeps its own fields, disclosures and scroll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// GeppIO Code's Search activity (with "Abrir busca em janela").
    Panel,
    /// The floating window.
    Window,
}

impl Surface {
    fn index(self) -> usize {
        self as usize
    }
    /// The element ids' prefix.
    fn key(self) -> &'static str {
        match self {
            Surface::Panel => "code-search",
            Surface::Window => "window-search",
        }
    }
    const ALL: [Surface; 2] = [Surface::Panel, Surface::Window];
}

/// One of the three text fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Query,
    Path,
    Extensions,
}

/// One presentation's own state.
pub struct SurfaceUi {
    pub query: Entity<TextField>,
    pub path: Entity<TextField>,
    pub extensions: Entity<TextField>,
    filters_open: bool,
    excluded_open: bool,
    scroll: ScrollHandle,
}

impl SurfaceUi {
    fn field(&self, field: Field) -> &Entity<TextField> {
        match field {
            Field::Query => &self.query,
            Field::Path => &self.path,
            Field::Extensions => &self.extensions,
        }
    }
}

/// The window's search session (`SearchSession`).
pub struct SearchUi {
    surfaces: [SurfaceUi; 2],
    pub query: String,
    pub match_case: bool,
    pub filters: Filters,
    /// The root the session belongs to.
    root: Option<NodeId>,
    pub submitted: String,
    pub status: Status,
    /// The last page without its items (its counts and reason).
    pub page: Option<Page>,
    pub matches: Vec<SearchMatch>,
    pub feedback: Option<String>,
    /// The window's one scanner: the current job, and whether a scan task still runs.
    scanner: Slot<SearchData<Witness>>,
    /// The root the current job scans (opens refuse another grant's root).
    job_root: Option<NodeId>,
    next_job: u64,
    /// Bumped by every new search, cancel, revocation and reset: older polls and opens
    /// apply nothing.
    generation: u64,
    /// A start waits for the Explorer's operation to return the grant, or for the previous
    /// scan task to return (one scanner per window).
    waiting: bool,
    poll: Option<Task<()>>,
    opening: bool,
}

impl SearchUi {
    pub fn new(cx: &mut Context<Workbench>) -> Self {
        let surfaces = Surface::ALL.map(|surface| {
            let field = |cx: &mut Context<Workbench>,
                         which: Field,
                         max: usize,
                         label: &'static str,
                         placeholder: Option<&'static str>| {
                let entity = cx.new(|cx| {
                    let field = TextField::new(cx)
                        .font(12.0, 16.0)
                        .max_length(max)
                        .label(label);
                    match placeholder {
                        Some(text) => field.placeholder(text),
                        None => field,
                    }
                });
                cx.subscribe(&entity, move |this, _, event, cx| match event {
                    geppui::TextFieldEvent::Changed => {
                        this.search_field_changed(surface, which, cx)
                    }
                    // Enter in any field of the form submits it.
                    geppui::TextFieldEvent::Submitted => this.search_start(cx),
                })
                .detach();
                entity
            };
            SurfaceUi {
                query: field(cx, Field::Query, SEARCH_LIMITS.query, texts::QUERY, None),
                path: field(
                    cx,
                    Field::Path,
                    search::PATH_LIMIT,
                    texts::PATH,
                    Some(texts::PATH_PLACEHOLDER),
                ),
                extensions: field(
                    cx,
                    Field::Extensions,
                    search::EXTENSIONS_LIMIT,
                    texts::EXTENSIONS,
                    Some(texts::EXTENSIONS_PLACEHOLDER),
                ),
                filters_open: false,
                excluded_open: false,
                scroll: ScrollHandle::new(),
            }
        });
        Self {
            surfaces,
            query: String::new(),
            match_case: false,
            filters: Filters::default(),
            root: None,
            submitted: String::new(),
            status: Status::Idle,
            page: None,
            matches: Vec::new(),
            feedback: None,
            scanner: Slot::default(),
            job_root: None,
            next_job: 0,
            generation: 0,
            waiting: false,
            poll: None,
            opening: false,
        }
    }

    /// `canCancel`.
    pub fn can_cancel(&self) -> bool {
        matches!(self.status, Status::Starting | Status::Running)
            || self.status == Status::Failed
                && self
                    .page
                    .as_ref()
                    .is_some_and(|p| p.status == Status::Running)
    }

    /// The panel's fields of `surface` (focus names, the trace).
    pub fn fields(&self, surface: Surface) -> &SurfaceUi {
        &self.surfaces[surface.index()]
    }

    /// `invalidate()`: older polls and opens apply nothing, and the running job is
    /// revoked (`release`).
    fn invalidate(&mut self) -> u64 {
        self.generation += 1;
        self.poll = None;
        self.waiting = false;
        self.scanner.revoke();
        self.job_root = None;
        self.generation
    }

    /// `idle`: no search, page or feedback.
    fn idle(&mut self) {
        self.status = Status::Idle;
        self.submitted.clear();
        self.page = None;
        self.matches.clear();
        self.feedback = None;
    }
}

/// `color-mix(in srgb, a p, b)`.
fn mix(a: Hsla, b: Hsla, p: f32) -> Hsla {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    Rgba {
        r: a.r * p + b.r * (1.0 - p),
        g: a.g * p + b.g * (1.0 - p),
        b: a.b * p + b.b * (1.0 - p),
        a: 1.0,
    }
    .into()
}

/// A project-search text box (`padding: 5px 7px`, 4px radius) with the document focus
/// outline (2px in the text colour, 3px away).
fn search_input(field: &Entity<TextField>, focused: bool, m: Metrics, t: Theme) -> Div {
    div()
        .relative()
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .px(m.px(7.0))
                .py(m.px(5.0))
                .rounded(m.px(4.0))
                .border(m.border(1.0))
                .border_color(t.border)
                .bg(t.surface)
                .text_color(t.text)
                .cursor_text()
                .child(div().flex_1().min_w_0().child(field.clone())),
        )
        .when(focused, |el| {
            el.child(
                div()
                    .absolute()
                    .top(m.px(-5.0))
                    .left(m.px(-5.0))
                    .right(m.px(-5.0))
                    .bottom(m.px(-5.0))
                    .rounded(m.px(9.0))
                    .border(m.border(2.0))
                    .border_color(t.text),
            )
        })
}

/// A `<label>` that focuses its field when clicked.
fn field_label(
    id: SharedString,
    text: &'static str,
    field: &Entity<TextField>,
    cx: &mut Context<Workbench>,
) -> impl IntoElement {
    let field = field.clone();
    div()
        .id(id)
        .child(text)
        .on_click(cx.listener(move |_, _, window, cx| {
            let handle = gpui::Focusable::focus_handle(&field, cx);
            window.focus(&handle, cx);
        }))
}

impl Workbench {
    /// A field changed in one presentation: the session takes it and the other
    /// presentation's field follows.
    fn search_field_changed(&mut self, surface: Surface, which: Field, cx: &mut Context<Self>) {
        let text = self.search.surfaces[surface.index()]
            .field(which)
            .read(cx)
            .text()
            .to_owned();
        match which {
            Field::Query => self.search.query = text.clone(),
            Field::Path => self.search.filters.path = text.clone(),
            Field::Extensions => self.search.filters.extensions = text.clone(),
        }
        for other in Surface::ALL.into_iter().filter(|s| *s != surface) {
            let twin = self.search.surfaces[other.index()].field(which).clone();
            if twin.read(cx).text() != text {
                twin.update(cx, |f, cx| f.set_text(&text, cx));
            }
        }
        cx.notify();
    }

    /// "Buscar" is available: a root, a valid query and filters, outside Edit.
    fn search_startable(&self) -> bool {
        let s = &self.search;
        s.root.is_some()
            && !self.editing()
            && !self.window_closing()
            && valid_query(&s.query)
            && s.filters.valid()
    }

    /// `start()`: a new search replaces the previous one.
    pub(crate) fn search_start(&mut self, cx: &mut Context<Self>) {
        if !self.search_startable() {
            return;
        }
        let s = &mut self.search;
        s.invalidate();
        s.idle();
        s.status = Status::Starting;
        s.submitted = s.query.clone();
        self.search_launch(cx);
        cx.notify();
    }

    /// Starts the job once the Explorer's grant is at hand (an Explorer operation holds it
    /// for a moment: the start waits for it).
    fn search_launch(&mut self, cx: &mut Context<Self>) {
        let generation = self.search.generation;
        // One scanner per window: a revoked scan still returning comes first.
        if self.search.scanner.scanning() {
            self.search.waiting = true;
            return;
        }
        let Some(grant) = self.explorer.terminal_grant() else {
            self.search.waiting = true;
            return;
        };
        self.search.waiting = false;
        let refused = |this: &mut Self| {
            this.search.status = Status::Failed;
            this.search.feedback = Some(texts::UNAVAILABLE.to_owned());
        };
        let Some((root, _, store)) = grant.filter(|(root, _, _)| Some(*root) == self.search.root)
        else {
            refused(self);
            return;
        };
        // `scope`: a root at or beneath `.git` is refused.
        if store.descriptor().is_none_or(|(path, _)| inside_git(path)) {
            refused(self);
            return;
        }
        self.search.next_job += 1;
        let Some(job) = Job::search(
            self.search.next_job,
            &self.search.submitted,
            self.search.match_case,
            self.search.filters.clone(),
            SEARCH_LIMITS,
            Box::new(SystemClock::start()),
        ) else {
            refused(self);
            return;
        };
        let job = Arc::new(job);
        // A Cancel pressed while the start waited cancels the new job before it reads.
        if self.search.status == Status::Canceling {
            job.cancel();
        }
        self.search.scanner.begin(job.clone());
        self.search.job_root = Some(root);
        let scan = job.clone();
        let task = cx
            .background_executor()
            .spawn(async move { search_fs::run_search(&scan, &store, root) });
        cx.spawn(async move |this, cx| {
            task.await;
            let _ = this.update(cx, |this, cx| {
                this.search.scanner.finished();
                if this.search.waiting {
                    this.search_launch(cx);
                }
                cx.notify();
            });
        })
        .detach();
        let page = job.page(0);
        self.search_accept(page, generation, cx);
    }

    /// `accept(result)`: a page of the current search; more pages are read at once, a
    /// running job again after 80 ms.
    fn search_accept(&mut self, mut page: Page, generation: u64, cx: &mut Context<Self>) {
        if generation != self.search.generation {
            return;
        }
        let items = std::mem::take(&mut page.items);
        let s = &mut self.search;
        s.status = page.status;
        s.matches.extend(items);
        let delay = if page.more {
            Some(0)
        } else if page.status == Status::Running {
            Some(80)
        } else {
            None
        };
        s.page = Some(page);
        s.poll = delay.map(|ms| {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(ms))
                    .await;
                let _ = this.update(cx, |this, cx| this.search_poll(generation, cx));
            })
        });
        cx.notify();
    }

    /// Reads the next page of the current job.
    fn search_poll(&mut self, generation: u64, cx: &mut Context<Self>) {
        if generation != self.search.generation {
            return;
        }
        let Some(job) = self.search.scanner.current() else {
            return;
        };
        let page = job.page(self.search.matches.len());
        self.search_accept(page, generation, cx);
    }

    /// `cancel()`: the job stops and the matches found so far stay (the remaining pages
    /// are still read).
    pub(crate) fn search_cancel(&mut self, cx: &mut Context<Self>) {
        if !self.search.can_cancel() {
            return;
        }
        let s = &mut self.search;
        s.feedback = None;
        let Some(job) = s.scanner.current() else {
            // The start still waits: the job is canceled when it starts.
            s.status = Status::Canceling;
            cx.notify();
            return;
        };
        job.cancel();
        s.generation += 1;
        s.poll = None;
        let generation = s.generation;
        let page = job.page(s.matches.len());
        self.search_accept(page, generation, cx);
    }

    /// The Explorer's root or tree changed (`connect`'s sync): a different root resets the
    /// session; an Explorer write revokes the results with the reference's notice. A start
    /// that waited for the grant goes ahead.
    pub(crate) fn search_sync(&mut self, mutated: bool, cx: &mut Context<Self>) {
        let root = self.explorer.session.root().map(|r| r.id);
        if root == self.search.root && !mutated {
            if self.search.waiting {
                self.search_launch(cx);
                cx.notify();
            }
            return;
        }
        let s = &mut self.search;
        let had_page = s.page.is_some();
        s.invalidate();
        s.idle();
        s.root = root;
        if mutated && had_page {
            s.feedback = Some(texts::TREE_CHANGED.to_owned());
        }
        cx.notify();
    }

    /// `expired(feedback)`: the job's root no longer validates; the results go.
    fn search_expired(&mut self, feedback: &str) {
        let s = &mut self.search;
        s.invalidate();
        s.idle();
        s.feedback = Some(feedback.to_owned());
    }

    /// The window is closing: the search and the Quick Open inventory are revoked at once
    /// (their scans stop at the next check) and nothing starts again.
    pub(crate) fn project_jobs_revoke(&mut self, cx: &mut Context<Self>) {
        // The results go with their job: nothing shown may point at a revoked scan.
        self.search.invalidate();
        self.search.idle();
        self.quick_open_revoke(cx);
        cx.notify();
    }

    /// `open(id)`: a match opens through the document transaction (busy while it runs).
    pub(crate) fn search_open(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.editing() || self.documents_disabled() || self.explorer_disabled() {
            return;
        }
        let Some(job) = self.search.scanner.current() else {
            return;
        };
        let Some((found, target)) = job.target(id) else {
            return;
        };
        let Some(Some((root, _, store))) = self.explorer.terminal_grant() else {
            return;
        };
        // The grant must still be the root the session and the job belong to.
        if Some(root) != self.search.root || Some(root) != self.search.job_root {
            self.search.feedback = Some(texts::STALE_RESULT.to_owned());
            cx.notify();
            return;
        }
        let job_id = job.id;
        self.search.opening = true;
        self.document_begin(cx);
        let read = target.clone();
        let task = cx
            .background_executor()
            .spawn(async move { search_fs::open_match(&store, root, &read) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.search_opened(job_id, root, found, &target, result, cx)
            });
        })
        .detach();
        cx.notify();
    }

    /// The open ended: the document is adopted even when the search moved on (its grant
    /// survives), and only the current search selects its match.
    fn search_opened(
        &mut self,
        job_id: u64,
        root: NodeId,
        found: SearchMatch,
        target: &Target,
        result: Result<search_fs::Found, OpenFailure>,
        cx: &mut Context<Self>,
    ) {
        self.search.opening = false;
        // Validity follows the job and its results: a Cancel keeps both, a new search, a
        // reset or a revocation replaces them.
        let current = self
            .search
            .scanner
            .current()
            .is_some_and(|job| job.id == job_id);
        let outcome = match result {
            Err(OpenFailure::Expired) => {
                let message = DocumentError::Stale.message();
                self.documents.notice = Some(message.to_owned());
                if current {
                    self.search_expired(message);
                }
                None
            }
            Err(failure) => {
                let message = match failure {
                    OpenFailure::Document(code) => code.message(),
                    _ => texts::STALE_RESULT,
                };
                self.documents.notice = Some(message.to_owned());
                if current {
                    self.search.feedback = Some(message.to_owned());
                }
                None
            }
            Ok((opened, names)) => {
                let location = Some(Location {
                    root: root.0,
                    names,
                });
                match self.document_adopt_found(opened, location, Some(&target.2), cx) {
                    Ok(adopted) => Some(adopted),
                    Err(message) => {
                        self.documents.notice = Some(message.clone());
                        if current {
                            self.search.feedback = Some(message);
                        }
                        None
                    }
                }
            }
        };
        self.document_end(cx);
        if let Some(id) = outcome
            && current
        {
            let shown = self.document_reveal(id, (found.line, found.column, found.length), cx);
            self.search.feedback = (!shown).then(|| texts::PRESERVED.to_owned());
        }
        cx.notify();
    }

    /// "Abrir busca em janela" from the panel.
    fn search_open_window(&mut self, cx: &mut Context<Self>) {
        let opener =
            geppui::button::registered_focus(&SharedString::from("code-search-window"), cx);
        self.floating_open(Kind::Search, Some(opener), cx);
    }

    // ---- rendering -------------------------------------------------------------------------

    /// `SearchPanel`: the form, the policy, the excluded folders, the status, the feedback,
    /// the (unavailable) replacement and the results.
    pub(crate) fn search_panel(
        &mut self,
        surface: Surface,
        m: Metrics,
        t: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = surface.key();
        let id = |part: &str| SharedString::from(format!("{key}-{part}"));
        let locked = self.editing();
        let startable = self.search_startable();
        let s = &self.search;
        let ui = &s.surfaces[surface.index()];
        let focused = |field: &Entity<TextField>| field.read(cx).is_focused(window);
        let (query_focused, path_focused, extensions_focused) = (
            focused(&ui.query),
            focused(&ui.path),
            focused(&ui.extensions),
        );
        let query_invalid = !s.query.is_empty() && !valid_query(&s.query);
        let filters_valid = s.filters.valid();
        let filters = div()
            .flex()
            .flex_col()
            .child(field_label(id("path-label"), texts::PATH, &ui.path, cx))
            .child(search_input(&ui.path, path_focused, m, t))
            .child(field_label(
                id("extensions-label"),
                texts::EXTENSIONS,
                &ui.extensions,
                cx,
            ))
            .child(search_input(&ui.extensions, extensions_focused, m, t))
            .when(!filters_valid, |el| {
                el.child(
                    div()
                        .id(id("filters-alert"))
                        .role(gpui::Role::Alert)
                        .my(m.px(8.0))
                        .child(texts::FILTERS_INVALID),
                )
            });
        let match_case = s.match_case;
        let filters_open = ui.filters_open;
        let excluded_open = ui.excluded_open;
        let can_cancel = s.can_cancel();
        let actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(m.px(6.0))
            .child(
                button(id("start"))
                    .label(texts::START)
                    .text(12.0, 400.0)
                    .disabled(!startable)
                    .on_click(cx.listener(|this, _, _, cx| this.search_start(cx))),
            )
            .child(
                button(id("cancel"))
                    .label(texts::CANCEL)
                    .text(12.0, 400.0)
                    .disabled(!can_cancel)
                    .on_click(cx.listener(|this, _, _, cx| this.search_cancel(cx))),
            )
            .when(surface == Surface::Panel, |el| {
                el.child(
                    button("code-search-window")
                        .label(texts::OPEN_WINDOW)
                        .text(12.0, 400.0)
                        .on_click(cx.listener(|this, _, _, cx| this.search_open_window(cx))),
                )
            });
        let index = surface.index();
        let form = div()
            .flex()
            .flex_col()
            .gap(m.px(6.0))
            .child(field_label(id("query-label"), texts::QUERY, &ui.query, cx))
            .child(search_input(&ui.query, query_focused, m, t))
            .when(query_invalid, |el| {
                el.child(div().my(m.px(8.0)).child(texts::QUERY_INVALID))
            })
            .child(
                div()
                    .id(id("option"))
                    .flex()
                    .items_center()
                    .gap(m.px(6.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.search.match_case = !this.search.match_case;
                        cx.notify();
                    }))
                    .child(
                        checkbox(id("match-case"), match_case)
                            .label(texts::MATCH_CASE)
                            .on_toggle(cx.listener(|this, checked: &bool, _, cx| {
                                this.search.match_case = *checked;
                                cx.notify();
                            })),
                    )
                    .child(texts::MATCH_CASE),
            )
            .child(
                disclosure(id("filters"), texts::FILTERS, filters_open)
                    .color(t.text_muted)
                    .on_toggle(cx.listener(move |this, open: &bool, _, cx| {
                        this.search.surfaces[index].filters_open = *open;
                        cx.notify();
                    }))
                    .child(filters),
            )
            .child(actions);
        let status = (!s.submitted.is_empty()).then(|| {
            search::status_line(
                s.status,
                &s.submitted,
                s.page.as_ref().map(|p| (p.found, p.files, p.skipped)),
                s.page.as_ref().and_then(|p| p.reason),
            )
        });
        let mark = mix(t.accent, t.surface, 0.42);
        let results = (!s.matches.is_empty()).then(|| {
            let rows: Vec<AnyElement> = s
                .matches
                .iter()
                .enumerate()
                .map(|(i, found)| result_row(surface, i, found, locked, mark, m, t, cx))
                .collect();
            div()
                .id(id("results"))
                .role(gpui::Role::List)
                .aria_label(texts::RESULTS)
                .my(m.px(8.0))
                .flex()
                .flex_col()
                .children(rows)
        });
        let content = div()
            .flex()
            .flex_col()
            .p(m.px(10.0))
            .child(form)
            .when(s.root.is_none(), |el| {
                el.child(div().mt(m.px(8.0)).child(texts::NO_PROJECT))
            })
            .child(
                div()
                    .mt(m.px(8.0))
                    .text_color(t.text_muted)
                    .child(texts::POLICY),
            )
            .child(
                div().mt(m.px(8.0)).child(
                    disclosure(id("excluded"), texts::EXCLUDED, excluded_open)
                        .color(t.text_muted)
                        .on_toggle(cx.listener(move |this, open: &bool, _, cx| {
                            this.search.surfaces[index].excluded_open = *open;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .mt(m.px(8.0))
                                .text_color(t.text_muted)
                                .child(excluded_directories()),
                        ),
                ),
            )
            .when_some(status, |el, line| {
                el.child(
                    div()
                        .id(id("status"))
                        .role(gpui::Role::Status)
                        .mt(m.px(8.0))
                        .child(SharedString::from(line)),
                )
            })
            .when_some(s.feedback.clone(), |el, feedback| {
                el.child(
                    div()
                        .id(id("feedback"))
                        .role(gpui::Role::Alert)
                        .mt(m.px(8.0))
                        .child(SharedString::from(feedback)),
                )
            })
            // The filtered replacement comes with the next batch: shown, not available.
            .when(!s.matches.is_empty(), |el| {
                el.child(
                    div().mt(m.px(8.0)).opacity(0.5).child(
                        disclosure(id("replace"), texts::REPLACE, false)
                            .color(t.text_muted)
                            .disabled(true),
                    ),
                )
            })
            .children(results);
        div()
            .id(id(""))
            .role(gpui::Role::Region)
            .aria_label(texts::TITLE)
            .size_full()
            .text_size(m.px(12.0))
            .line_height(m.px(16.0))
            .text_color(t.text)
            .child(
                // `.ui-scrollbar` on an `overflow: auto` box: an 11px custom bar with a
                // 5px pill and end arrows, only while the content overflows.
                geppui::scroll_area(id("scroll"), &ui.scroll)
                    .gutter(11.0, 5.0)
                    .arrows(true)
                    .auto_gutter()
                    .child(content),
            )
            .into_any_element()
    }

    /// The trace's view of the search: status, counts, results and whether the window is
    /// open (never a path).
    pub(crate) fn trace_search(&self) -> serde_json::Value {
        let s = &self.search;
        serde_json::json!({
            "status": s.status.as_str(),
            "query": s.submitted,
            "found": s.page.as_ref().map(|p| p.found),
            "files": s.page.as_ref().map(|p| p.files),
            "skipped": s.page.as_ref().map(|p| p.skipped),
            "reason": s.page.as_ref().and_then(|p| p.reason),
            "results": s.matches.len(),
            "first": s.matches.first().map(|m| format!("{} {}:{}", m.file, m.line, m.column)),
            "feedback": s.feedback,
            "matchCase": s.match_case,
            "window": self.floating.is_open(Kind::Search),
        })
    }
}

/// One result (`button.search-result`): `{file} L:C` and the snippet with its highlight.
#[allow(clippy::too_many_arguments)]
fn result_row(
    surface: Surface,
    index: usize,
    found: &SearchMatch,
    locked: bool,
    mark: Hsla,
    m: Metrics,
    t: Theme,
    cx: &mut Context<Workbench>,
) -> AnyElement {
    let key = SharedString::from(format!("{}-result-{index}", surface.key()));
    let focus: FocusHandle = geppui::button::registered_focus(&key, cx);
    let label = search::result_label(&found.file, found.line, found.column);
    let snippet = &found.snippet;
    let start = utf16_to_byte(snippet, found.highlight_start);
    let end = utf16_to_byte(snippet, found.highlight_end).max(start);
    let run = |len: usize, bold: bool| gpui::TextRun {
        len,
        font: gpui::Font {
            weight: if bold {
                gpui::FontWeight::BOLD
            } else {
                gpui::FontWeight::NORMAL
            },
            ..gpui::font("Consolas")
        },
        color: t.text,
        background_color: bold.then_some(mark),
        underline: None,
        strikethrough: None,
    };
    let runs: Vec<gpui::TextRun> = [
        (start, false),
        (end - start, true),
        (snippet.len() - end, false),
    ]
    .into_iter()
    .filter(|(len, _)| *len > 0)
    .map(|(len, bold)| run(len, bold))
    .collect();
    let id = found.id;
    let ring = t.ring;
    div()
        .id(key)
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(label))
        .when(!locked, |el| {
            el.track_focus(&focus)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.search_open(id, cx)))
        })
        .when(locked, |el| el.opacity(0.5))
        .focus_visible(move |s| {
            s.shadow(vec![
                gpui::BoxShadow::new(gpui::px(0.0), gpui::px(0.0), ring)
                    .spread_radius(gpui::px(2.0)),
            ])
        })
        .w_full()
        .min_w_0()
        .px(m.px(3.0))
        .py(m.px(5.0))
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_baseline()
                .gap(m.px(3.0))
                .child(SharedString::from(found.file.clone()))
                .child(
                    div()
                        .flex_none()
                        .text_size(m.px(10.0))
                        .text_color(t.text_muted)
                        .whitespace_nowrap()
                        .child(SharedString::from(format!(
                            "{}:{}",
                            found.line, found.column
                        ))),
                ),
        )
        .child(
            div()
                .text_size(m.px(11.0))
                .line_height(m.px(13.0))
                .child(gpui::StyledText::new(snippet.clone()).with_runs(runs)),
        )
        .into_any_element()
}
