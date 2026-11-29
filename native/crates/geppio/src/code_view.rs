//! GeppIO Code's presentation (reference `apps/GeppIOCode.tsx`) before any document or
//! terminal session exists:
//! - the activity rail "Atividades do Editor" on the Workbench rail frame;
//! - the Sidebar panels: the shared Explorer ([`crate::explorer_view`]), project search
//!   (`search/SearchPanel.tsx`) and Git (`git/GitChanges.tsx`);
//! - the editor card in Main (`files-editor/FileEditor.tsx`) and the terminal card in the
//!   Bottom tray (`terminal/TerminalView.tsx`).
//!
//! Each panel sits exactly on the Workbench region port it replaces. Controls that need an
//! editor, a terminal, Git or floating windows are shown in place and disabled.
use geppio_core::apps::code::{self, CodeActivity, GitMode};
use geppui::{
    Metrics, Rect, TextField, Theme, ThemeName, button, checkbox, css_weight, disclosure,
    icon_button, titled,
};
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, Hsla, InteractiveElement, IntoElement,
    ParentElement, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder,
};

use crate::bars::BAR_PITCH;
use crate::workbench::Workbench;

/// Chromium's `line-height: normal` for Segoe UI.
fn normal_line(size: f32) -> f32 {
    (size * 1.33).round()
}

/// The terminal emulator's background (`terminal/session.ts` themes).
fn terminal_background(t: &Theme) -> Hsla {
    if t.name == ThemeName::Dark {
        gpui::rgb(0x141922).into()
    } else {
        gpui::rgb(0xffffff).into()
    }
}

/// `.editor-region-panel` / `.direct-file-editor`: a 12px card on the surface colour.
fn card(m: Metrics, t: Theme) -> Div {
    div()
        .rounded(m.px(12.0))
        .border(m.border(1.0))
        .border_color(t.border)
        .bg(t.surface)
        .overflow_hidden()
}

/// GeppIO Code's panel state for this session.
pub struct CodeUi {
    /// "Texto a buscar" and the two "Filtrar arquivos" fields.
    pub query: Entity<TextField>,
    pub filter_path: Entity<TextField>,
    pub filter_extensions: Entity<TextField>,
    pub match_case: bool,
    pub filters_open: bool,
    pub excluded_open: bool,
    pub git_mode: GitMode,
    pub rail_scroll: ScrollHandle,
    pub search_scroll: ScrollHandle,
}

