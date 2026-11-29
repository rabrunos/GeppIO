//! Maximize and restore of a Main widget (reference `workbench/MaximizePresentation.tsx`,
//! the `maxAction` of `App.tsx` and `WidgetFrame`'s maximize motion), for the Explorer,
//! file editor and terminal widgets, the surfaces this host can show maximized.
//!
//! - The frame header's "Maximizar {0}" / "Restaurar {0}" button (`.widget-surface-actions`,
//!   arrows pointing out/in) shows outside Edit and recovery on a surface the core rule
//!   `maximizable_surface` accepts (its type allows it, it sits in Main, Normal
//!   presentation) while no other surface is maximized.
//! - Expanded, the frame covers the whole Main viewport above the other Main frames and the
//!   panels; a backdrop between them takes the pointer. The reference blurs it
//!   (`backdrop-filter: blur(2px)`); GPUI has no backdrop blur, so it is the floating
//!   Sidebar's tint instead (a recorded difference).
//! - The frame and the backdrop move on the region motion (340ms, region easing) from the
//!   frame's rectangle to the viewport and back; reduced motion jumps. A restore clears the
//!   state when it lands. Nothing is saved, enters the history or duplicates a surface.
//! - The state clears when the experience changes, when Edit begins and as soon as the
//!   surface is no longer eligible. Escape does not restore (the reference does not either);
//!   the Main pair dividers and the docked panels' splitters are hidden meanwhile.
use geppio_core::layout::Region;
use geppio_core::workbench::maximize::{Maximize, Phase, maximizable_surface};
use geppui::{Metrics, Rect, Theme, Tween, icon, motion};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div,
};

use crate::edit_view::scene;
use crate::widgets;
use crate::workbench::Workbench;

/// The widget types this host can show maximized.
const MAXIMIZE_TYPES: [&str; 4] = [
    "host:file-explorer",
    "host:file-editor",
    "host:terminal",
    geppio_core::git::WIDGET_TYPE,
];

/// The maximize presentation of this window.
#[derive(Default)]
pub struct MaximizeUi {
    pub state: Maximize,
    /// The frame's motion and the serial it belongs to.
    motion: Option<(u64, Tween)>,
    /// The rectangle painted last (window CSS px): the next motion starts there.
    drawn: Option<Rect>,
    /// The serial whose motion already ended.
    settled: Option<u64>,
}

impl Workbench {
    /// Whether the surface `id` may show the maximize button (the reference's eligibility,
    /// outside Edit and recovery, for the types this host can maximize).
    pub(crate) fn maximizable(&self, id: &str) -> bool {
        let draft = self.session.draft();
        !self.editing()
            && !self.session.recovery()
            && draft
                .type_of(id)
                .is_some_and(|t| MAXIMIZE_TYPES.contains(&t))
            && maximizable_surface(draft, self.session.registry(), id)
    }

    /// The maximized surface while it is still eligible (`maximizedSurface`).
    pub(crate) fn maximized_surface(&self) -> Option<&str> {
        let state = self.maximize.state.state()?;
        (!self.code_active() && self.maximizable(&state.id)).then_some(state.id.as_str())
    }

    /// Drops the state of a surface that lost its eligibility (`useEffect` → `clear`).
    pub(crate) fn maximize_sync(&mut self) {
        if self.maximize.state.state().is_some() && self.maximized_surface().is_none() {
            self.maximize_clear();
        }
    }

    /// `maximize.clear()`: experience change, Edit, lost eligibility.
    pub(crate) fn maximize_clear(&mut self) {
        self.maximize.state.clear();
        self.maximize.motion = None;
        self.maximize.drawn = None;
        self.maximize.settled = None;
    }

