//! The App Host (reference `apps/AppHost.tsx` and its wiring in `App.tsx`): which experience
//! the shell shows, the experience switch, the guarded transition, the shell paths into
//! GeppIO Code ("Ver arquivos", "Mostrar Terminal", the status bar's terminal item) and the
//! project controls both experiences share (`files-editor/WorkspaceControls.tsx`).
//!
//! The registry and the transition rule live in `geppio_core::apps`. While an App is active
//! the Workbench hides its own content and hands the Sidebar port, Main and the Bottom tray
//! to the App's presentation ([`crate::code_view`]); the header, splitters and status bar
//! stay.
use geppio_core::apps::{
    self, Experience, ExperienceTransition, Presentation,
    code::{ActivityRequest, CodeActivity, CodePresentation, SidebarPresence},
};
use geppio_core::workbench::WorkbenchChrome;
use geppui::{AnchorHandle, Metrics, anchor_probe, button, checkbox, css_weight, popover};
use gpui::{
    AnyElement, App, Context, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use crate::{code_view::CodeUi, panels::Menu, workbench::Workbench};

/// The toast of a change refused by the live guard.
const CHANGE_REFUSED: &str = "Conclua ou cancele a operação atual antes de trocar de experiência.";
/// The switch's tooltip while Edit is open (only then).
const SWITCH_LOCKED: &str = "Conclua ou cancele a edição do layout antes de trocar de experiência.";

/// The selected experience and the presentation state that outlives it (`useAppHost`).
pub struct AppHost {
    /// Session-only: every launch starts on the Workbench.
    pub experience: Experience,
    /// GeppIO Code's session-only Sidebar and activity, kept while the Workbench shows.
    pub code: CodePresentation,
    /// GeppIO Code's panel state.
    pub ui: CodeUi,
    /// "Projeto / arquivo avulso": anchor and focus of the popover trigger.
    pub workspace_anchor: AnchorHandle,
    pub workspace_trigger: FocusHandle,
}

impl AppHost {
    pub fn new(chrome: &WorkbenchChrome, cx: &mut Context<Workbench>) -> Self {
        Self {
            experience: apps::DEFAULT_EXPERIENCE,
            code: CodePresentation::new(chrome),
            ui: CodeUi::new(cx),
            workspace_anchor: AnchorHandle::default(),
            workspace_trigger: cx.focus_handle().tab_stop(true),
        }
    }
}

/// A `.workspace-actions p` (12px, line height 1.45).
fn note_text(text: String, m: Metrics) -> impl IntoElement {
    div()
        .text_size(m.px(12.0))
        .line_height(m.px(12.0 * 1.45))
        .whitespace_normal()
        .child(text)
}

impl Workbench {
    /// Whether GeppIO Code's presentation replaces the Workbench content.
    pub(crate) fn code_active(&self) -> bool {
        self.apps.experience.presentation() == Some(Presentation::Code)
    }

    /// The chrome the regions follow: the saved one, or Code's session Sidebar over the
    /// saved Bottom (`presentation.chrome`).
    pub(crate) fn confirmed_chrome(&self) -> WorkbenchChrome {
        let saved = self.session.draft().organization.chrome;
        if self.code_active() {
            self.apps.code.chrome(&saved)
        } else {
            saved
        }
    }

    /// The Code Sidebar as the rail and the traces report it.
    pub(crate) fn code_sidebar_presence(&self) -> SidebarPresence {
        if self.code_active() {
            SidebarPresence::of(!self.regions.sidebar_hidden(), self.regions.peek)
        } else {
            SidebarPresence::of(self.apps.code.sidebar.visible, false)
        }
    }

    /// `changingExperienceBlocked`: Edit or a saving transaction, a running gesture of any
    /// kind, a splitter drag or keyboard adjustment, or an open dialog.
    pub(crate) fn experience_blocked(&self) -> bool {
        self.editing()
            || self.session.gesture_active()
            || self.edit.gesture.is_some()
            || self.edit.pairs.drag.is_some()
            || self.edit.pairs.swap.is_some()
            || self.edit.panel.drag.is_some()
            || self.regions.changing()
            || self.compositions.drag.is_some()
            || self.bars.reorder.is_some()
            || self.bars.restore.is_some()
            || self.dialog_open()
    }

    /// `dialog[open]`: the modal dialogs of the header, the bars and the library.
    fn dialog_open(&self) -> bool {
        let library = &self.compositions;
        matches!(
            self.menu,
            Some(Menu::About | Menu::Settings | Menu::Rename | Menu::Info)
        ) || self.removing.is_some()
            || self.bars.form.is_some()
            || self.bars.confirm.is_some()
            || library.form.is_some()
            || library.confirm.is_some()
            || library.replace.is_some()
            || library.mapping.is_some()
            || library.import.is_some()
            || self.explorer.form.is_some()
            || self.quick_open.visible
    }

    /// `selectExperience`: a refused change explains itself in the toast; a change closes the
    /// peek and the regions adopt the new experience's chrome. Returns whether the requested
    /// experience is now shown.
    pub(crate) fn select_experience(&mut self, requested: &str, cx: &mut Context<Self>) -> bool {
        let blocked = self.experience_blocked();
        match apps::experience_transition(self.apps.experience, requested, || blocked) {
            ExperienceTransition::Unsupported => false,
            ExperienceTransition::Blocked => {
                self.edit.toast(CHANGE_REFUSED, geppui::now(cx));
                cx.notify();
                false
            }
            ExperienceTransition::Unchanged => true,
            ExperienceTransition::Changed(next) => {
                self.apps.experience = next;
                self.maximize_clear();
                // The rail's bar menus belong to the Workbench rail.
                self.bars.library = false;
                self.bars.library_menu = None;
                self.bars.context = None;
                self.enter_experience();
                cx.notify();
                true
            }
        }
    }

    /// "Ver arquivos" (`projectEditor`): GeppIO Code with the Sidebar docked on the Explorer.
    pub(crate) fn browse_project(&mut self, cx: &mut Context<Self>) {
        if !self.select_experience(apps::GEPPIO_CODE.id, cx) {
            return;
        }
        self.apps.code.open_explorer();
        self.sync_presentation_chrome();
        cx.notify();
    }

    /// "Mostrar Terminal" and the status bar's terminal item (`revealTerminal`): GeppIO Code
    /// with the Bottom at its maximum, saved to the shared layout ("Preferência salva." when
    /// it changed), and the terminal focused. Showing it never starts a shell.
    pub(crate) fn reveal_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.select_experience(apps::GEPPIO_CODE.id, cx) {
            return;
        }
        let p = self.regions.expand_bottom();
        self.publish(p, cx);
        self.terminal_focus(window, cx);
        cx.notify();
    }

    /// A rail activity (`selectActivity`): the active one collapses or shows the Sidebar,
    /// another one switches and reveals a collapsed Sidebar as a peek.
    pub(crate) fn select_code_activity(&mut self, activity: CodeActivity, cx: &mut Context<Self>) {
        match self.apps.code.select_activity(activity) {
            ActivityRequest::ToggleSidebar => self.toggle_sidebar(cx),
            ActivityRequest::Reveal => {
                self.reveal_sidebar_now();
                cx.notify();
            }
        }
    }

    // ---- rendering -------------------------------------------------------------------------

    /// The experience switch (`ExperienceSwitch`): a group of pressed toggles, disabled in
    /// Edit with an explanation.
    pub(crate) fn experience_switch(&self, m: Metrics, cx: &mut Context<Self>) -> impl IntoElement {
        let disabled = self.editing();
        let current = self.apps.experience;
        div()
            .id("experience-switch")
            .role(gpui::Role::Group)
            .aria_label("Experiência de trabalho")
            .flex()
            .flex_none()
            .gap(m.px(4.0))
            .mx(m.px(14.0))
            // A press the guard would refuse keeps focus where it is (`preventDefault` on
            // mousedown): a pending splitter adjustment is not committed by a blur.
            .capture_any_mouse_down(cx.listener(|this, _, window, _| {
                if this.experience_blocked() {
                    window.prevent_default();
                }
            }))
            .children(apps::experiences().map(|experience| {
                let id = experience.id();
                button(SharedString::from(format!("experience-{id}")))
                    .label(experience.name())
                    .pressed(current == experience)
                    .disabled(disabled)
                    .when(disabled, |b| b.tooltip(SWITCH_LOCKED))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_experience(id, cx);
                    }))
            }))
    }

    /// "Projeto / arquivo avulso" (`WorkspaceControls`): named "Projeto local", it opens the
    /// "Projeto local e recuperação" popover. It stays enabled in Edit; its actions do not.
    /// The label names the open project, else the remembered one ("Retomar · …"); the
    /// remembered name is also its tooltip (`title`).
    pub(crate) fn workspace_control(&self, m: Metrics, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.menu == Some(Menu::Workspace);
        let recovery = self
            .explorer
            .workspace
            .as_ref()
            .and_then(|status| status.recovery.as_ref())
            .map(|recovery| recovery.name.clone());
        let label = match (self.explorer.root_name(), recovery.as_deref()) {
            (Some(name), _) => SharedString::from(format!("Projeto · {name}")),
            (None, Some(name)) => SharedString::from(format!("Retomar · {name}")),
            (None, None) => SharedString::from("Projeto / arquivo avulso"),
        };
        // `.workspace-controls { max-width: 230px; min-width: 0 }`.
        div()
            .relative()
            .flex()
            .flex_shrink(1.0)
            .min_w_0()
            .max_w(m.px(230.0))
            .child(anchor_probe(&self.apps.workspace_anchor))
            .child(
                button("project-local")
                    .label(label)
                    .when_some(recovery, |b, name| b.tooltip(name))
                    .accessible_name("Projeto local")
                    .expanded(open)
                    .max_width(230.0)
                    .text(12.0, 400.0)
                    .focus(&self.apps.workspace_trigger)
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.menu == Some(Menu::Workspace) {
                            this.set_menu(None, None, Some(window), cx)
                        } else {
                            let trigger = this.apps.workspace_trigger.clone();
                            this.set_menu(Some(Menu::Workspace), Some(trigger), None, cx)
                        }
                    })),
            )
    }

    /// The "Projeto local e recuperação" popover: the open folder (or none), open or switch,
    /// close, the loose file, the notes, the "Lembrar" preference, the
    /// remembered project and its restoration, "Esquecer recuperação local" and the status
    /// line. Its actions are disabled in Edit and while the Explorer works.
    pub(crate) fn workspace_popover(
        &self,
        m: Metrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let locked = self.explorer_disabled();
        // `editor.tabs.length`: a restoration never replaces open documents.
        let tabs_open = !self.documents.registry.is_empty();
        let root = self.explorer.root_name().map(str::to_owned);
        let open = root.is_some();
        let workspace = self.explorer.workspace.clone();
        // `state.error ?? workspace.error ?? workspace.notice`.
        let status = self
            .explorer
            .session
            .error()
            .map(str::to_owned)
            .or_else(|| {
                workspace
                    .as_ref()
                    .and_then(|w| w.error.map(str::to_owned).or_else(|| w.notice.clone()))
            });
        let remember = workspace.as_ref().is_none_or(|w| w.remember);
        let recovery = workspace
            .as_ref()
            .and_then(|w| w.recovery.clone())
            .filter(|_| !open);
        let forgettable = workspace
            .as_ref()
            .is_some_and(|w| w.recovery.is_some() || w.error.is_some() || !w.remember);
        let view = cx.entity().downgrade();
        let close = move |window: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |this, cx| this.set_menu(None, None, Some(window), cx));
        };
        let note = |text: &'static str| {
            div()
                .text_size(m.px(12.0))
                .line_height(m.px(12.0 * 1.45))
                .whitespace_normal()
                .child(text)
        };
        popover("workspace-session", &self.apps.workspace_anchor)
            .on_dismiss(close.clone())
            .on_escape(close.clone())
            .child(geppui::popover_heading(
                "workspace-session",
                "Projeto local e recuperação",
                None,
                crate::i18n::t("Fechar"),
                close,
                window,
                cx,
            ))
            .child(
                div()
                    .id("workspace-actions")
                    .role(gpui::Role::Region)
                    .aria_label("Projeto local e recuperação")
                    .flex()
                    .flex_col()
                    .gap(m.px(8.0))
                    .p(m.px(12.0))
                    .child(
                        div()
                            .font_weight(css_weight(700.0))
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(root.unwrap_or_else(|| "Sem projeto aberto".to_owned())),
                    )
                    .child(
                        button("workspace-open-project")
                            .label(if open { "Trocar projeto" } else { "Abrir projeto" })
                            .disabled(locked)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.select_project_folder(true, cx)
                            })),
                    )
                    .when(open, |el| {
                        el.child(
                            button("workspace-close-project")
                                .label("Fechar projeto")
                                .disabled(locked)
                                .on_click(cx.listener(|this, _, _, cx| this.release_project(cx))),
                        )
                    })
                    // `standalone`: a picked file opens; then the project closes.
                    .child(
                        button("workspace-standalone")
                            .label("Abrir arquivo avulso")
                            .disabled(locked || self.documents_disabled())
                            .on_click(cx.listener(|this, _, _, cx| this.document_open(true, cx))),
                    )
                    .child(note(
                        "Trocar ou fechar projeto mantém as abas e o Terminal abertos. Salve os rascunhos antes de sair.",
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(m.px(8.0))
                            .child(
                                checkbox("workspace-remember", remember)
                                    .label("Lembrar projeto e abas salvas")
                                    .disabled(locked || workspace.is_none())
                                    .on_toggle(cx.listener(move |this, _, _, cx| {
                                        this.workspace_configure(!remember, cx)
                                    })),
                            )
                            .child("Lembrar projeto e abas salvas"),
                    )
                    .child(note(
                        "A lembrança do projeto guarda a pasta, os nomes e a visualização. Consulte as cópias locais de rascunhos no editor.",
                    ))
                    // `.workspace-recovery`: the remembered project while none is open.
                    .when_some(recovery, |el, recovery| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(m.px(8.0))
                                .pt(m.px(8.0))
                                .border_t(m.border(1.0))
                                .border_color(geppui::theme(cx).border)
                                .child(format!(
                                    "Último projeto: {} · {} aba(s)",
                                    recovery.name, recovery.tabs
                                ))
                                .when(recovery.unsaved > 0, |el| {
                                    el.child(note(
                                        "Havia rascunhos não salvos. Consulte as cópias no editor. Restaurar o projeto abre os arquivos do disco.",
                                    ))
                                })
                                .child(
                                    button("workspace-restore")
                                        .label("Restaurar projeto anterior")
                                        .disabled(locked || tabs_open)
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.workspace_restore(cx)),
                                        ),
                                )
                                .when(tabs_open, |el| {
                                    el.child(note(
                                        "A recuperação não substitui os arquivos já abertos. Abra uma pasta explicitamente para continuar com essas abas.",
                                    ))
                                }),
                        )
                    })
                    .when(forgettable, |el| {
                        el.child(
                            button("workspace-forget")
                                .label("Esquecer recuperação local")
                                .disabled(locked)
                                .on_click(cx.listener(|this, _, _, cx| this.workspace_forget(cx))),
                        )
                    })
                    // `<p role="status">`: the Explorer's message, else the remembered
                    // project's error or notice.
                    .when_some(status, |el, status| {
                        el.child(
                            div()
                                .id("workspace-status")
                                .role(gpui::Role::Status)
                                .child(note_text(status, m)),
                        )
                    }),
            )
            .into_any_element()
    }
}