impl CodeUi {
    pub fn new(cx: &mut Context<Workbench>) -> Self {
        let field = |cx: &mut Context<Workbench>,
                     max: usize,
                     label: &'static str,
                     placeholder: Option<&'static str>| {
            let field = cx.new(|cx| {
                let field = TextField::new(cx)
                    .font(12.0, 16.0)
                    .max_length(max)
                    .label(label);
                match placeholder {
                    Some(text) => field.placeholder(text),
                    None => field,
                }
            });
            cx.subscribe(&field, |_, _, _: &geppui::TextFieldEvent, cx| cx.notify())
                .detach();
            field
        };
        Self {
            query: field(cx, code::SEARCH_QUERY_LIMIT, "Texto a buscar", None),
            filter_path: field(
                cx,
                code::SEARCH_PATH_LIMIT,
                "Caminho relativo",
                Some("src/ ou src/editor.ts"),
            ),
            filter_extensions: field(
                cx,
                code::SEARCH_EXTENSIONS_LIMIT,
                "Extensões",
                Some("ts, txt"),
            ),
            match_case: false,
            filters_open: false,
            excluded_open: false,
            git_mode: GitMode::Changes,
            rail_scroll: ScrollHandle::new(),
            search_scroll: ScrollHandle::new(),
        }
    }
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
    id: &'static str,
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
    /// The activity rail ("Atividades do Editor", `GeppIOCode.tsx` `rail`): "Explorador" in
    /// the header cell; quick open, project search, Git and reports in the tools column; only
    /// "Alternar tema" in the footer. Activities are toggles without a selected look (the
    /// reference styles only `aria-current`).
    pub(crate) fn code_rail(
        &mut self,
        m: Metrics,
        t: Theme,
        rail: geppio_core::Rect,
        cx: &mut Context<Self>,
    ) -> Div {
        let tr = crate::i18n::tr(cx);
        let presence = self.code_sidebar_presence();
        let state = self.apps.code;
        let activity = |a: CodeActivity, icon: &'static str, size: f32, glyph: f32| {
            icon_button(
                SharedString::from(format!("code-activity-{}", a.id())),
                icon,
            )
            .label(a.label())
            .size(size, glyph)
            .color(t.text_muted)
            .pressed(state.pressed(a, presence))
            .on_click(cx.listener(move |this, _, _, cx| this.select_code_activity(a, cx)))
        };
        let header = div()
            .id("code-rail-primary")
            .absolute()
            .left(m.px(7.0))
            .top(m.px(13.5))
            .child(activity(CodeActivity::Explorer, "folder", 34.0, 23.0))
            .into_any_element();
        let search = activity(CodeActivity::Search, "magnifying-glass", 32.0, 20.0);
        let git = activity(CodeActivity::Git, "git", 32.0, 20.0);
        // Quick open and the reports window need the project tools: shown, not available.
        let tools = [
            icon_button("code-quick-open", "document-magnifying-glass")
                .label("Abrir arquivo do projeto...")
                .color(t.text_muted)
                .disabled(true),
            search,
            git,
            icon_button("code-tools-window", "document-chart-bar")
                .label("Abrir relatórios do projeto")
                .color(t.text_muted)
                .disabled(true),
        ];
        let column_h = 18.0 + tools.len() as f32 * BAR_PITCH - (BAR_PITCH - 32.0);
        let buttons = tools
            .into_iter()
            .enumerate()
            .map(|(i, b)| {
                div()
                    .absolute()
                    .left(m.px(8.0))
                    .top(m.px(9.0 + i as f32 * BAR_PITCH))
                    .child(b)
                    .into_any_element()
            })
            .collect();
        let footer = vec![self.theme_toggle(t, tr, cx).into_any_element()];
        let scroll = self.apps.ui.rail_scroll.clone();
        self.rail_frame(
            m,
            t,
            rail,
            Some(header),
            (buttons, column_h, &scroll),
            Vec::new(),
            footer,
            cx,
        )
    }

    /// The selected activity's panel on the Sidebar port (`.editor-explorer-panel`); none
    /// while the port has no area (`hidden`).
    pub(crate) fn code_sidebar_panel(
        &self,
        width: f32,
        height: f32,
        m: Metrics,
        t: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let content = match self.apps.code.activity {
            CodeActivity::Explorer => {
                self.explorer_panel(width - 2.0, height - 2.0, true, false, m, t, cx)
            }
            CodeActivity::Search => self.code_search(m, t, window, cx),
            CodeActivity::Git => self.code_git(m, t, cx).into_any_element(),
        };
        Some(
            card(m, t)
                .w(m.px(width))
                .h(m.px(height))
                .child(content)
                .into_any_element(),
        )
    }

    /// `SearchPanel` without a folder: the form stays usable, the search itself is not.
    fn code_search(
        &self,
        m: Metrics,
        t: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = &self.apps.ui;
        let focused = |field: &Entity<TextField>| field.read(cx).is_focused(window);
        let (query_focused, path_focused, extensions_focused) = (
            focused(&ui.query),
            focused(&ui.filter_path),
            focused(&ui.filter_extensions),
        );
        let query = ui.query.read(cx).text().to_owned();
        let query_invalid = !query.is_empty() && !code::valid_search_query(&query);
        let filters_valid = code::valid_search_filters(
            ui.filter_path.read(cx).text(),
            ui.filter_extensions.read(cx).text(),
        );
        let action = |id: &'static str, label: &'static str| {
            button(id).label(label).text(12.0, 400.0).disabled(true)
        };
        let filters = div()
            .flex()
            .flex_col()
            .child(field_label(
                "code-search-path-label",
                "Caminho relativo",
                &ui.filter_path,
                cx,
            ))
            .child(search_input(&ui.filter_path, path_focused, m, t))
            .child(field_label(
                "code-search-extensions-label",
                "Extensões",
                &ui.filter_extensions,
                cx,
            ))
            .child(search_input(
                &ui.filter_extensions,
                extensions_focused,
                m,
                t,
            ))
            .when(!filters_valid, |el| {
                el.child(
                    div()
                        .id("code-search-filters-alert")
                        .role(gpui::Role::Alert)
                        .my(m.px(8.0))
                        .child("Use um caminho relativo literal, com / no fim para pastas. Separe as extensões por vírgula, sem ponto."),
                )
            });
        let match_case = ui.match_case;
        let form = div()
            .flex()
            .flex_col()
            .gap(m.px(6.0))
            .child(field_label(
                "code-search-query-label",
                "Texto a buscar",
                &ui.query,
                cx,
            ))
            .child(search_input(&ui.query, query_focused, m, t))
            .when(query_invalid, |el| {
                el.child(div().my(m.px(8.0)).child(
                    "Use até 256 caracteres UTF-16 em uma linha, sem caracteres de controle.",
                ))
            })
            .child(
                div()
                    .id("code-search-option")
                    .flex()
                    .items_center()
                    .gap(m.px(6.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.apps.ui.match_case = !this.apps.ui.match_case;
                        cx.notify();
                    }))
                    .child(
                        checkbox("code-search-match-case", match_case)
                            .label("Diferenciar maiúsculas e minúsculas")
                            .on_toggle(cx.listener(|this, checked: &bool, _, cx| {
                                this.apps.ui.match_case = *checked;
                                cx.notify();
                            })),
                    )
                    .child("Diferenciar maiúsculas e minúsculas"),
            )
            .child(
                disclosure("code-search-filters", "Filtrar arquivos", ui.filters_open)
                    .color(t.text_muted)
                    .on_toggle(cx.listener(|this, open: &bool, _, cx| {
                        this.apps.ui.filters_open = *open;
                        cx.notify();
                    }))
                    .child(filters),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(m.px(6.0))
                    .child(action("code-search-start", "Buscar"))
                    .child(action("code-search-cancel", "Cancelar busca"))
                    .child(action("code-search-window", "Abrir busca em janela")),
            );
        let content = div()
            .flex()
            .flex_col()
            .p(m.px(10.0))
            .child(form)
            .child(
                div()
                    .mt(m.px(8.0))
                    .child("Abra uma pasta no Explorador para buscar no projeto."),
            )
            .child(div().mt(m.px(8.0)).text_color(t.text_muted).child(
                "A busca lê os arquivos salvos no disco. Rascunhos do editor ficam de fora.",
            ))
            .child(
                div().mt(m.px(8.0)).child(
                    disclosure("code-search-excluded", "Pastas excluídas", ui.excluded_open)
                        .color(t.text_muted)
                        .on_toggle(cx.listener(|this, open: &bool, _, cx| {
                            this.apps.ui.excluded_open = *open;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .my(m.px(8.0))
                                .text_color(t.text_muted)
                                .child(code::excluded_directories()),
                        ),
                ),
            );
        div()
            .id("code-search")
            .role(gpui::Role::Region)
            .aria_label("Busca no projeto")
            .size_full()
            .text_size(m.px(12.0))
            .line_height(m.px(16.0))
            .text_color(t.text)
            .child(
                geppui::scroll_area("code-search-scroll", &ui.search_scroll)
                    .thin()
                    .child(content),
            )
            .into_any_element()
    }

    /// `GitChanges` without a folder: the header actions, the content switch and the hint.
    fn code_git(&self, m: Metrics, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let git_mode = self.apps.ui.git_mode;
        let action = |id: &'static str, label: &'static str| {
            button(id).label(label).text(12.0, 400.0).disabled(true)
        };
        let mode_button = |id: &'static str, label: &'static str, mode: GitMode| {
            let pressed = git_mode == mode;
            // `.git-modes button[aria-pressed=true]`: 650 and a 2px accent line inside the
            // bottom edge.
            div()
                .relative()
                .child(
                    button(id)
                        .plain()
                        .label(label)
                        .text(12.0, if pressed { 650.0 } else { 400.0 })
                        .pressed(pressed)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.apps.ui.git_mode = mode;
                            cx.notify();
                        })),
                )
                .when(pressed, |el| {
                    el.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(m.px(2.0))
                            .bg(t.accent),
                    )
                })
        };
        div()
            .id("code-git")
            .role(gpui::Role::Region)
            .aria_label("Alterações Git")
            .size_full()
            .flex()
            .flex_col()
            .gap(m.px(8.0))
            .p(m.px(10.0))
            .overflow_hidden()
            .text_size(m.px(12.0))
            .line_height(m.px(16.0))
            .text_color(t.text)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(m.px(6.0))
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_weight(css_weight(700.0))
                            .child("Git"),
                    )
                    .child(action("code-git-refresh", git_mode.refresh_label()))
                    .child(action("code-git-window", "Abrir Git em janela")),
            )
            .child(
                div()
                    .id("code-git-modes")
                    .role(gpui::Role::Group)
                    .aria_label("Conteúdo Git")
                    .flex()
                    .flex_wrap()
                    .gap(m.px(4.0))
                    .child(mode_button(
                        "code-git-changes",
                        "Alterações",
                        GitMode::Changes,
                    ))
                    .child(mode_button(
                        "code-git-history",
                        "Histórico",
                        GitMode::History,
                    )),
            )
            .child(div().child("Abra uma pasta no Explorador para consultar sua raiz Git."))
    }

    /// `FileEditor` without documents on the Main port (`.direct-file-editor`). Below a
    /// 700px-wide card the toolbar keeps only 18px icons (`@container (max-width: 700px)`).
    pub(crate) fn code_editor(&self, rect: Rect, m: Metrics, t: Theme) -> AnyElement {
        let compact = rect.w - 2.0 <= 700.0;
        let tool = |id: &'static str,
                    label: &'static str,
                    icon: &'static str,
                    title: Option<&'static str>| {
            let b = button(id).disabled(true);
            if compact {
                b.icon(icon, 18.0)
                    .padding_x(4.0)
                    .accessible_name(label)
                    .tooltip(title.unwrap_or(label))
            } else {
                let b = b.label(label);
                match title {
                    Some(title) => b.tooltip(title),
                    None => b,
                }
            }
        };
        let group_tool = |id: &'static str, label: &'static str| {
            button(id)
                .plain()
                .label(label)
                .text(12.0, 400.0)
                .disabled(true)
        };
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
            .child(
                div()
                    .flex_grow(1.0)
                    .flex_shrink(1.0)
                    .when(!compact, |el| el.flex_basis(m.px(100.0)))
                    .when(compact, |el| el.flex_basis(m.px(0.0)))
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_weight(css_weight(700.0))
                    .child(code::NO_OPEN_FILE),
            )
            // Documents need the editor: shown in place, not available yet.
            .child(tool(
                "code-editor-new",
                "Novo documento",
                "document-plus",
                None,
            ))
            .child(tool(
                "code-editor-open",
                "Abrir arquivo",
                "folder-open",
                None,
            ))
            .child(tool(
                "code-editor-save",
                "Salvar arquivo",
                "document-arrow-down",
                None,
            ))
            .child(tool(
                "code-editor-save-as",
                "Salvar como",
                "pencil-square",
                Some("Abra ou crie um documento."),
            ))
            .child(tool(
                "code-editor-save-all",
                "Salvar todos",
                "document-duplicate",
                Some("Abra ou crie um documento."),
            ));
        let group_tools = div()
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
        let empty = div()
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
                            .line_height(m.px(normal_line(20.0)))
                            .mb(m.px(12.0))
                            .child("Seu primeiro documento"),
                    )
                    .child(div().mb(m.px(10.0)).child(
                        "Abra um arquivo de texto ou código UTF-8 de até 1 MiB. O mesmo documento fica disponível no widget Editor de arquivo.",
                    )),
            );
        crate::workbench::abs(m, rect.into())
            .child(
                card(m, t)
                    .id("code-editor")
                    .role(gpui::Role::Region)
                    .aria_label("Arquivos & Editor")
                    .size_full()
                    .flex()
                    .flex_col()
                    .text_size(m.px(13.0))
                    .line_height(m.px(normal_line(13.0)))
                    .text_color(t.text)
                    .child(toolbar)
                    .child(group_tools)
                    .child(empty)
                    .child(
                        div()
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
                            .child(div().child("Seleção por diálogo nativo")),
                    )
                    .child(
                        div()
                            .flex_none()
                            .pt(m.px(4.0))
                            .px(m.px(10.0))
                            .pb(m.px(8.0))
                            .text_size(m.px(11.0))
                            .line_height(m.px(11.0 * 1.4))
                            .text_color(t.text_muted)
                            .child("Piloto para arquivos comuns em pasta privada. Salvar substitui o arquivo: permissões específicas e metadados adicionais do Windows não são preservados."),
                    ),
            )
            .into_any_element()
    }

    /// `TerminalView` without a session in the Bottom tray (`.direct-terminal`): every action
    /// needs the terminal, so all are disabled; the emulator area stays empty.
    pub(crate) fn code_terminal(&self, m: Metrics, t: Theme) -> AnyElement {
        // `.terminal-toolbar .ui-button`: 5px side padding and 11px text on the 36px button.
        let tool = |id: &'static str, label: &'static str, title: Option<&'static str>| {
            let b = button(id)
                .label(label)
                .padding_x(5.0)
                .text(11.0, 400.0)
                .disabled(true);
            match title {
                Some(title) => b.tooltip(title),
                None => b,
            }
        };
        card(m, t)
            .id("code-terminal")
            .role(gpui::Role::Region)
            .aria_label("Terminal interativo")
            .size_full()
            .flex()
            .flex_col()
            .text_color(t.text)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(m.px(6.0))
                    .min_h(m.px(28.0))
                    .overflow_hidden()
                    .text_size(m.px(11.0))
                    .line_height(m.px(normal_line(11.0)))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(css_weight(700.0))
                            .child("Terminal"),
                    )
                    .child(titled(
                        div()
                            .id("code-terminal-phase")
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(code::TERMINAL_NO_SESSION),
                        "code-terminal-phase",
                        Some(SharedString::from(code::TERMINAL_NO_SESSION)),
                    ))
                    .child(tool("code-terminal-start", "Iniciar terminal", None))
                    .child(tool(
                        "code-terminal-copy",
                        "Copiar",
                        Some("Copiar seleção (Ctrl+Shift+C). Cole com Ctrl+V."),
                    ))
                    .child(tool(
                        "code-terminal-interrupt",
                        "Interromper",
                        Some("Interromper (Ctrl+C)"),
                    ))
                    .child(tool("code-terminal-close", "Encerrar", None)),
            )
            .child(div().flex_1().min_h_0().bg(terminal_background(&t)))
            .into_any_element()
    }
}