    fn maximize_toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.maximizable(id) {
            return;
        }
        self.maximize.state.toggle(id);
        cx.notify();
    }

    /// The header button (`.widget-surface-actions .ui-icon-button`: 24px, bordered, on the
    /// surface colour, 9px from the top and right edges).
    pub(crate) fn maximize_button(
        &self,
        id: &str,
        fixture: &str,
        expanded: bool,
        m: Metrics,
        t: Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = crate::i18n::t(widgets::title(fixture));
        let label: SharedString = crate::i18n::t(if expanded {
            "Restaurar {0}"
        } else {
            "Maximizar {0}"
        })
        .replace("{0}", &title)
        .into();
        let key = SharedString::from(format!("maximize-{id}"));
        let surface = id.to_owned();
        let ring = t.ring;
        let button = div()
            .id(key.clone())
            .role(gpui::Role::Button)
            .aria_label(label.clone())
            .track_focus(&geppui::button::registered_focus(&key, cx))
            .focus_visible(move |s| {
                s.shadow(vec![
                    gpui::BoxShadow::new(gpui::px(0.0), gpui::px(0.0), ring)
                        .spread_radius(gpui::px(2.0)),
                ])
            })
            .size(m.px(24.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(m.px(5.0))
            .border(m.border(1.0))
            .border_color(t.border)
            .bg(t.surface)
            .hover(move |s| s.bg(t.control_hover))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, _, cx| this.maximize_toggle(&surface, cx)))
            .child(
                icon(
                    if expanded {
                        "arrows-pointing-in"
                    } else {
                        "arrows-pointing-out"
                    },
                    m,
                )
                .size(16.0)
                .color(t.text),
            );
        div()
            .absolute()
            .top(m.px(9.0))
            .right(m.px(9.0))
            .child(geppui::titled(button, key, Some(label)))
            .into_any_element()
    }

    /// The backdrop and the maximized frame, above Main's frames and panels. `normal` is the
    /// frame's window rectangle in the scene (the restore lands there).
    pub(crate) fn maximize_layer(
        &mut self,
        m: Metrics,
        t: Theme,
        now: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(id) = self.maximized_surface().map(str::to_owned) else {
            return Vec::new();
        };
        let Some(state) = self.maximize.state.state().cloned() else {
            return Vec::new();
        };
        let (_, frames, _) = scene(&self.session, &self.ports.surfaces);
        let Some(frame) = frames
            .into_iter()
            .find(|f| f.id == id && f.region == Region::Main)
        else {
            return Vec::new();
        };
        let full = self.edit.panel.full_main;
        let normal = self.window_rect(&frame);
        let target = if state.expanded() { full } else { normal };
        let reduced = geppui::appearance(cx).reduced_motion;
        // A new toggle starts its motion where the frame was painted (or at its placement); a
        // settled frame follows the viewport directly.
        let started = self.maximize.motion.as_ref().map(|(serial, _)| *serial);
        if started != Some(state.serial) && self.maximize.settled != Some(state.serial) {
            let from = self.maximize.drawn.unwrap_or(normal);
            if reduced || from == target || state.phase == Phase::Expanded {
                self.maximize.motion = None;
                self.maximize.settled = Some(state.serial);
                self.maximize.state.finish(state.serial);
            } else {
                self.maximize.motion = Some((
                    state.serial,
                    Tween {
                        from,
                        to: target,
                        start_ms: now,
                        duration_ms: motion::duration::REGION,
                        easing: motion::REGION,
                    },
                ));
            }
        }
        let mut progress = 1.0f32;
        let mut shown = target;
        if let Some((serial, tween)) = self.maximize.motion.as_mut() {
            // A geometry change during the motion (viewport, placement) settles at once.
            if tween.done(now) || reduced || tween.to != target {
                let serial = *serial;
                self.maximize.motion = None;
                self.maximize.settled = Some(serial);
                self.maximize.state.finish(serial);
            } else {
                progress = tween.progress(now);
                shown = tween.at(now);
                window.request_animation_frame();
            }
        }
        // A landed restore leaves the frame to its region.
        let Some(state) = self.maximize.state.state().cloned() else {
            self.maximize.drawn = None;
            return Vec::new();
        };
        self.maximize.drawn = Some(shown);
        let backdrop = if state.expanded() {
            progress
        } else {
            1.0 - progress
        };
        let content = if frame.fixture == widgets::FILE_EDITOR {
            self.document_card(shown.w - 2.0, false, m, t, window, cx)
                .into_any_element()
        } else if frame.fixture == widgets::TERMINAL {
            self.terminal_panel(false, m, t, cx)
        } else if frame.fixture == widgets::GIT_CHANGES {
            self.git_panel(crate::git_view::Surface::Widget, true, false, m, t, cx)
        } else {
            self.explorer_panel(shown.w - 2.0, shown.h - 2.0 - 42.0, true, false, m, t, cx)
        };
        let scroll = self.scroll_handle(&format!("maximized-{id}"));
        let card = widgets::frame(
            &frame.fixture,
            false,
            m,
            t,
            content,
            &scroll,
            widgets::FrameLook {
                fill: true,
                surface_actions: true,
                ..Default::default()
            },
        );
        let button = self.maximize_button(&id, &frame.fixture, state.expanded(), m, t, cx);
        let viewport = m.place(full);
        let at = m.place(Rect::new(
            shown.x - full.x,
            shown.y - full.y,
            shown.w,
            shown.h,
        ));
        vec![
            // `.maximize-backdrop` over the Main viewport: it takes the pointer.
            div()
                .id("maximize-backdrop")
                .absolute()
                .left(viewport.left)
                .top(viewport.top)
                .w(viewport.width)
                .h(viewport.height)
                .occlude()
                .bg(t.peek_backdrop.opacity(backdrop))
                .into_any_element(),
            // The frame, clipped to the Main viewport like every Main frame.
            div()
                .absolute()
                .left(viewport.left)
                .top(viewport.top)
                .w(viewport.width)
                .h(viewport.height)
                .overflow_hidden()
                .child(
                    div()
                        .id(SharedString::from(format!("maximized-{id}")))
                        .absolute()
                        .left(at.left)
                        .top(at.top)
                        .w(at.width)
                        .h(at.height)
                        .occlude()
                        .child(card)
                        .child(button),
                )
                .into_any_element(),
        ]
    }
}
